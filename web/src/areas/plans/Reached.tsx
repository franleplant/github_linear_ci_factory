// Whether a goal is reached, once every ticket of it is closed (PLAN-6, PLAN-8). Closed tickets do not say so by
// themselves: what was cancelled, left or only guessed stands here, and a person decides.
import type { ReactNode } from "react";
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { GoalOutcome, Ops, RestsOn, Scope } from "../../api/ops.gen";
import { fromServer, number, plural, t } from "../../text";
import { Act, By, FormButton, InBrief, Reference, Section, SelectField, TextField, Time, Who } from "../../ui";
import { dayName } from "../tickets/state";
import { isOver } from "./state";

type Came = GoalOutcome["finished"][number];
const doubts: Partial<Record<RestsOn, string>> = {
  shaken: t("Built on something that was opened again"),
  left: t("Something is left"),
  unproven: t("Without the evidence it needs"),
  guess: t("Rests on a guess"),
};
/** So many stand there at once. More wait behind their number, so that the question stays in view. */
const AT_ONCE = 6;

function Line(p: { ticket: Came["ticket"]; words: string; why?: ReactNode; again?: boolean }) {
  const { ticket: x } = p;
  return (
    <li>
      <div className="came-to-words">
        <span className="came-to-name">
          <Link className="link" to={`/tickets/t/${x.id}`}>
            <bdi>{x.title}</bdi>
          </Link>
          {p.why && <span className="muted">{p.why}</span>}
        </span>
        {p.words && <InBrief text={p.words} />}
      </div>
      {p.again && <Act op="tickets.reopen" of={x.title} label={t("Open again")} input={{ ticket: x.id }} />}
    </li>
  );
}
const wordsOf = (x: Came): string => {
  const own = x.rests_on === "left" ? x.left : x.rests_on === "guess" ? x.assumed : [];
  return !own?.length ? (x.found ?? "") : own.length === 1 ? own[0]! : own.map((w) => `- ${w}`).join("\n");
};
function Folded(p: { title: string; all: Came[] }) {
  if (p.all.length === 0) return null;
  return (
    <Section title={p.title} folded note={number(p.all.length)}>
      <ul className="came-to" aria-label={p.title}>
        {p.all.map((f) => (
          <Line key={f.ticket.id} ticket={f.ticket} words={wordsOf(f)} />
        ))}
      </ul>
    </Section>
  );
}

type Look = NonNullable<Ops["projects.get"]["output"]["look_again"]>;

const wentWell: Record<NonNullable<Look["went"]>, string> = {
  looking: t("is still looking it up"),
  found: t("looked it up"),
  hidden: t("looked it up, and read something that you cannot see"),
  nothing: t("ended without saying what it found"),
  not_started: t("could not look it up"),
};

/** Too early to say, or the day has come: who wanted to look, what for, and what an agent found. */
function LooksAgain(p: { look: Look }) {
  const { look: l } = p;
  return (
    <div className="stacked">
      <p className="ticket-meta">
        <By of={l.by} />
        <span className="muted">{l.due ? t("said to look at it again on {day}", { day: dayName(l.on) }) : t("looks at it again on {day}", { day: dayName(l.on) })}</span>
      </p>
      {l.what && <InBrief text={l.what} />}
      {l.agent && (
        <p className="ticket-meta">
          <Who id={l.agent} />
          <span className="muted">
            {l.went === "not_started" && l.not_started ? t("could not look it up: {why}", { why: fromServer(l.not_started) }) : l.went ? wentWell[l.went] : t("looks it up that day")}
          </span>
          {l.run && <Reference subject={`run:${l.run}`} plain />}
        </p>
      )}
      {l.found && <InBrief text={l.found} />}
    </div>
  );
}
function LookAgain(p: { project: Ops["projects.get"]["output"]["project"] }) {
  const { project: x } = p;
  const agents = useRead("agents.list", { place: `team:${x.teams[0] ?? ""}` as Scope }, x.teams.length > 0).data?.items ?? [];
  return (
    <FormButton
      op="projects.look_again"
      label={t("Look again later")}
      submit={t("Look again then")}
      input={(form) => ({ project: x.id, on: String(form.get("on")), what: String(form.get("what")), agent: String(form.get("agent") ?? "") || null })}
    >
      <TextField name="on" label={t("On which day")} type="date" required defaultValue="" tell={t("Until then nobody is asked.")} />
      <TextField name="what" label={t("What should be true then")} rows={2} hint={t("Such as: twenty orders came this way.")} />
      {agents.length > 0 && (
        <SelectField
          name="agent"
          label={t("Who looks it up first")}
          defaultValue=""
          options={[{ value: "", name: t("Nobody") }, ...agents.filter((a) => !a.paused).map((a) => ({ value: a.member.id, name: a.member.name }))]}
        />
      )}
    </FormButton>
  );
}

