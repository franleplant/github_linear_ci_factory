//! LIFE-4, LIFE-5 and LIFE-7, written out again from PRODUCT.md as plain lists and compared with the rule
//! for every combination there is.

use rules::deploy::{DeployFacts, DeployMove, Deployment, deployment};
use rules::runs::{Run, RunFacts, RunMove, Step, StepFacts, StepMove, run, step};
use std::collections::BTreeSet;

const RUNS: [Run; 8] = [
    Run::Queued,
    Run::Running,
    Run::Waiting,
    Run::Paused,
    Run::Cancelling,
    Run::Succeeded,
    Run::Failed,
    Run::Cancelled,
];
const STEPS: [Step; 8] = [
    Step::Pending,
    Step::Running,
    Step::Waiting,
    Step::Unknown,
    Step::Succeeded,
    Step::Failed,
    Step::Skipped,
    Step::Cancelled,
];
const FLAGS: [bool; 2] = [false, true];

fn pairs(list: &[(&str, &str)]) -> BTreeSet<(String, String)> {
    let split = |s: &str| s.split(", ").map(str::to_owned).collect::<Vec<_>>();
    list.iter()
        .flat_map(|(from, to)| {
            split(from).into_iter().flat_map(move |f| split(to).into_iter().map(move |t| (f.clone(), t)))
        })
        .collect()
}

#[test]
fn runs_move_exactly_as_listed() {
    let listed = pairs(&[
        ("Queued", "Running"),
        ("Running", "Waiting"),
        ("Waiting", "Running"),
        ("Queued, Running, Waiting", "Paused"),
        ("Paused", "Queued"),
        ("Cancelling", "Paused"),
        ("Queued, Paused", "Cancelling"),
        ("Paused", "Cancelled"),
        ("Running", "Succeeded, Failed"),
        ("Queued, Paused", "Cancelled"),
        ("Running, Waiting", "Cancelling"),
        ("Cancelling", "Cancelled"),
    ]);
    let moves = [
        RunMove::Start,
        RunMove::Wait,
        RunMove::Wake,
        RunMove::Pause,
        RunMove::Resume,
        RunMove::Stop,
        RunMove::End { ok: true },
        RunMove::End { ok: false },
        RunMove::CleanedUp,
    ];
    let mut found = BTreeSet::new();
    for from in RUNS {
        for by in moves {
            for (started, emergency, was_cancelling) in
                FLAGS.iter().flat_map(|a| FLAGS.iter().flat_map(move |b| FLAGS.iter().map(move |c| (*a, *b, *c))))
            {
                if let Some(to) = run(from, by, RunFacts { started, emergency, was_cancelling }) {
                    found.insert((format!("{from:?}"), format!("{to:?}")));
                }
            }
        }
    }
    assert_eq!(found, listed);
}

#[test]
fn steps_move_exactly_as_listed() {
    let listed = pairs(&[
        ("Pending", "Running, Skipped"),
        ("Running", "Waiting"),
        ("Waiting", "Running"),
        ("Running", "Succeeded, Failed"),
        ("Running", "Pending, Unknown"),
        ("Failed", "Pending"),
        ("Unknown", "Pending"),
        ("Unknown", "Succeeded, Failed"),
        ("Pending, Running, Waiting", "Cancelled"),
    ]);
    let moves = [
        StepMove::Start,
        StepMove::Skip,
        StepMove::Wait,
        StepMove::Wake,
        StepMove::End { ok: true },
        StepMove::End { ok: false },
        StepMove::Interrupt,
        StepMove::Retry,
        StepMove::Settle { ok: true },
        StepMove::Settle { ok: false },
        StepMove::Cancel,
    ];
    let mut found = BTreeSet::new();
    for from in STEPS {
        for by in moves {
            for bits in 0..16_u8 {
                let on = |i: u8| bits & (1 << i) != 0;
                let facts = StepFacts { repeatable: on(0), retry_unknown: on(1), retries_left: on(2), cleanup: on(3) };
                if let Some(to) = step(from, by, facts) {
                    found.insert((format!("{from:?}"), format!("{to:?}")));
                }
            }
        }
    }
    assert_eq!(found, listed);
}

#[test]
fn deployments_move_exactly_as_listed() {
    use Deployment::{Approval, Failed, InProgress, Live, Paused, Rejected, Replaced, RolledBack, RollingBack};
    let states = [
        Deployment::Waiting,
        Approval,
        InProgress,
        Paused,
        Live,
        RollingBack,
        RolledBack,
        Failed,
        Replaced,
        Rejected,
        Deployment::Withdrawn,
    ];
    let listed = pairs(&[
        ("Waiting", "Approval, InProgress"),
        ("Approval", "InProgress, Rejected"),
        ("Approval", "Waiting"),
        ("InProgress", "Paused"),
        ("Paused", "InProgress"),
        ("InProgress", "Live"),
        ("InProgress, Paused, Live", "RollingBack"),
        ("RollingBack", "RolledBack, Failed"),
        ("InProgress, Paused", "Failed"),
        ("Replaced", "Live"),
        ("Live", "Replaced"),
        ("Waiting, Approval", "Withdrawn"),
    ]);
    let moves = [
        DeployMove::Begin,
        DeployMove::Approve,
        DeployMove::Refuse,
        DeployMove::GiveWay,
        DeployMove::Pause,
        DeployMove::Resume,
        DeployMove::Finish,
        DeployMove::RollBack,
        DeployMove::WentBack { ok: true },
        DeployMove::WentBack { ok: false },
        DeployMove::Replace,
        DeployMove::Return,
        DeployMove::Withdraw,
    ];
    let mut found = BTreeSet::new();
    for from in states {
        for by in moves {
            for bits in 0..8_u8 {
                let on = |i: u8| bits & (1 << i) != 0;
                let facts = DeployFacts { free: on(0), needs_approval: on(1), can_return: on(2) };
                if let Some(to) = deployment(from, by, facts) {
                    found.insert((format!("{from:?}"), format!("{to:?}")));
                }
            }
        }
    }
    assert_eq!(found, listed);
}
