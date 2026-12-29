// Putting one goal before the others (FAC-34): what agents take next because of it, and what waits longer.
import { ChevronsUp } from "lucide-react";
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { Ops, Project, PutFirst as First } from "../../api/ops.gen";
import { list, plural, rich, t } from "../../text";
import { Act, By, FormButton, Loaded, Reference, SelectField, TextField, Time, toast } from "../../ui";
import { dayName } from "../tickets/state";

type What = Ops["projects.first"]["output"];
const DAY = 86_400_000;
const lengths = [
  { value: "", name: t("Until it is done") },
  { value: "1", name: t("For a day") },
  { value: "7", name: t("For a week") },
  { value: "14", name: t("For two weeks") },
];

/** What putting it first would do now. */
function Means(p: { of: What }) {
  const { ready, free, working, needs, needs_unseen, later, beside, not, soonest, forecast } = p.of;
  const along = needs.filter((n) => n.counts);
  const apart = needs.filter((n) => !n.counts);
  return (
    <div className="goes-first">
      <p>
        {ready.length === 0 ? t("None of its tickets can be taken now.") : plural(ready.length, { one: "Agents take its {n} open ticket next.", other: "Agents take its {n} open tickets next." })}{" "}
        <span className="muted">{free.length === 0 && working === 0 ? t("No agent works in its teams yet.") : free.length === 0 ? t("Every agent of its teams holds a ticket, and comes to these when that is done.") : plural(free.length, { one: "{n} agent holds no ticket now.", other: "{n} agents hold no ticket now." })}</span>
      </p>
      {soonest && forecast && soonest < forecast.early && (
        <p>
          <strong>{t("Done around {day} at the earliest", { day: dayName(soonest) })}</strong>{" "}
          <span className="muted">{t("if its teams do nothing else, and around {day} if it goes on as now.", { day: dayName(forecast.early) })}</span>
        </p>
      )}
      {along.length > 0 && (
        <section aria-label={t("Goes first too")}>
          <h3>{t("Goes first too")}</h3>
          <p className="small muted">{t("Its tickets wait on these.")}</p>
          <ul>
            {along.map((n) => (
              <li key={n.ticket.id}>
                <Reference subject={`ticket:${n.ticket.id}`} />
              </li>
            ))}
          </ul>
        </section>
      )}
      {(apart.length > 0 || needs_unseen > 0) && (
        <section aria-label={t("Holds it up all the same")}>
          <h3>{t("Holds it up all the same")}</h3>
          <p className="small muted">
            {t("Its tickets wait on these, and they are in teams where this changes nothing.")}{" "}
            {needs_unseen > 0 && plural(needs_unseen, { one: "{n} is somewhere you cannot see.", other: "{n} are somewhere you cannot see." })}
          </p>
          <ul>
            {apart.map((n) => (
              <li key={n.ticket.id}>
                <Reference subject={`ticket:${n.ticket.id}`} />
              </li>
            ))}
          </ul>
        </section>
      )}
      {later.length > 0 && (
        <section aria-label={t("Waits longer")}>
          <h3>{t("Waits longer")}</h3>
          <ul>
            {later.map((x) => (
              <li key={x.project}>
                <Link to={`/plans/p/${x.project}`}>
                  <bdi>{x.name}</bdi>
                </Link>
                <span className="small muted">
                  {plural(x.ready, { one: "{n} open ticket", other: "{n} open tickets" })}
                  {x.target && <> · {t("Target {day}", { day: dayName(x.target) })}</>}
                </span>
              </li>
            ))}
          </ul>
        </section>
      )}
      {beside.length > 0 && (
        <p>
          {t("Already first, and shares the place:")}{" "}
          {beside.map((s) => (
            <Reference key={s} subject={s} plain />
          ))}
        </p>
      )}
      <p className="muted">{t("Nobody drops what they hold, and urgent tickets still go ahead.")}</p>
      {not.length > 0 && <p>{t("Nothing changes in {teams}, because you cannot change tickets there.", { teams: list(not) })}</p>}
    </div>
  );
}

export function PutFirst(p: { project: Project }) {
  const project = p.project.id;
  return (
    <FormButton
      op="projects.put_first"
      icon={<ChevronsUp aria-hidden="true" />}
      onDone={() => toast({ text: t("Agents take its tickets next") })}
      input={(form) => {
        const days = Number(form.get("days"));
        return { project, why: String(form.get("why")), ...(days > 0 ? { until: Date.now() + days * DAY } : {}) };
      }}
    >
      <WhatItMeans project={project} />
      <SelectField name="days" label={t("For how long")} options={lengths} />
      <TextField name="why" label={t("Why")} tell={t("Agents read it with each ticket, and it stands on this page.")} maxLength={500} required />
    </FormButton>
  );
}
function WhatItMeans(p: { project: string }) {
  const read = useRead("projects.first", { project: p.project });
  return <Loaded read={read}>{(x) => <Means of={x} />}</Loaded>;
}

/** On the page of a goal: that it goes first, who said so and why, or which other goes before it. */
export function GoesFirstNow(p: { first?: First | null | undefined; after?: string[] | undefined }) {
  const { first, after = [] } = p;
  if (first)
    return (
      <div className="is-first">
        <p className="ticket-meta">
          <strong>{t("Goes first")}</strong> <q dir="auto">{first.why}</q>
          <By of={first.by} /> <Time at={first.at} />
          {first.until != null && <span className="muted">{rich("ends {when}", { when: <Time at={first.until} /> })}</span>}
        </p>
        <Act op="projects.not_first" input={{ project: first.project }} done={t("Agents go by priority again")} />
      </div>
    );
  if (after.length === 0) return null;
  return (
    <p className="ticket-meta">
      <span>{t("Its tickets wait longer, because another goal goes first:")}</span>
      {after.map((s) => (
        <Reference key={s} subject={s} plain />
      ))}
    </p>
  );
}
