// What starts a workflow: something that happens, a time, or someone (WF-2).
import { Plus, Trash2 } from "lucide-react";
import { useState } from "react";
import { useAll, useCatalog, useRead } from "../../api/client";
import type { Scope, WorkflowDefinition, WorkflowProblem, WorkflowTrigger } from "../../api/ops.gen";
import { moment as time, t } from "../../text";
import { type Option, Picker, useMembers, usePlaces } from "../../ui";
import { categories } from "../tickets/state";
import { readSchedule } from "../workflows/cron";
import { saySchedule } from "../workflows/schedule";
import { readMoment, writeMoment } from "./conditions";
import { Choose, Labelled, Line, Tick } from "./fields";
import { type Moment, moments, sayTrigger } from "./moments";

type Other = "event" | "service" | "schedule" | "request" | "by_hand" | "called";
/** What connected services say happened. */
const ARRIVED = "connection.received";
const orNone = (s: string): string | null => (s.trim() === "" ? null : s);
const here = Intl.DateTimeFormat().resolvedOptions().timeZone;

const sourceOf = (x: WorkflowTrigger): string => (x.event === ARRIVED ? "service" : x.event != null ? (readMoment(x)?.id ?? "event") : x.schedule != null ? "schedule" : x.request != null ? "request" : x.called ? "called" : x.by_hand ? "by_hand" : "");
const others: Record<Other, { name: string; new: WorkflowTrigger }> = {
  schedule: { name: t("At certain times"), new: { schedule: "0 9 * * 1-5", zone: here } },
  by_hand: { name: t("Someone starts it"), new: { by_hand: true } },
  event: { name: t("Something else in Plumbline"), new: { event: "" } },
  service: { name: t("Something happens in a connected service"), new: { event: ARRIVED } },
  request: { name: t("Another service calls"), new: { request: "hook", signed_with: "" } },
  called: { name: t("Another workflow runs it"), new: { called: true } },
};
const sources = [...moments.map((m) => ({ value: m.id, name: m.name })), ...Object.entries(others).map(([value, x]) => ({ value, name: x.name }))];

/** One of these, at `place`. What happens in teams is heard in all of them where the workflow is everyone's. */
function begin(source: string, place: Scope): WorkflowTrigger {
  const m = moments.find((x) => x.id === source);
  if (!m) return others[source as Other].new;
  const inside = place === "org" && !m.in;
  return { ...writeMoment({}, { id: m.id }), ...(inside ? { everywhere: true } : {}) };
}

/** Every kind of event there is, with what each means. */
export function useEvents(): Option[] {
  return (useCatalog().data?.events ?? []).map((e) => ({ value: e.kind, name: e.kind, note: e.about, also: e.about }));
}

type Props = { place: Scope; definition: WorkflowDefinition; problems: WorkflowProblem[]; onChange: (definition: WorkflowDefinition) => void };
export function Starts(p: Props) {
  const { definition: d } = p;
  const on = d.on ?? [];
  const set = (next: WorkflowTrigger[]) => p.onChange({ ...d, on: next });
  return (
    <>
      <h2>{t("What starts it")}</h2>
      {on.map((x, i) => (
        <One
          // Its place is all it has while it is changed.
          key={i}
          x={x}
          place={p.place}
          problem={(field) => p.problems.find((q) => q.step == null && (q.field === `on.${field}` || q.field === field) && on.length === 1)?.message}
          onChange={(to) => set(on.map((y, n) => (n === i ? to : y)))}
          onRemove={() => set(on.filter((_, n) => n !== i))}
        />
      ))}
      {on.length === 0 ? (
        <Choose label={t("When")} value="" options={sources} onChange={(v) => set([begin(v, p.place)])} />
      ) : (
        <button type="button" className="button quiet" onClick={() => set([...on, begin("created", p.place)])}>
          <Plus aria-hidden="true" />
          {t("Add another")}
        </button>
      )}
    </>
  );
}

