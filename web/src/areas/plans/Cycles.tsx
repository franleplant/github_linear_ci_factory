// The cycles of a team: what fits, what is in them, and what went on to the next (PLAN-5).
import { CalendarSync } from "lucide-react";
import { useParams } from "react-router";
import { useRead } from "../../api/client";
import type { Ops } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { CheckField, Facts, FormButton, Loaded, Notice, ObjectPage, Row, Rows, Share, Side, Tag, TextField } from "../../ui";
import { TicketRows, cycleName, dayName, isClosed, useFlow } from "../tickets/state";

type Cycle = Ops["cycles.get"]["output"];
const days = (c: Cycle): string => t("{first} to {last}", { first: dayName(c.start), last: dayName(c.end) });

function Load(p: { cycle: Cycle }) {
  const c = p.cycle;
  const over = c.capacity != null && c.planned > c.capacity;
  return (
    <>
      <Share percent={c.planned ? (100 * c.finished_work) / c.planned : 0} label={t("{done} of {n} finished", { done: c.finished_work, n: c.planned })} />
      {over && !c.ended && <Tag tone="wait">{t("{n} more than fits", { n: c.planned - (c.capacity ?? 0) })}</Tag>}
    </>
  );
}

/** Turns cycles on, or changes how they repeat. */
export function SetUpCycles(p: { team: string; primary?: boolean }) {
  const flow = useFlow(p.team);
  if (!flow) return null;
  const now = flow.cycles;
  return (
    <FormButton
      op="teams.set_workflow"
      label={now ? t("Change cycles") : t("Set up cycles")}
      primary={p.primary ?? false}
      icon={<CalendarSync aria-hidden="true" />}
      submit={t("Save")}
      editing={{ subject: `team:${p.team}`, version: flow.version }}
      input={(form) => ({
        ...flow,
        cycles: form.get("stop") ? null : { first_day: String(form.get("first")), weeks: Number(form.get("weeks")), capacity: form.get("capacity") ? Number(form.get("capacity")) : null },
      })}
    >
      <TextField name="first" label={t("First day")} hint={t("Cycles follow each other without a gap from here on.")} type="date" required defaultValue={now?.first_day ?? new Date().toISOString().slice(0, 10)} />
      <TextField name="weeks" label={t("Weeks in each")} hint={t("1 to 8.")} type="number" required defaultValue={String(now?.weeks ?? 2)} />
      <TextField name="capacity" label={t("How much fits")} hint={t("In estimates. A ticket without one counts as 1.")} type="number" defaultValue={now?.capacity?.toString() ?? ""} />
      {now && <CheckField name="stop" label={t("Stop working in cycles")} hint={t("The current one goes on to its end.")} />}
    </FormButton>
  );
}

export function Cycles(p: { team: string }) {
  const read = useRead("cycles.list", { team: p.team });
  return (
    <Loaded read={read}>
      {(all) =>
        all.length ? (
          <Rows label={t("Cycles")}>
            {all.map((c) => (
              <Row
                key={c.id}
                to={`/plans/c/${c.id}`}
                lead={<span className="cycle-when tabular">{c.is_current ? <Tag tone="active">{t("Now")}</Tag> : c.ended ? <span className="muted">{t("Over")}</span> : <span className="muted">{t("To come")}</span>}</span>}
                title={cycleName(c.id)}
                meta={days(c)}
                status={<Load cycle={c} />}
              />
            ))}
          </Rows>
        ) : (
          <Notice title={t("This team does not work in cycles")}>
            <p>{t("A cycle is a stretch of one to eight weeks that repeats. Work is planned into it, and what is not finished goes on to the next by itself.")}</p>
            <SetUpCycles team={p.team} primary />
          </Notice>
        )
      }
    </Loaded>
  );
}

export function OneCycle() {
  const { id = "" } = useParams();
  const read = useRead("cycles.get", { cycle: id });
  const team = read.data?.team ?? "";
  const tickets = useRead("views.show", { look: { teams: [team], filter: { cycle: id }, closed_days: 3650 }, limit: 500 }, team !== "");
  return (
    <Loaded read={read}>
      {(c) => {
        const all = tickets.data?.groups.flatMap((g) => g.tickets) ?? [];
        const open = all.filter((x) => !isClosed(x.category));
        const closed = all.filter((x) => isClosed(x.category));
        return (
          <ObjectPage
            subject={`cycle:${id}`}
            title={cycleName(id)}
            crumbs={[
              { name: t("Plans"), to: "/plans" },
              { name: t("Cycles"), to: `/plans/cycles/${c.team}` },
            ]}
            status={c.is_current ? <Tag tone="active">{t("Now")}</Tag> : <Tag>{c.ended ? t("Over") : t("To come")}</Tag>}
            facts={<span>{days(c)}</span>}
            actions={c.ended ? undefined : <SetUpCycles team={c.team} />}
            side={
              <Side title={t("Details")}>
                <Facts
                  facts={[
                    [t("Team"), <bdi key="team">{c.team}</bdi>],
                    [t("Tickets"), String(c.tickets)],
                    [t("How much fits"), c.capacity != null ? String(c.capacity) : t("Not set")],
                    [t("Planned"), String(c.planned)],
                    ...(c.ended ? [[t("Went on to the next"), String(c.ended.rolled_over)] as [string, string]] : []),
                  ]}
                />
              </Side>
            }
          >
            <p>
              <Load cycle={c} />
            </p>
            {c.ended && <p className="muted">{plural(c.ended.finished, { one: "1 ticket was finished in it.", other: "{n} tickets were finished in it." })}</p>}
            {all.length === 0 && (
              <Notice title={t("Nothing is planned for it")}>
                <p>{t("Choose this cycle on a ticket's page, or drag tickets into it on a board grouped by cycle.")}</p>
              </Notice>
            )}
            {open.length > 0 && <TicketRows label={t("Open tickets")} tickets={open} />}
            {closed.length > 0 && (
              <section className="grouped">
                <header>
                  <h2>{t("Finished")}</h2>
                </header>
                <TicketRows label={t("Finished")} tickets={closed} />
              </section>
            )}
          </ObjectPage>
        );
      }}
    </Loaded>
  );
}
