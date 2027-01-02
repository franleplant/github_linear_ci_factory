// What happened while someone was away, on one screen (NAV-13). Everything is from the record, in
// Plumbline's own words, and each part says how much it leaves out.
import { useEffect, type ReactNode } from "react";
import { FilePlus } from "lucide-react";
import { Link, useNavigate, useSearchParams } from "react-router";
import { useAll, useRead, useStart } from "../../api/client";
import type { AwayPart, AwayWhole, GoalMoved, Ops } from "../../api/ops.gen";
import { clock, fromServer, list, plural, shortDate, t } from "../../text";
import { By, FormButton, Loaded, Page, Reference, Rows, Section, SelectField, StatusMark, Tabs, Tag, TextField, useKind } from "../../ui";
import { dollars } from "../workflows/common";
import { ChangeIt } from "../chat/Decision";
import { Line } from "./Line";
import "./away.css";
import "./home.css";

const DAY = 24 * 60 * 60_000;
const PARTS: AwayWhole[] = ["decided", "alone", "flags"];
type Happened = Ops["home.away"]["output"];

export function Away() {
  const [query] = useSearchParams();
  const days = Number(query.get("days")) || 0;
  // To the minute, so that asking again a moment later is the same question.
  const since = days ? Math.floor(Date.now() / 60_000) * 60_000 - days * DAY : null;
  const whole = PARTS.find((x) => x === query.get("all")) ?? null;
  const read = useRead("home.away", { since, whole });
  useCaughtUp(read.data !== undefined && days === 0);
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
      <Loaded read={read}>{(all) => <Parts all={all} whole={whole} allOf={allOf} />}</Loaded>
      <p className="small">
        <Link to="/inbox/settings">{t("Get this by email, every day or every Monday")}</Link>
      </p>
    </Page>
  );
}

/** Whoever has it open has read it. Until their next visit it still begins where it did. */
function useCaughtUp(shown: boolean) {
  const start = useStart();
  useEffect(() => {
    // Without this, Now only points here for longer.
    if (shown) void start("home.caught_up", {}).catch(() => undefined);
    // Once for each time this is opened.
  }, [shown]);
}

const outstanding = (part: AwayPart) => part.lines.filter((l) => !l.ordinary);
/** Of those that deserve a look, how many are left out. */
const leftOut = (part: AwayPart) => part.lines.length + part.more - (part.ordinary ?? 0) - outstanding(part).length;

/**
 * The same as text that others can read and add to. It names things only by reference, because whoever
 * reads it may see less than whoever writes it: then a title is not shown to them.
 */
