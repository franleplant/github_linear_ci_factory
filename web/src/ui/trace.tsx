// How something came to be and what came of it, on the page of every object that is part of it
// (NAV-8). Everything hangs on one line, from who asked for it to where it runs.
import { Link } from "react-router";
import { useRead } from "../api/client";
import type { TraceItem, TraceStage, TraceState } from "../api/ops.gen";
import { fromServer, t } from "../text";
import { Side } from "./page";
import { type Mark, StatusMark, type Tone } from "./status";
import { useKind } from "./things";
import { Time } from "./time";
import { By } from "./who";

const TRACED = ["ticket", "pull", "run", "release", "deployment"];
export const canTrace = (subject: string): boolean => TRACED.includes(subject.split(":")[0] ?? "");

const stages = (): Record<TraceStage, string> => ({
  request: t("Request"),
  ticket: t("Ticket"),
  run: t("Runs"),
  pull_request: t("Pull request"),
  evidence: t("Evidence"),
  merge: t("Merge"),
  release: t("Release"),
  deployment: t("Deployment"),
});
const marks: Record<TraceState, [Mark, Tone | undefined]> = {
  waiting: ["empty", undefined],
  going: ["half", "active"],
  good: ["done", "good"],
  bad: ["failed", "bad"],
  off: ["crossed", undefined],
};

function Item(p: { item: TraceItem; here: boolean; untitled: boolean }) {
  const { item } = p;
  const { kind, id } = useKind(item.about);
  const [mark, tone] = marks[item.state];
  const title = <bdi>{item.title}</bdi>;
  // A request is its ticket, and a merge its pull request: they are links to it already above.
  const isLink = kind && !p.here;
  return (
    <li aria-current={p.here ? "true" : undefined}>
      {p.untitled ? null : isLink ? <Link to={kind.to(id)}>{title}</Link> : <span className="trace-title">{title}</span>}
      <span className="trace-how">
        <StatusMark mark={mark} {...(tone && { tone })}>
          {fromServer(item.what)}
        </StatusMark>
        {item.by && <By of={item.by} />}
        <Time at={item.at} />
      </span>
    </li>
  );
}

/** Where there are many of a kind, one line each. Who and when is on the page of each. */
function Short(p: { item: TraceItem }) {
  const { kind, id } = useKind(p.item.about);
  const [mark, tone] = marks[p.item.state];
  const title = <bdi>{p.item.title}</bdi>;
  return (
    <li className="trace-short">
      {kind ? <Link to={kind.to(id)}>{title}</Link> : <span className="trace-title">{title}</span>}
      <StatusMark mark={mark} {...(tone && { tone })}>
        {fromServer(p.item.what)}
      </StatusMark>
    </li>
  );
}

export function Trace(p: { subject: string }) {
  const { data } = useRead("trace.show", { of: p.subject });
  const names = stages();
  // Often the request is the ticket itself. Its title is then said once, below who asked for it. On the
  // page of the ticket that is among its details.
  const tickets = new Set(data?.items.filter((i) => i.stage === "ticket").map((i) => i.about));
  const items = data?.items.filter((i) => i.stage !== "request" || i.about !== p.subject) ?? [];
  const parts = (Object.keys(names) as TraceStage[]).map((stage) => ({ stage, items: items.filter((i) => i.stage === stage) })).filter((s) => s.items.length > 0);
  // Something nobody asked for elsewhere, and of which nothing came yet, has no way to show.
  if (!parts.some((s) => s.items.some((i) => i.about !== p.subject))) return null;
  return (
    <Side title={t("Trace")}>
      <ol className="trace" aria-label={t("From who asked for it to where it is now")}>
        {parts.map((s) => (
          <li key={s.stage}>
            <span className="trace-stage">{names[s.stage]}</span>
            <ul>
              {s.items.map((i) => (s.items.length > 3 && i.about !== p.subject ? <Short key={i.about} item={i} /> : (
                <Item key={i.about} item={i} untitled={s.stage === "request" && tickets.has(i.about)} here={i.about === p.subject && s.stage !== "request" && s.stage !== "merge"} />
              )))}
            </ul>
          </li>
        ))}
      </ol>
      {data?.cut && <p className="muted">{t("There is more than fits here. Open one of these to see what is around it.")}</p>}
    </Side>
  );
}
