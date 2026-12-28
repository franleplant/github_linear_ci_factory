// What happened while someone was away, on one screen (NAV-13). Everything is from the record, in
// Plumbline's own words, and each part says how much it leaves out.
import type { ReactNode } from "react";
import { FilePlus } from "lucide-react";
import { Link, useNavigate, useSearchParams } from "react-router";
import { useAll, useRead } from "../../api/client";
import type { AwayPart, AwayWhole, GoalMoved, Ops } from "../../api/ops.gen";
import { clock, fromServer, list, plural, shortDate, t } from "../../text";
import { By, FormButton, Loaded, Page, Reference, Rows, Section, SelectField, StatusMark, Tabs, TextField, useKind } from "../../ui";
import { dollars } from "../workflows/common";
import { Line } from "./Line";
import "./home.css";

const DAY = 24 * 60 * 60_000;
const LONG = 8 * 60 * 60_000;
const PARTS: AwayWhole[] = ["waits", "decided", "alone", "flags"];
type Happened = Ops["home.away"]["output"];

export function Away() {
  const [query] = useSearchParams();
  const days = Number(query.get("days")) || 0;
  // To the minute, so that asking again a moment later is the same question.
  const since = days ? Math.floor(Date.now() / 60_000) * 60_000 - days * DAY : null;
  const whole = PARTS.find((x) => x === query.get("all")) ?? null;
  const read = useRead("home.away", { since, whole });
  const at = (n: number) => (n ? `/home/away?days=${n}` : "/home/away");
  const allOf = (part: AwayWhole) => `/home/away?${days ? `days=${days}&` : ""}all=${part}`;
  return (
    <Page
      title={t("Since you were away")}
      crumbs={[{ name: t("Inbox"), to: "/home" }]}
      wide
      actions={read.data && <Report all={read.data} />}
      tabs={
        <Tabs
          label={t("Since when")}
          at={at(days)}
          tabs={[
            { to: at(0), name: t("Your last visit") },
            { to: at(1), name: t("A day ago") },
            { to: at(7), name: t("A week ago") },
            { to: at(30), name: t("A month ago") },
          ]}
        />
      }
    >
      <Loaded read={read}>{(all) => <Parts all={all} allOf={allOf} />}</Loaded>
      <p className="small">
        <Link to="/inbox/settings">{t("Get this by email, every day or every Monday")}</Link>
      </p>
    </Page>
  );
}

/**
 * The same as text that others can read and add to. It names things only by reference, because whoever
 * reads it may see less than whoever writes it: then a title is not shown to them.
 */
function written(all: Happened): string {
  const count = (part: AwayPart) => part.lines.length + part.more;
  const some = (title: string, part: AwayPart) =>
    part.lines.length === 0 ? [] : [`## ${title}`, "", ...part.lines.map((l) => `- ${l.about}${l.what ? `: ${fromServer(l.what)}` : ""}`), ...(part.more ? [`- ${plural(part.more, { one: "{n} more", other: "{n} more" })}`] : []), ""];
  const goals = all.goals.flatMap((g) => [
    `- ${g.about}: ${list([plural(g.done, { one: "{n} ticket finished", other: "{n} tickets finished" }), plural(g.added, { one: "{n} added", other: "{n} added" }), plural(g.open, { one: "{n} still open", other: "{n} still open" })])}`,
    ...g.finished.slice(0, 5).map((x) => `  - ${x.about}`),
    ...(g.done > 5 ? [`  - ${plural(g.done - Math.min(5, g.finished.length), { one: "{n} more", other: "{n} more" })}`] : []),
  ]);
  return [
    `${plural(all.done, { one: "{n} ticket finished", other: "{n} tickets finished" })}, ${plural(count(all.alone), { one: "{n} change merged or deployed without a person", other: "{n} changes merged or deployed without a person" })}. ${t("Work that Plumbline ran cost {amount}. What agents elsewhere cost is not in it.", { amount: dollars(all.spent.cost) })}`,
    "",
    ...(goals.length ? [`## ${t("How the goals moved")}`, "", ...goals, ""] : []),
    ...some(t("Decided without us"), all.decided),
    ...some(t("Merged or deployed without a person"), all.alone),
    ...some(t("Flags on the work of agents"), all.flags),
  ].join("\n");
}
/** For whoever tells others about it, such as at the end of a week. Nothing is sent: it is a document to go on with. */
function Report(p: { all: Happened }) {
  const go = useNavigate();
  const teams = (useAll("access.teams", {}).data?.items ?? []).filter((x) => x.access !== "read").map((x) => ({ value: x.scope.slice("team:".length), name: x.name }));
  const { since } = p.all;
  if (teams.length === 0) return null;
  return (
    <FormButton
      op="documents.create"
      label={t("Write a report")}
      icon={<FilePlus aria-hidden="true" />}
      submit={t("Write it")}
      about="report"
      input={(form) => ({ title: String(form.get("title")), team: String(form.get("team")), text: written(p.all) })}
      onDone={(d) => void go(`/docs/d/${d.id}`)}
    >
      <TextField name="title" label={t("Title")} required maxLength={200} defaultValue={t("What happened from {from} to {to}", { from: shortDate(since), to: shortDate(Date.now()) })} />
      <SelectField name="team" label={t("Who reads it")} tell={t("Whoever can read there can read it. Names of what they may not see are left out.")} options={teams} />
      <p className="hint">{t("You get a document with what is on this page, to change and add to.")}</p>
    </FormButton>
  );
}