function written(all: Happened): string {
  const count = (part: AwayPart) => part.lines.length + part.more;
  const some = (title: string, part: AwayPart) =>
    part.lines.length === 0
      ? []
      : [
          `## ${title}`,
          "",
          ...outstanding(part).map((l) => `- ${l.about}${l.what ? `: ${fromServer(l.what)}` : ""}${l.see ? ` ${l.see}` : ""}`),
          ...(leftOut(part) ? [`- ${plural(leftOut(part), { one: "{n} more", other: "{n} more" })}`] : []),
          ...(part.ordinary ? [`- ${nothingStandsOut(part.ordinary)}`] : []),
          "",
        ];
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
const nothingStandsOut = (n: number) => plural(n, { one: "{n} in which nothing stands out", other: "{n} in which nothing stands out" });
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
export function CaughtUp(_: { since: number }) {
  const { data } = useRead("home.show", {});
  // A short look since then does not take it away. Only reading it does.
  const since = data?.away_since;
  return since ? <Happenings since={since} /> : null;
}
function Happenings(p: { since: number }) {
  const all = useRead("home.away", {}).data;
  const count = (part: AwayPart) => part.lines.length + part.more;
  const said = !all ? [] : [
    (all.alone.wrong ?? 0) > 0 && plural(all.alone.wrong ?? 0, { one: "{n} change went wrong", other: "{n} changes went wrong" }),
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

function Part(p: { title: string; more?: ReactNode; children: ReactNode[] }) {
  return (
    <Section title={p.title}>
      {p.children.length > 0 && <Rows label={p.title}>{p.children}</Rows>}
      {p.more}
    </Section>
  );
}
/** What a goal's finished tickets are called waits for a press on their number. */
function Finished(p: { goal: GoalMoved }) {
  const { done, finished, about } = p.goal;
  const { kind, id } = useKind(about);
  const many = plural(done, { one: "{n} ticket finished", other: "{n} tickets finished" });
  const left = p.goal.left ?? 0;
  const costly = finished.filter((x) => x.costly != null).length;
  const stands = [
    left > 0 && plural(left, { one: "{n} with something left", other: "{n} with something left" }),
    costly > 0 && plural(costly, { one: "{n} cost far more than the others", other: "{n} cost far more than the others" }),
  ].filter((s) => s !== false);
  if (finished.length === 0) return <span>{many}</span>;
  return (
    <details className="home-finished">
      <summary>{[many, ...stands].join(", ")}</summary>
      <ul>
        {finished.map((x) => (
          <li key={x.about}>
            <Reference subject={x.about} plain /> {x.costly != null && <Tag tone="wait">{t("Cost {amount}, far more than the others", { amount: dollars(x.costly) })}</Tag>} {x.left ? <Tag tone="wait">{t("Something is left")}</Tag> : x.only_said && <Tag>{t("Only its agent says so")}</Tag>}
            {x.said && (
              <span className="away-said" dir="auto">
                {x.said}
              </span>
            )}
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
/** What someone with little time can leave, and what that rests on. */
function Ordinary(p: { n: number; to: string }) {
  return (
    <details className="home-finished small">
      <summary>{nothingStandsOut(p.n)}</summary>
      <p className="muted">
        {t("Someone asked for each change, it is not large, it claims something, and nothing here speaks against that. None was taken back or is said to have brought a fault, and no deployment failed. Nobody read them for you.")}
      </p>
      <p>
        <Link to={p.to}>{t("Show them")}</Link>
      </p>
    </details>
  );
}
/** Nothing at all if nothing of this kind happened: a heading over a sentence that says so takes the room of something that did. */
function Lines(p: { title: string; part: AwayPart; to: string; all: boolean }) {
  const { at_least, ordinary = 0 } = p.part;
  // All of them, if someone asked for all. Otherwise those that nothing stands out about are one line.
  const lines = p.all ? p.part.lines : outstanding(p.part);
  const rest = p.all ? 0 : ordinary;
  if (lines.length === 0 && rest === 0 && !at_least) return null;
  return (
    <Part
      title={p.title}
      more={
        <>
          <More n={p.all ? p.part.more : leftOut(p.part)} atLeast={at_least} to={p.to} />
          {rest > 0 && <Ordinary n={rest} to={p.to} />}
        </>
      }
    >
      {lines.map((l) => (
        <Line
          key={`${l.about} ${l.title}`}
          about={l.about}
          title={l.title}
          what={l.what}
          since={l.at}
          end={
            l.wrong && (
              <StatusMark mark="warn" tone="bad">
                {t("Went wrong")}
              </StatusMark>
            )
          }
          more={
            <>
              {l.see && (
                <span className="away-on-line">
                  <Reference subject={l.see} plain />
                </span>
              )}
              {l.answer && (
                <strong>
                  <bdi>{l.answer}</bdi>
                </strong>
              )}
              {l.by && <By of={l.by} />}
              {l.can_change && (
                <span className="away-on-line">
                  <ChangeIt id={l.about.slice("decision:".length)} />
                </span>
              )}
            </>
          }
        />
      ))}
    </Part>
  );
}

function Parts(p: { all: Happened; whole: AwayWhole | null; allOf: (part: AwayWhole) => string }) {
  const { all, allOf } = p;
  // They are in the Inbox, which is one press away, and need no second list here.
  const waits = all.waits.lines.length + all.waits.more;
  const is = (x: AwayPart) => x.lines.length + x.more > 0 || Boolean(x.at_least);
  const nothing = ![all.alone, all.decided, all.flags].some(is) && all.goals.length === 0;
  return (
    <>
      <p className="muted">
        {t("Since {day}, {time}", { day: shortDate(all.since), time: clock(all.since) })}
        {waits > 0 && (
          <>
            {" · "}
            <Link to="/home">{plural(waits, { one: "{n} thing waits for you", other: "{n} things wait for you" })}</Link>
          </>
        )}
      </p>
      {nothing && <p>{t("Nothing that needs a word.")}</p>}
      <div className="home-away">
        <Lines title={t("Merged or deployed without a person")} part={all.alone} to={allOf("alone")} all={p.whole === "alone"} />
        <Lines title={t("Decided without you")} part={all.decided} to={allOf("decided")} all={p.whole === "decided"} />
        {all.goals.length > 0 && (
          <Part title={t("How your goals moved")} more={<More n={all.more_goals} to="/plans" />}>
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
                    {g.added > 0 && <span>{plural(g.added, { one: "{n} added", other: "{n} added" })}</span>}
                    <span>{plural(g.open, { one: "{n} still open", other: "{n} still open" })}</span>
                    <Finished goal={g} />
                  </>
                }
              />
            ))}
          </Part>
        )}
        <Lines title={t("Flags on the work of agents")} part={all.flags} to={allOf("flags")} all={p.whole === "flags"} />
        {(all.spent.runs > 0 || all.spent.cost > 0) && (
          <Section title={t("Spent")}>
            <p className="home-spent">
              <strong>{dollars(all.spent.cost)}</strong> <span className="muted">{plural(all.spent.runs, { one: "for {n} run", other: "for {n} runs" })}</span>
            </p>
            <p className="muted small">
              {t("By everything that you can see. It is added up by day, so it begins on {day}.", { day: shortDate(all.spent.since) })} <Link to="/workflows/usage">{t("Where it went")}</Link>
            </p>
          </Section>
        )}
      </div>
    </>
  );
}