export function Reached(p: { detail: Ops["projects.get"]["output"]; add: ReactNode }) {
  const { outcome: o, project: x, look_again: look } = p.detail;
  if (!o)
    return look ? (
      <Section title={t("Is the goal reached?")}>
        <LooksAgain look={look} />
      </Section>
    ) : null;
  const { settled } = o;
  const gone = x.state === "cancelled";
  const again = !isOver(x);
  const doubtful = o.finished.filter((f) => doubts[f.rests_on]);
  const waits = Boolean(look && !look.due && !isOver(x));
  const many = o.cancelled.length + doubtful.length;
  const title = t("Cancelled, left or guessed");
  const against = (
    <ul className="came-to" aria-label={title}>
      {o.cancelled.map((c) => (
        <Line key={c.ticket.id} ticket={c.ticket} words={c.why ?? ""} why={t("Cancelled")} again={again} />
      ))}
      {doubtful.map((f) => (
        <Line key={f.ticket.id} ticket={f.ticket} words={wordsOf(f)} why={doubts[f.rests_on]} again={again} />
      ))}
    </ul>
  );
  return (
    <Section title={settled ? t("What came of it") : gone ? t("Give this goal up?") : t("Is the goal reached?")}>
      <div className="stacked">
        {look && <LooksAgain look={look} />}
        {isOver(x) && x.state_by && (
          <p className="ticket-meta">
            <span className="muted">{settled || look?.due ? (gone ? t("Given up by") : t("Reached, says")) : o.outdated ? t("Tickets were closed after it was marked as done by") : gone ? t("No person has said so yet. Given up by") : t("No person has said so yet. Marked as done by")}</span>
            <By of={x.state_by} />
            {x.state_at && <Time at={x.state_at} />}
          </p>
        )}
        {many > 0 &&
          (settled || waits || many > AT_ONCE ? (
            <Section title={title} folded note={number(many)}>
              {against}
            </Section>
          ) : (
            against
          ))}
        <Folded title={t("Done on an agent's word")} all={o.finished.filter((f) => f.rests_on === "word")} />
        <Folded title={t("Shown, or confirmed by a person")} all={o.finished.filter((f) => f.rests_on === "shown" || f.rests_on === "person")} />
        {(o.hidden ?? 0) > 0 && <p className="muted">{plural(o.hidden ?? 0, { one: "1 ticket is somewhere you cannot see, so what came of it is not here.", other: "{n} tickets are somewhere you cannot see, so what came of them is not here." })}</p>}
        {settled && !gone && !look && (
          <div className="actions">
            <LookAgain project={x} />
          </div>
        )}
        {!settled && (
          <div className="actions">
            <Act op="projects.edit" primary={!waits} label={gone ? t("Give it up") : t("It is reached")} input={{ project: x.id, state: gone ? "cancelled" : "done" }} />
            {!gone && <LookAgain project={x} />}
            {isOver(x) ? <Act op="projects.edit" label={t("It goes on")} input={{ project: x.id, state: "active" }} /> : p.add}
          </div>
        )}
      </div>
    </Section>
  );
}
