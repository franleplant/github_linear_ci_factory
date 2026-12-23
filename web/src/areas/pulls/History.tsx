// Its versions and commits, and everything that happened to it.
import { useState } from "react";
import { useRead } from "../../api/client";
import { t } from "../../text";
import { By, Loaded, Row, Rows, Section, Time } from "../../ui";
import { sentence } from "./happened";
import { tabOf } from "./state";
import type { Detail } from "./types";

const PAGE = 50;
function Moments(p: { pull: number; before: number | undefined; onMore: ((n: number) => void) | undefined }) {
  const items = useRead("pulls.history", { pull: p.pull, ...(p.before ? { before: p.before } : {}) }).data ?? [];
  const last = items.at(-1);
  return (
    <>
      {items.map((h, i) => {
        const said = sentence(h);
        return (
          said && (
            <li key={`${h.seq}:${i}`}>
              <span className="pulls-sentence">{said}</span>
              <Time at={h.at} />
            </li>
          )
        );
      })}
      {p.onMore && last && items.length >= PAGE && (
        <li>
          <button type="button" className="button quiet" onClick={() => p.onMore?.(last.seq)}>
            {t("Show earlier")}
          </button>
        </li>
      )}
    </>
  );
}

export function History(p: { detail: Detail }) {
  const { pull: x } = p.detail;
  const versions = useRead("pulls.versions", { pull: x.id });
  const commits = useRead("pulls.commits", { pull: x.id });
  const repo = useRead("code.repository", { repo: x.repo }).data?.name;
  const [before, setBefore] = useState<number[]>([]);
  const why = { opened: t("Opened"), pushed: t("New commits"), rewritten: t("Replaced earlier commits"), reopened: t("Reopened") };
  return (
    <>
      <Section title={t("Versions")}>
        <Loaded read={versions}>
          {(v) => (
            <Rows label={t("Versions")}>
              {[...v.versions].reverse().map((y) => (
                <Row
                  key={y.number}
                  lead={<span className="tabular muted">{y.number}</span>}
                  title={why[y.why]}
                  {...(y.number < x.versions ? { to: tabOf(x.id, "code", `?since=${y.number}`) } : {})}
                  meta={
                    <span className="pull-meta">
                      {y.number < x.versions && t("See what changed since")}
                      <By of={y.by} /> <span className="mono">{y.head.slice(0, 9)}</span> <Time at={y.at} />
                    </span>
                  }
                />
              ))}
            </Rows>
          )}
        </Loaded>
      </Section>
      <Section title={t("Commits")}>
        <Loaded read={commits} empty={(c) => c.commits.length === 0 && <p className="muted">{t("{branch} has all of them.", { branch: x.into })}</p>}>
          {(c) => (
            <Rows label={t("Commits")}>
              {c.commits.map((y) => (
                <Row
                  key={y.id}
                  title={y.title || t("No message")}
                  {...(repo ? { to: `/code/${encodeURIComponent(repo)}/commit/${y.id}` } : {})}
                  meta={
                    <span className="pull-meta">
                      {y.pushed_by ? <By of={y.pushed_by} /> : <bdi>{y.author}</bdi>} <span className="mono">{y.id.slice(0, 9)}</span> <Time at={y.at} />
                    </span>
                  }
                />
              ))}
            </Rows>
          )}
        </Loaded>
      </Section>
      <Section title={t("What happened")}>
        <ol className="moments">
          {[undefined, ...before].map((b, i) => (
            <Moments key={b ?? "now"} pull={x.id} before={b} onMore={i === before.length ? (n) => setBefore([...before, n]) : undefined} />
          ))}
        </ol>
      </Section>
    </>
  );
}
