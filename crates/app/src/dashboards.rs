//! What a dashboard says about runs, cost, evidence and merge queues (PLAN-18). Each number is what the
//! area itself answers to this reader, so a dashboard cannot say more or something else.

use kernel::*;
use tickets::dashboards::{Numbers, Point, Row, Show};
use workflows::usage::{Get, Sum, UsageIn};

pub fn numbers(v: &View, show: &Show) -> Result<Numbers, Fault> {
    match show {
        Show::Runs { place, days } => used(v, place.clone(), *days, |s| (s.runs, s.failed)),
        Show::Cost { place, days } => used(v, place.clone(), *days, |s| (s.cost, 0)),
        Show::Evidence { repo } => evidence(v, repo.as_deref()),
        Show::Queue { repo } => queues(v, repo.clone()),
        // The area of tickets answers these itself.
        Show::Tickets { .. } | Show::Finished { .. } | Show::Project { .. } => Ok(Numbers::default()),
    }
}

fn used(v: &View, place: Option<Scope>, days: u32, of: fn(&Sum) -> (u64, u64)) -> Result<Numbers, Fault> {
    let u = Get::run(v, UsageIn { place, workflow: None, days: Some(days.into()) })?;
    let point = |at: u64, s: &Sum| Point { at, number: of(s).0, bad: of(s).1 };
    let mut rows: Vec<Row> = Vec::new();
    for w in &u.by_workflow {
        let (number, bad) = of(&w.sum);
        rows.push(Row { subject: format!("workflow:{}", w.id), name: w.name.clone(), number, bad, ..Row::default() });
    }
    rows.retain(|r| r.number > 0);
    rows.sort_by_key(|r| std::cmp::Reverse((r.number, r.bad)));
    let points = u.by_day.iter().map(|d| point(d.at, &d.sum)).collect();
    let (number, bad) = of(&u.all);
    Ok(Numbers { number, bad, points, ..Numbers::default() }.with_rows(rows))
}

fn evidence(v: &View, repo: Option<&str>) -> Result<Numbers, Fault> {
    let (mut rows, mut after) = (Vec::new(), None);
    loop {
        let page = ::evidence::overview::Look::run(v, ::evidence::overview::OverviewIn { after })?;
        rows.extend(page.items.into_iter().filter(|o| repo.is_none_or(|r| r == o.repo)).map(|o| Row {
            subject: format!("repo:{}", o.repo),
            name: o.name,
            number: o.supported.into(),
            out_of: Some(o.properties.into()),
            bad: u64::from(o.to_look_at) + u64::from(o.pulls_to_look_at),
            ..Row::default()
        }));
        after = page.next;
        if after.is_none() {
            break;
        }
    }
    let sum = |f: fn(&Row) -> u64| rows.iter().map(f).sum::<u64>();
    let (number, all, bad) = (sum(|r| r.number), sum(|r| r.out_of.unwrap_or(0)), sum(|r| r.bad));
    // What needs a look comes first, and what claims nothing is no news.
    rows.retain(|r| r.out_of != Some(0) || r.bad > 0);
    rows.sort_by_key(|r| std::cmp::Reverse(r.bad));
    Ok(Numbers { number, out_of: Some(all), bad, ..Numbers::default() }.with_rows(rows))
}

fn queues(v: &View, repo: Option<String>) -> Result<Numbers, Fault> {
    let all = ::queue::ops::List::run(v, ::queue::ops::ListIn { repo })?.queues;
    let mut rows: Vec<Row> = Vec::new();
    for q in all {
        rows.push(Row {
            subject: format!("repo:{}", q.repo),
            name: format!("{}, {}", q.repo_name, q.branch),
            number: u64::from(q.waiting) + u64::from(q.testing),
            // One that stands still needs a look.
            bad: u64::from(q.paused || q.frozen),
            ..Row::default()
        });
    }
    let (number, bad) = (rows.iter().map(|r| r.number).sum(), rows.iter().map(|r| r.bad).sum());
    rows.sort_by_key(|r| std::cmp::Reverse((r.bad, r.number)));
    Ok(Numbers { number, bad, ..Numbers::default() }.with_rows(rows))
}