function One(p: { x: WorkflowTrigger; place: Scope; problem: (field: string) => string | undefined; onChange: (to: WorkflowTrigger) => void; onRemove: () => void }) {
  const { x, problem } = p;
  const source = sourceOf(x);
  const events = useEvents();
  const read = readMoment(x);
  const moment = moments.find((m) => m.id === read?.id);
  const one = (more: Partial<WorkflowTrigger>) => p.onChange({ ...x, ...more });
  const change = (more: Partial<NonNullable<typeof read>>) => read && p.onChange(writeMoment(x, { ...read, ...more }));
  const inside = moment?.in;
  // Where it is chosen is a question of its own only for what happens in one repository or channel.
  const where = x.event != null && source !== "service" && <Where x={x} place={p.place} only={inside} onChange={one} />;
  const more = Boolean(read?.byPerson || read?.rest || (!inside && x.place) || problem("when"));
  return (
    <fieldset className="one">
      <legend dir="auto">{sayTrigger(x)}</legend>
      <Choose label={t("When")} value={source} options={sources} onChange={(v) => p.onChange(begin(v, p.place))} />
      {read && moment?.asks && <Asked asks={moment.asks} value={read.value} onChange={(value) => change({ value })} />}
      {source === "event" && <EventChoice value={x.event ?? ""} events={events} onChange={(event) => one({ event })} problem={problem("event")} />}
      {(inside || source === "event") && where}
      {source === "service" && <OfService x={x} onChange={one} />}
      {source === "schedule" && <Times x={x} onChange={one} problem={problem} />}
      {source === "request" && (
        <>
          <Line label={t("Name at the end of its address")} mono value={x.request ?? ""} onChange={(request) => one({ request })} problem={problem("request")} />
          <Line label={t("Secret that its requests are signed with")} mono value={x.signed_with ?? ""} onChange={(signed_with) => one({ signed_with })} problem={problem("signed_with")} />
        </>
      )}
      {source === "by_hand" && <Tick label={t("Lends its access")} hint={t("Whoever starts it can do through it what they could not do themselves.")} value={x.lends_access ?? false} onChange={(lends_access) => one({ lends_access })} />}
      <details open={more || undefined}>
        <summary>{read && !inside ? t("Where, and only if") : t("Only if")}</summary>
        {read && !inside && where}
        {read && <Tick label={t("Only if a person did it")} hint={t("So that work by agents and workflows does not start it.")} value={read.byPerson} onChange={(byPerson) => change({ byPerson })} />}
        <Line label={read ? t("Another condition") : t("Only if")} mono hint={t("Such as event.about.type == 'bug'. Always if empty.")} value={(read ? read.rest : x.when) ?? ""} onChange={(when) => (read ? change({ rest: when }) : one({ when: orNone(when) }))} problem={problem("when")} />
      </details>
      <button type="button" className="button quiet" onClick={p.onRemove}>
        <Trash2 aria-hidden="true" />
        {t("Remove")}
      </button>
    </fieldset>
  );
}

function Where(p: { x: WorkflowTrigger; place: Scope; only: Moment["in"] | undefined; onChange: (more: Partial<WorkflowTrigger>) => void }) {
  const { x, only } = p;
  const places = usePlaces();
  const channels = useAll("chat.channels", {}, only === "channel").data?.items ?? [];
  const isHere = !only || p.place.startsWith(`${only}:`);
  const all = only === "channel" ? channels.filter((c) => c.name).map((c) => ({ value: `channel:${c.id}`, name: `#${c.name}` })) : only ? places.filter((q) => q.value.startsWith(`${only}:`)) : places;
  const options = [
    ...(isHere ? [{ value: "", name: t("Where it belongs") }] : []),
    ...(only === "channel" ? [] : [{ value: "org", name: only ? t("Every repository") : t("The whole organization") }]),
    ...all,
  ];
  return (
    <>
      <Choose label={t("Where")} options={options} value={x.place ?? (x.everywhere && p.place === "org" ? "org" : "")} onChange={(place) => p.onChange({ place: orNone(place) as Scope | null, everywhere: place === "org" })} />
      {!only && !x.place?.startsWith("repo:") && p.place !== "org" && x.place !== "org" && (
        <Tick label={t("Also in the teams inside it")} value={x.everywhere ?? false} onChange={(everywhere) => p.onChange({ everywhere })} />
      )}
    </>
  );
}

function Asked(p: { asks: NonNullable<Moment["asks"]>; value: string; onChange: (value: string) => void }) {
  const { asks } = p;
  const labels = useRead("tickets.labels", {}, asks.what === "label").data ?? [];
  const members = useMembers();
  if (asks.what === "label") return <Line label={asks.label} placeholder={asks.without} suggest={[...new Set(labels.map((l) => l.name))].sort()} value={p.value} onChange={(v) => p.onChange(v.replaceAll("'", ""))} />;
  const options = asks.what === "category" ? Object.entries(categories).map(([value, c]) => ({ value, name: c.name })) : [...members.values()].filter((m) => m.active).map((m) => ({ value: m.id, name: m.name }));
  return <Choose label={asks.label} value={p.value} options={[{ value: "", name: asks.without }, ...options]} onChange={p.onChange} />;
}

type Often = "hour" | "day" | "weekdays" | "week" | "month" | "fields";
const often: Record<Often, string> = { hour: t("Every hour"), day: t("Every day"), weekdays: t("Monday to Friday"), week: t("Every week"), month: t("Every month"), fields: t("Written as a schedule") };
/** Any Sunday, to name the days after it. */
const SUNDAY = Date.UTC(2023, 0, 1);
const dayNames = [1, 2, 3, 4, 5, 6, 0].map((d) => ({ value: String(d), name: time(SUNDAY + d * 86_400_000, { weekday: "long", timeZone: "UTC" }) }));

