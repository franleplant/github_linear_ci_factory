// Pausing, stopping or reprioritizing all agent work for a goal, project, team, repository or agent in one
// action (FAC-34). Before anything happens, the dialog shows what it covers and who else is asked.
import { SlidersHorizontal } from "lucide-react";
import { useState } from "react";
import { useRead } from "../api/client";
import type { SteerKind, SteeringOut } from "../api/ops.gen";
import { list, plural, rich, t } from "../text";
import { Act } from "./act";
import { FormButton, SelectField, TextField } from "./form";
import { usePlaces } from "./publishing";
import { RefusalText } from "./states";
import { StatusMark } from "./status";
import { Reference } from "./things";
import { Time } from "./time";
import { By, Who } from "./who";

const kinds: { value: SteerKind; name: string }[] = [
  { value: "pause", name: t("Pause it") },
  { value: "stop", name: t("Stop it, and give the tickets back") },
  { value: "priority", name: t("Change its priority") },
];
const priorities = [t("Urgent"), t("High"), t("Medium"), t("Low"), t("Lowest")].map((name, i) => ({ value: String(i), name }));
const HOUR = 3_600_000;
const lengths = [
  { value: "", name: t("Until someone resumes it") },
  { value: "1", name: t("For an hour") },
  { value: "4", name: t("For 4 hours") },
  { value: "24", name: t("For a day") },
  { value: "168", name: t("For a week") },
];

function usePlaceNames(): (all: string[]) => string {
  const known = usePlaces();
  return (all) => list(all.map((s) => known.find((x) => x.value === s)?.name ?? s.slice(s.indexOf(":") + 1)));
}

/** What it covers now, and what happens to each. */
function Covers(p: { of: string; kind: SteerKind }) {
  const read = useRead("fleet.covers", { of: p.of, kind: p.kind });
  const names = usePlaceNames();
  if (read.error) return <RefusalText error={read.error} />;
  const c = read.data;
  if (!c) return <p className="muted">{t("Looking at what this covers.")}</p>;
  const now = c.work.filter((w) => w.now);
  const later = c.work.length - now.length;
  return (
    <div className="steer-covers">
      {now.length === 0 ? (
        <p>{p.of.startsWith("agent:") ? t("It works on nothing now.") : t("No agent works on this now.")}</p>
      ) : (
        <ul aria-label={t("What goes on now")}>
          {now.map((w) => (
            <li key={w.about}>
              {w.about.startsWith("run:") ? <bdi>{w.title}</bdi> : <Reference subject={w.about} plain />}
              <span className="small muted">
                {w.member && <Who id={w.member} />} {!w.yours && t("asks first")}
              </span>
            </li>
          ))}
        </ul>
      )}
      <p className="small muted">
        {later > 0 && plural(later, { one: "It also covers {n} open ticket that no agent has yet.", other: "It also covers {n} open tickets that no agent has yet." })}{" "}
        {c.unseen > 0 && plural(c.unseen, { one: "{n} more piece of work is in a place that you cannot see.", other: "{n} more pieces of work are in places that you cannot see." })}
      </p>
      {(c.asks.length > 0 || c.asks_unseen > 0) && (
        <p>
          {c.asks.length > 0 && t("You do not manage {places}. Someone who does is asked, and nothing changes there until they agree.", { places: names(c.asks) })}{" "}
          {c.asks_unseen > 0 && plural(c.asks_unseen, { one: "Someone is also asked for {n} place that you cannot see.", other: "Someone is also asked for {n} places that you cannot see." })}
        </p>
      )}
      {c.itself && p.kind === "pause" && <p>{t("You decide over this agent. While it is paused it can do nothing at all here, and neither can anything that it added.")}</p>}
      <p className="small muted">{p.of.startsWith("agent:") ? t("If it runs elsewhere, it is kept from going on here, and its own program is not stopped.") : t("Work of people is left alone. An agent that runs elsewhere is kept from going on here, and its own program is not stopped.")}</p>
    </div>
  );
}