/** After more than a night away, Now begins with what happened, in one line that opens the rest. */
export function CaughtUp(p: { since: number }) {
  return Date.now() - p.since > LONG ? <Happenings since={p.since} /> : null;
}
function Happenings(p: { since: number }) {
  const all = useRead("home.away", {}).data;
  const count = (part: AwayPart) => part.lines.length + part.more;
  const said = !all ? [] : [
    all.stuck > 0 && plural(all.stuck, { one: "{n} goal is stuck", other: "{n} goals are stuck" }),
    count(all.decided) > 0 && plural(count(all.decided), { one: "{n} thing was decided without you", other: "{n} things were decided without you" }),
    all.done > 0 && plural(all.done, { one: "{n} ticket finished", other: "{n} tickets finished" }),
    count(all.alone) > 0 && plural(count(all.alone), { one: "{n} change merged or deployed without a person", other: "{n} changes merged or deployed without a person" }),
  ].filter((x) => x !== false);
  // It has its place from the start. If it came later, everything below would move under whoever is about to press it.
  const what = !all ? "" : said.length === 0 ? t("Nothing that needs a word.") : `${list(said)}.`;
  return (
    <p className="home-since" title={`${what} ${t("From {day}, {time}", { day: shortDate(p.since), time: clock(p.since) })}`}>
      <Link to="/home/away">{t("Since you were away")}</Link>
      <span className="muted">{what}</span>
    </p>
  );
}

function Part(p: { title: string; none: string; empty: boolean; more?: ReactNode; children: ReactNode }) {
  return (
    <Section title={p.title}>
      {p.empty ? <p className="muted small">{p.none}</p> : <Rows label={p.title}>{p.children}</Rows>}
      {p.more}
    </Section>
  );
}
/** What a goal's finished tickets are called waits for a press on their number. */
function Finished(p: { goal: GoalMoved }) {
  const { done, finished, about } = p.goal;
  const { kind, id } = useKind(about);
  const many = plural(done, { one: "{n} ticket finished", other: "{n} tickets finished" });
  if (finished.length === 0) return <span>{many}</span>;
  return (
    <details className="home-finished">
      <summary>{many}</summary>
      <ul>
        {finished.map((x) => (
          <li key={x.about}>
            <Reference subject={x.about} plain />
          </li>
        ))}
        {done > finished.length && kind && (
          <li>
            <Link to={kind.to(id)}>{plural(done - finished.length, { one: "{n} more", other: "{n} more" })}</Link>
          </li>
        )}
      </ul>
    </details>
  );
}
/** How many are left out, and where they are. */
function More(p: { n: number; atLeast?: boolean | undefined; to: string }) {
  if (p.n === 0 && !p.atLeast) return null;
  const left = p.atLeast ? plural(p.n, { one: "At least {n} more", other: "At least {n} more" }) : plural(p.n, { one: "{n} more", other: "{n} more" });
  return (
    <p className="small">
      <Link to={p.to}>{left}</Link>
    </p>
  );
}
function Lines(p: { title: string; none: string; part: AwayPart; to: string }) {
  const { lines, more, at_least } = p.part;
  return (
    <Part title={p.title} none={p.none} empty={lines.length === 0} more={<More n={more} atLeast={at_least} to={p.to} />}>
      {lines.map((l) => (
        <Line
          key={l.about}
          about={l.about}
          title={l.title}
          what={l.what}
          since={l.at}
          more={
            <>
              {l.answer && (
                <strong>
                  <bdi>{l.answer}</bdi>
                </strong>
              )}
              {l.by && <By of={l.by} />}
            </>
          }
        />
      ))}
    </Part>
  );
}

function Parts(p: { all: Happened; allOf: (part: AwayWhole) => string }) {
  const { all, allOf } = p;
  return (
    <>
      <p className="muted">
        {t("Since {day}, {time}", { day: shortDate(all.since), time: clock(all.since) })}
      </p>
      <div className="home-away">
        <Lines title={t("Waits for you now")} none={t("Nothing waits for you.")} part={all.waits} to={allOf("waits")} />
        <Lines title={t("Decided without you")} none={t("Nothing that concerns you was decided without you.")} part={all.decided} to={allOf("decided")} />
        <Part title={t("How your goals moved")} none={t("No goal that you lead or follow moved, and none is stuck.")} empty={all.goals.length === 0} more={<More n={all.more_goals} to="/plans" />}>
          {all.goals.map((g) => (
            <Line
              key={g.about}
              about={g.about}
              title={g.title}
              what=""
              more={
                <>
                  {g.stuck && (
                    <StatusMark mark="warn" tone="bad">
                      {t("Stuck")}
                    </StatusMark>
                  )}
                  <span>{plural(g.added, { one: "{n} added", other: "{n} added" })}</span>
                  <span>{plural(g.open, { one: "{n} still open", other: "{n} still open" })}</span>
                  <Finished goal={g} />
                </>
              }
            />
          ))}
        </Part>
        <Lines title={t("Merged or deployed without a person")} none={t("Nothing of yours merged or was deployed without a person.")} part={all.alone} to={allOf("alone")} />
        <Lines title={t("Flags on the work of agents")} none={t("Nothing was flagged.")} part={all.flags} to={allOf("flags")} />
        <Section title={t("Spent")}>
          <p className="home-spent">
            <strong>{dollars(all.spent.cost)}</strong> <span className="muted">{plural(all.spent.runs, { one: "for {n} run", other: "for {n} runs" })}</span>
          </p>
          <p className="muted small">
            {t("By everything that you can see. It is added up by day, so it begins on {day}.", { day: shortDate(all.spent.since) })} <Link to="/workflows/usage">{t("Where it went")}</Link>
          </p>
        </Section>
      </div>
    </>
  );
}