/** A schedule by the day and the hour. One that cannot be said so is written as its five fields. */
function Times(p: { x: WorkflowTrigger; onChange: (more: Partial<WorkflowTrigger>) => void; problem: (field: string) => string | undefined }) {
  const { x, problem } = p;
  const fields = x.schedule ?? "";
  const s = readSchedule(fields);
  const [written, setWritten] = useState(false);
  let now: Often = "fields";
  if (s && "everyHours" in s && s.everyHours === 1) now = "hour";
  else if (s && "at" in s && s.at.length === 1) now = s.monthDay ? "month" : s.days.length === 7 ? "day" : s.days.length === 1 ? "week" : s.days.join() === "1,2,3,4,5" ? "weekdays" : "fields";
  if (written) now = "fields";
  const [hour, minute] = (s && "at" in s && s.at[0]) || [9, 0];
  const day = s && "at" in s && s.days.length === 1 ? (s.days[0] ?? 1) : 1;
  const monthDay = (s && "at" in s && s.monthDay) || 1;
  const write = (to: Often, h = hour, m = minute, d = day, md = monthDay) => {
    setWritten(to === "fields");
    if (to === "fields") return;
    const last: Record<Exclude<Often, "fields" | "hour">, string> = { day: "* * *", weekdays: "* * 1-5", week: `* * ${d}`, month: `${md} * *` };
    p.onChange({ schedule: to === "hour" ? "0 * * * *" : `${m} ${h} ${last[to]}` });
  };
  const two = (n: number) => String(n).padStart(2, "0");
  return (
    <>
      <Choose label={t("How often")} value={now} options={(Object.keys(often) as Often[]).map((value) => ({ value, name: often[value] }))} onChange={(v) => write(v)} />
      {now === "week" && <Choose label={t("On")} value={String(day)} options={dayNames} onChange={(v) => write("week", hour, minute, Number(v))} />}
      {now === "month" && <Choose label={t("On day")} value={String(monthDay)} options={Array.from({ length: 31 }, (_, i) => ({ value: String(i + 1), name: String(i + 1) }))} onChange={(v) => write("month", hour, minute, day, Number(v))} />}
      {now !== "hour" && now !== "fields" && (
        <Labelled label={t("At")}>
          {(id) => (
            <input
              id={id}
              type="time"
              value={`${two(hour)}:${two(minute)}`}
              onChange={(e) => {
                const [h, m] = e.target.value.split(":").map(Number);
                if (h !== undefined && m !== undefined) write(now, h, m);
              }}
            />
          )}
        </Labelled>
      )}
      {now === "fields" && (
        <>
          <Line label={t("Schedule")} mono hint={t("Minute, hour, day of the month, month, day of the week. 0 9 * * 1-5 is nine o'clock from Monday to Friday.")} value={fields} onChange={(schedule) => p.onChange({ schedule })} problem={problem("schedule")} />
          {fields && !problem("schedule") && <p className="small">{saySchedule(fields, x.zone)}</p>}
        </>
      )}
      <Line label={t("Time zone")} suggest={Intl.supportedValuesOf("timeZone")} value={x.zone ?? ""} placeholder={t("UTC")} onChange={(zone) => p.onChange({ zone: orNone(zone) })} problem={problem("zone")} />
    </>
  );
}

/** A connection, and what has to happen there. Anything else can still be written as a condition. */
function OfService(p: { x: WorkflowTrigger; onChange: (more: Partial<WorkflowTrigger>) => void }) {
  const { x } = p;
  const all = useRead("connections.list", {}).data?.items ?? [];
  const id = x.place?.startsWith("connection:") ? x.place.slice("connection:".length) : "";
  const examples = useRead("connections.services", {}).data?.items.find((s) => s.id === all.find((c) => c.id === id)?.service)?.examples ?? [];
  const kind = /^event\.data\.kind == '([^']*)'$/.exec(x.when ?? "")?.[1];
  if (all.length === 0) return <p className="hint">{t("No service is connected yet. Connect one under Agents, Connections.")}</p>;
  return (
    <>
      <Choose
        label={t("Which service")}
        value={id}
        options={[...(id ? [] : [{ value: "", name: t("Choose one") }]), ...all.map((c) => ({ value: c.id, name: c.name }))]}
        onChange={(v) => p.onChange({ place: `connection:${v}` as Scope })}
      />
      {(kind != null || !x.when) && (
        <Line label={t("What happens there")} mono suggest={examples} hint={examples.length ? t("In the service's own words, such as {examples}. Anything if empty.", { examples: examples.join(", ") }) : undefined} value={kind ?? ""} onChange={(v) => p.onChange({ when: v.trim() ? `event.data.kind == '${v.trim().replaceAll("'", "")}'` : null })} />
      )}
    </>
  );
}
export function EventChoice(p: { value: string; events: Option[]; onChange: (event: string) => void; problem?: string | undefined }) {
  const about = p.events.find((e) => e.value === p.value)?.note;
  return (
    <div className="agents-chosen">
      {p.value && (
        <p>
          <span className="mono">{p.value}</span> {about && <span className="small muted">{about}</span>}
        </p>
      )}
      <Picker label={p.value ? t("Choose another event") : t("Which event")} options={p.events} onPick={p.onChange} />
      {p.value && p.problem && <p className="refusal">{p.problem}</p>}
    </div>
  );
}
