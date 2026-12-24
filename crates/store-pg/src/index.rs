//! The index for search (NAV-5), in the full-text search of Postgres.
//!
//! What a word is, is decided in `find::words`, so Postgres is only given words and does no
//! reading of its own. Each word of a title is there a second time behind a `=`.

use crate::{PgStore, count, unavailable};
use find::index::{Entry, Hit, Index, Unavailable, VERSION, Wanted};
use kernel::store::StoreError;
use postgres::{Client, types::ToSql};

pub struct PgIndex(PgStore);

impl PgIndex {
    /// With connections of its own, so that no search holds up a command.
    pub fn new(store: PgStore) -> Self {
        PgIndex(store)
    }
}

/// Of those that fit, how many are put in order. If more fit, some of them may be missing from
/// the best, and whoever looks has to say more.
const RANKED: i64 = 50_000;

fn why(e: StoreError) -> Unavailable {
    Unavailable(format!("{e:?}"))
}
/// Words are letters and digits only, so nothing in them has a meaning in a query.
fn query(w: &Wanted, title: bool, whole: bool) -> String {
    let one = |s: &String| format!("'{}{s}'{}", if title { "=" } else { "" }, if whole { "" } else { ":*" });
    w.sought.words.iter().map(one).collect::<Vec<_>>().join(" & ")
}

impl Index for PgIndex {
    fn read_to(&self, realm: &str) -> Result<u64, Unavailable> {
        let sql = "select seq from found_to where realm = $1 and version = $2";
        let row = self
            .0
            .with(&self.0.reads, |c, _, _| c.query_opt(sql, &[&realm, &VERSION]).map_err(unavailable))
            .map_err(why)?;
        Ok(row.map_or(0, |r| u64::try_from(r.get::<_, i64>(0)).unwrap_or(0)))
    }

    fn write(&self, realm: &str, from: u64, to: u64, put: &[Entry], gone: &[String]) -> Result<bool, Unavailable> {
        let number = |n: u64| i64::try_from(n).unwrap_or(i64::MAX);
        let done = self.0.with(&self.0.writes, |c, _, _| {
            let mut tx = c.transaction().map_err(unavailable)?;
            tx.execute("insert into found_to values ($1, $2, 0) on conflict do nothing", &[&realm, &VERSION])
                .map_err(unavailable)?;
            // This row is locked until the end, so two servers take turns.
            let row = tx.query_one("select version, seq from found_to where realm = $1 for update", &[&realm]);
            let row = row.map_err(unavailable)?;
            let is_ours = row.get::<_, i32>(0) == VERSION;
            if number(from) != if is_ours { row.get(1) } else { 0 } {
                tx.rollback().map_err(unavailable)?;
                return Ok(false);
            }
            if !is_ours {
                tx.execute("delete from found where realm = $1", &[&realm]).map_err(unavailable)?;
            }
            tx.execute("delete from found where realm = $1 and subject = any($2)", &[&realm, &gone])
                .map_err(unavailable)?;
            let sql = "insert into found values ($1, $2, $3, $4, array_to_tsvector($5), $6, $7, $8)
                 on conflict (realm, subject) do update set kind = excluded.kind, place = excluded.place,
                 words = excluded.words, who = excluded.who, open = excluded.open, at = excluded.at";
            let statement = tx.prepare(sql).map_err(unavailable)?;
            for e in put {
                let mut words: Vec<String> = e.words.iter().cloned().collect();
                words.extend(e.title.iter().map(|w| format!("={w}")));
                let with: [&(dyn ToSql + Sync); 8] =
                    [&realm, &e.subject, &e.kind, &e.place, &words, &e.who, &e.open, &number(e.at)];
                tx.execute(&statement, &with).map_err(unavailable)?;
            }
            let sql = "update found_to set version = $2, seq = $3 where realm = $1";
            tx.execute(sql, &[&realm, &VERSION, &number(to)]).map_err(unavailable)?;
            tx.commit().map_err(unavailable)?;
            Ok(true)
        });
        done.map_err(why)
    }

    fn find(&self, realm: &str, w: &Wanted, after: Option<&Hit>, limit: usize) -> Result<Vec<Hit>, Unavailable> {
        // Without words, the latest of what the filters let by, along the index for that.
        let (fits, from) = if w.sought.is_empty() {
            ("3", "$2::text is not null and $3::text is not null and $4::text is not null and $5::text is not null")
        } else {
            let fits = "case when words @@ $2::text::tsquery then 3 when words @@ $3::text::tsquery then 2
                 when words @@ $4::text::tsquery then 1 else 0 end";
            (fits, "words @@ $5::text::tsquery")
        };
        let ranked = if w.sought.is_empty() { "" } else { "limit $13" };
        let sql = format!(
            "select fit, at, subject, place from (
               select {fits} as fit, at, subject, place from found
               where realm = $1 and {from}
                 and ($6::text[] = '{{}}' or kind = any($6))
                 and ($7::text[] = '{{}}' or place = any($7))
                 and not place = any($8::text[])
                 and ($9::text is null or $9 = any(who))
                 and ($10::boolean is null or open = $10)
                 and at >= $11 {ranked}
             ) as fitting
             where $12::int is null or fit < $12 or (fit = $12 and (at < $14 or (at = $14 and subject collate \"C\" > $15)))
             order by fit desc, at desc, subject collate \"C\" limit $16 + 0 * $13::bigint"
        );
        let number = |n: u64| i64::try_from(n).unwrap_or(i64::MAX);
        let queries = [(true, true), (true, false), (false, true), (false, false)].map(|(t, whole)| query(w, t, whole));
        let since = number(w.since.unwrap_or(0));
        let after_fit = after.map(|h| i32::from(h.fit));
        let (after_at, after_subject) = (number(after.map_or(0, |h| h.at)), after.map_or("", |h| &h.subject));
        let limit = count(limit);
        let with: [&(dyn ToSql + Sync); 16] = [
            &realm,
            &queries[0],
            &queries[1],
            &queries[2],
            &queries[3],
            &w.kinds,
            &w.places,
            &w.not_places,
            &w.who,
            &w.open,
            &since,
            &after_fit,
            &RANKED,
            &after_at,
            &after_subject,
            &limit,
        ];
        // How to look best depends on the words, so Postgres works it out for each search.
        let anew = "set local plan_cache_mode = force_custom_plan; set local enable_seqscan = on;
            set local enable_bitmapscan = on";
        let search = |c: &mut Client| {
            let mut tx = c.transaction()?;
            tx.batch_execute(anew)?;
            let rows = tx.query(sql.as_str(), &with)?;
            tx.commit().map(|()| rows)
        };
        let rows = self.0.with(&self.0.reads, |c, _, _| search(c).map_err(unavailable)).map_err(why)?;
        let hit = |r: &postgres::Row| Hit {
            fit: u8::try_from(r.get::<_, i32>(0)).unwrap_or(0),
            at: u64::try_from(r.get::<_, i64>(1)).unwrap_or(0),
            subject: r.get(2),
            place: r.get(3),
        };
        Ok(rows.iter().map(hit).collect())
    }
}