export function SteerButton(p: { of: string }) {
  const [kind, setKind] = useState<SteerKind>("pause");
  return (
    <FormButton
      op="fleet.steer"
      icon={<SlidersHorizontal aria-hidden="true" />}
      submit={kind === "pause" ? t("Pause agent work") : kind === "stop" ? t("Stop agent work") : t("Change priority")}
      lasting={kind === "pause" ? t("Their machines hold still for up to two hours, and they go on there when you resume. After that, what they did not push is gone.") : kind === "stop" ? t("Tasks clean up and end. This cannot be undone.") : t("Each ticket's history says who changed it.")}
      input={(form) => {
        const hours = Number(form.get("hours"));
        return {
          of: p.of,
          kind,
          why: String(form.get("why")),
          ...(kind === "pause" && hours > 0 ? { until: Date.now() + hours * HOUR } : {}),
          ...(kind === "priority" ? { priority: Number(form.get("priority")) } : {}),
        };
      }}
    >
      <SelectField name="kind" label={t("What to do with it")} options={kinds} onChange={(k) => setKind(k as SteerKind)} />
      {kind === "pause" && <SelectField name="hours" label={t("For how long")} options={lengths} />}
      {kind === "priority" && <SelectField name="priority" label={t("New priority")} options={priorities} defaultValue="1" {...(p.of.startsWith("project:") ? { tell: t("Every ticket gets the same priority, so the order they have now is lost. To bring this goal forward, put it first instead.") } : {})} />}
      <Covers of={p.of} kind={kind} />
      <TextField name="why" label={t("Why")} hint={t("The agents and whoever is asked see it.")} maxLength={500} required />
    </FormButton>
  );
}

function headline(x: SteeringOut): string {
  const s = x.steering;
  if (s.kind === "stop") return t("Agent work was stopped");
  if (s.kind === "priority") return t("Agent work got another priority");
  return x.holds ? t("Agent work is paused") : t("Agent work was paused, and goes on");
}

/** One action, with who has not caught up with it, and what can be done about it. */
export function SteeringCard(p: { x: SteeringOut; named?: boolean }) {
  const { steering: s, holds, can_resume, can_answer, not_caught_up, unseen } = p.x;
  const names = usePlaceNames();
  const waits = s.places.filter((x) => x.agreed == null).map((x) => x.place);
  const refused = s.places.filter((x) => x.agreed === false).map((x) => x.place);
  return (
    <div className="notice boxed steering" data-holds={holds}>
      <header>
        <strong>
          <StatusMark mark={holds ? "paused" : "done"} {...(holds ? { tone: "wait" as const } : {})}>
            {headline(p.x)}
          </StatusMark>
        </strong>
        {p.named && <Reference subject={s.of} plain />}
      </header>
      <p>
        <q dir="auto">{s.why}</q>{" "}
        <span className="muted small">
          <By of={s.by} /> <Time at={s.at} />
          {holds && s.until != null && <> {rich("and goes on {when}", { when: <Time at={s.until} /> })}</>}
        </span>
      </p>
      {waits.length > 0 && <p>{t("It waits for someone who manages {places} to agree.", { places: names(waits) })}</p>}
      {refused.length > 0 && <p>{t("It does not count for {places}.", { places: names(refused) })}</p>}
      {unseen > 0 && <p className="muted small">{plural(unseen, { one: "It is also about {n} place that you cannot see.", other: "It is also about {n} places that you cannot see." })}</p>}
      {not_caught_up.length > 0 && (
        <details open>
          <summary>{plural(not_caught_up.length, { one: "{n} agent has not said where it stands since", other: "{n} agents have not said where they stand since" })}</summary>
          <ul>
            {not_caught_up.map((x) => (
              <li key={`${x.ticket} ${x.member}`}>
                <Who id={x.member} /> <Reference subject={`ticket:${x.ticket}`} plain />
              </li>
            ))}
          </ul>
        </details>
      )}
      <div className="actions">
        {can_resume && <Act op="fleet.resume" input={{ steering: s.id }} done={t("Agents go on")} />}
        {can_answer.map((place) => (
          <span key={place} className="actions">
            <Act op="fleet.answer_steer" primary input={{ steering: s.id, place, agree: true }} label={t("Agree for {place}", { place: names([place]) })} />
            <Act op="fleet.answer_steer" input={{ steering: s.id, place, agree: false }} label={t("Not for {place}", { place: names([place]) })} />
          </span>
        ))}
      </div>
    </div>
  );
}

/** What holds now for one goal, project, team, repository or agent, or for everything. Nothing if there is none. */
export function Steered(p: { of?: string }) {
  const open = useRead("fleet.steerings", p.of ? { of: p.of } : {}).data?.open ?? [];
  return (
    <>
      {open.map((x) => (
        <SteeringCard key={x.steering.id} x={x} named={!p.of} />
      ))}
    </>
  );
}
