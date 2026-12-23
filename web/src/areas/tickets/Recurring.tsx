// Tickets that a team creates on a schedule (PLAN-13).
import { CalendarClock } from "lucide-react";
import { useId, useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { useRead } from "../../api/client";
import type { Ops, Recurring as Schedule, Rhythm } from "../../api/ops.gen";
import { list, plural, rich, t } from "../../text";
import { Act, CheckField, Day, FormButton, Loaded, Notice, ObjectPage, Reference, Section, Tag, TextField, Who } from "../../ui";
import { TicketFields, fieldsOf } from "./fields";
import { useFlow } from "./state";
import type { Ticket } from "./types";

const weekdays = [t("Monday"), t("Tuesday"), t("Wednesday"), t("Thursday"), t("Friday"), t("Saturday"), t("Sunday")];

function inWords(r: Rhythm): string {
  if ("days" in r) return plural(r.days, { one: "Every day", other: "Every {n} days" });
  if ("weeks" in r) {
    const days = list(r.weeks.on.toSorted().map((d) => weekdays[d] ?? ""));
    return plural(r.weeks.every, { one: "Every week on {days}", other: "Every {n} weeks on {days}" }, { days });
  }
  return plural(r.months.every, { one: "Every month on day {day}", other: "Every {n} months on day {day}" }, { day: r.months.day });
}

function RhythmFields(p: { rhythm: Rhythm | undefined }) {
  const r = p.rhythm ?? { weeks: { every: 1, on: [0] } };
  const [unit, setUnit] = useState("days" in r ? "days" : "weeks" in r ? "weeks" : "months");
  const id = useId();
  const every = "days" in r ? r.days : "weeks" in r ? r.weeks.every : r.months.every;
  return (
    <fieldset className="rhythm">
      <legend>{t("How often")}</legend>
      <div className="side-by-side">
        <TextField name="every" label={t("Every")} type="number" required defaultValue={String(every)} />
        <div className="field">
          <label htmlFor={id}>{t("Unit")}</label>
          <select id={id} name="unit" value={unit} onChange={(e) => setUnit(e.target.value)}>
            <option value="days">{t("Days")}</option>
            <option value="weeks">{t("Weeks")}</option>
            <option value="months">{t("Months")}</option>
          </select>
        </div>
        {unit === "months" && <TextField name="day" label={t("On day")} hint={t("1 to 31. A shorter month uses its last day.")} type="number" required defaultValue={String("months" in r ? r.months.day : 1)} />}
      </div>
      {unit === "weeks" && (
        <div className="weekdays">
          {weekdays.map((name, d) => (
            <CheckField key={name} name={`on-${d}`} label={name} defaultChecked={"weeks" in r && r.weeks.on.includes(d)} />
          ))}
        </div>
      )}
    </fieldset>
  );
}
function rhythmOf(form: FormData): Rhythm {
  const every = Number(form.get("every"));
  switch (form.get("unit")) {
    case "days":
      return { days: every };
    case "months":
      return { months: { every, day: Number(form.get("day")) } };
    default:
      return { weeks: { every, on: weekdays.flatMap((_, d) => (form.get(`on-${d}`) ? [d] : [])) } };
  }
}

export function Repeat(p: { team: string; now?: Schedule; primary?: boolean }) {
  const flow = useFlow(p.team);
  const { now } = p;
  // The fields of a ticket that is not there yet, which has only what was said about it.
  const set = (now?.set ?? {}) as Partial<Omit<Ticket, "criteria">> & { criteria?: string[] };
  const like = now ? ({ priority: 2, type: "task", labels: [], description: "", ...set, title: now.title, criteria: (set.criteria ?? []).map((text) => ({ text })) } as unknown as Ticket) : undefined;
  return (
    <FormButton
      op="recurring.save"
      label={now ? t("Change") : t("Repeat a ticket")}
      primary={p.primary ?? false}
      icon={now ? undefined : <CalendarClock aria-hidden="true" />}
      submit={t("Save")}
      input={(form): Ops["recurring.save"]["input"] => {
        const { title, ...fields } = fieldsOf(form, flow);
        return { ...(now ? { schedule: now.id, paused: now.paused } : {}), team: p.team, title, set: fields, rhythm: rhythmOf(form), from: String(form.get("from")) || null, wait: Boolean(form.get("wait")) };
      }}
    >
      <TicketFields flow={flow} {...(like ? { ticket: like } : {})} />
      <RhythmFields rhythm={now?.rhythm} />
      <TextField name="from" label={t("First day")} hint={t("Today, if left empty. Days begin at midnight UTC.")} type="date" defaultValue={now?.from ?? ""} />
      <CheckField name="wait" label={t("Skip a time while the last one is open")} defaultChecked={now?.wait ?? true} />
    </FormButton>
  );
}

/** What is said about a schedule under its title, in a list and on its own page. */
function About(p: { schedule: Schedule }) {
  const s = p.schedule;
  const last = s.made[0];
  return (
    <>
      <p className="ticket-meta muted small">
        <span>{inWords(s.rhythm)}</span>
        {s.paused ? <Tag tone="wait">{t("Paused")}</Tag> : <span>{rich("next on {day}", { day: <Day key="day" day={s.next} /> })}</span>}
        <span>{rich("set up by {who}", { who: <Who key="who" id={s.owner} /> })}</span>
        {last && <span>{rich("last one: {ticket}", { ticket: <Reference key="last" subject={`ticket:${last}`} /> })}</span>}
      </p>
      {s.problem && (
        <Notice title={t("No ticket came the last time")}>
          <p dir="auto">{s.problem}</p>
        </Notice>
      )}
    </>
  );
}
function Actions(p: { schedule: Schedule; onRemoved?: () => void }) {
  const { id: schedule, team, title, set, rhythm, from, wait, paused } = p.schedule;
  return (
    <>
      <Repeat team={team} now={p.schedule} />
      <Act op="recurring.save" input={{ schedule, team, title, set: set as object, rhythm, from, wait, paused: !paused }} label={paused ? t("Continue") : t("Pause")} />
      <Act op="recurring.remove" input={{ schedule }} {...(p.onRemoved ? { onDone: p.onRemoved } : {})} />
    </>
  );
}

function One(p: { schedule: Schedule }) {
  const s = p.schedule;
  return (
    <li>
      <h2 dir="auto">
        <Link to={`/tickets/repeating/${s.id}`}>{s.title}</Link>
      </h2>
      <About schedule={s} />
      <div className="fact-actions">
        <Actions schedule={s} />
      </div>
    </li>
  );
}

/** One of them, with every ticket it made lately. */
export function OneRepeating() {
  const { id = "" } = useParams();
  const go = useNavigate();
  return (
    <Loaded read={useRead("recurring.get", { schedule: id })}>
      {(s) => {
        const back = `/tickets/${s.team}/repeating`;
        return (
          <ObjectPage
            subject={`schedule:${s.id}`}
            title={s.title}
            crumbs={[
              { name: t("Tickets"), to: "/tickets" },
              { name: t("Repeating"), to: back },
            ]}
            actions={<Actions schedule={s} onRemoved={() => void go(back)} />}
          >
            <About schedule={s} />
            <Section title={t("Tickets it created")}>
              {s.made.length === 0 && <p className="muted">{t("None yet.")}</p>}
              <ul className="plain">
                {s.made.map((x) => (
                  <li key={x}>
                    <Reference subject={`ticket:${x}`} />
                  </li>
                ))}
              </ul>
            </Section>
          </ObjectPage>
        );
      }}
    </Loaded>
  );
}

export function Repeating(p: { team: string }) {
  const read = useRead("recurring.list", { team: p.team });
  return (
    <Loaded read={read}>
      {(all) =>
        all.length ? (
          <ul className="memory" aria-label={t("Repeating tickets")}>
            {all.map((s) => (
              <One key={s.id} schedule={s} />
            ))}
          </ul>
        ) : (
          <Notice title={t("Nothing repeats yet")}>
            <p>{t("Work that comes back, such as checking the backups each Monday, can create its own ticket on its day.")}</p>
          </Notice>
        )
      }
    </Loaded>
  );
}
