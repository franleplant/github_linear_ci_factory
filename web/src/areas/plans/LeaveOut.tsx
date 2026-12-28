// Choosing what a project does without, while seeing when it would then be done (PLAN-9, PLAN-16).
// Nothing changes until the button is pressed, and then it can be taken back.
import { useState } from "react";
import { useNavigate, useParams } from "react-router";
import { useRead } from "../../api/client";
import type { Brief, Ops } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Act, FormButton, Loaded, Notice, Page, Reference, Section, Tag, TextField } from "../../ui";
import { State, dayName, isClosed } from "../tickets/state";
import { howLate, likely } from "./state";

type Detail = Ops["projects.get"]["output"];

/** Nobody works on it, so leaving it out takes nothing from anyone's hands. */
const isFree = (x: Brief): boolean => !x.holder && (x.category === "not_started" || x.category === "backlog");

function Some(p: { title: string; tickets: Brief[]; chosen: Set<string>; onChoose: (id: string, on: boolean) => void }) {
  if (p.tickets.length === 0) return null;
  return (
    <Section title={p.title}>
      <ul className="to-leave">
        {p.tickets.map((x) => (
          <li key={x.id}>
            <label>
              <input type="checkbox" checked={p.chosen.has(x.id)} disabled={!isFree(x)} onChange={(e) => p.onChoose(x.id, e.target.checked)} />
              <bdi>{x.title}</bdi>
            </label>
            {x.wanted ? <Tag>{plural(x.wanted, { one: "1 customer wants it", other: "{n} customers want it" })}</Tag> : null}
            {isFree(x) ? null : <State ticket={x} />}
          </li>
        ))}
      </ul>
    </Section>
  );
}

function Choosing(p: { id: string; detail: Detail; tickets: Brief[] }) {
  const { project, slip } = p.detail;
  const go = useNavigate();
  const open = p.tickets.filter((x) => !isClosed(x.category));
  const later = new Set(slip?.grown?.tickets ?? []);
  const [picked, setPicked] = useState(() => new Set(open.filter((x) => later.has(x.id) && isFree(x)).map((x) => x.id)));
  // What someone took meanwhile stays.
  const chosen = new Set(open.filter((x) => picked.has(x.id) && isFree(x)).map((x) => x.id));
  const tickets = [...chosen];
  const read = useRead("projects.without", { project: p.id, tickets });
  // While the next answer is on its way the last one stays, so that nothing jumps.
  const [last, setLast] = useState(read.data);
  if (read.data && read.data !== last) setLast(read.data);
  const then = read.data ?? last;
  const needed = read.data?.needed ?? [];
  const choose = (id: string, on: boolean) =>
    setPicked((now) => {
      const next = new Set(now);
      if (on) next.add(id);
      else next.delete(id);
      return next;
    });
  if (open.length === 0)
    return (
      <Notice title={t("Nothing is left to do")}>
        <p>{t("Every ticket of this project is closed.")}</p>
      </Notice>
    );
  return (
    <>
      <p className="muted">{t("What you leave out goes to the backlog, where nobody begins it. The project keeps a list of it, and it can come back.")}</p>
      <Some title={t("Added after it began")} tickets={open.filter((x) => later.has(x.id))} chosen={chosen} onChoose={choose} />
      <Some title={later.size > 0 ? t("There from the start") : t("Open tickets")} tickets={open.filter((x) => !later.has(x.id))} chosen={chosen} onChoose={choose} />
      {needed.length > 0 && (
        <div className="notice" role="status">
          <strong>{t("Others wait on these")}</strong>
          <ul>
            {needed.map((n) => (
              <li key={`${n.ticket} ${n.waits}`}>
                <Reference subject={`ticket:${n.waits}`} plain /> <span className="muted">{t("stays, and waits on")}</span> <Reference subject={`ticket:${n.ticket}`} plain />
              </li>
            ))}
          </ul>
          <button type="button" className="button" onClick={() => setPicked((now) => new Set([...now].filter((id) => !needed.some((n) => n.ticket === id))))}>
            {t("Keep these too")}
          </button>
        </div>
      )}
      <div className="bulk leave-bar" role="region" aria-label={t("What it means")} aria-busy={read.isFetching}>
        <span className="stacked" role="status">
          <strong>{then?.forecast ? likely(then.forecast) : t("Too little is known to say when")}</strong>
          <span className="muted small">
            {then && project.target && `${then.late ? howLate(then.late) : t("In time")}. ${t("The target is {day}.", { day: dayName(project.target) })}`}
          </span>
        </span>
        {chosen.size > 0 && needed.length === 0 && (
          <Act
            op="projects.leave_out"
            primary
            label={plural(chosen.size, { one: "Leave out 1 ticket", other: "Leave out {n} tickets" })}
            input={{ project: p.id, tickets }}
            done={t("Left out")}
            undo={() => ({ op: "projects.take_back", input: { project: p.id, tickets } })}
            onDone={() => void go(`/plans/p/${p.id}`)}
          />
        )}
        <FormButton
          op="projects.edit"
          label={t("Move the target")}
          editing={`project:${p.id}`}
          submit={t("Move the target")}
          input={(form) => ({ project: p.id, target: String(form.get("target")) })}
          onDone={() => void go(`/plans/p/${p.id}`)}
        >
          <TextField name="target" label={t("Target date")} type="date" required defaultValue={then?.forecast?.late ?? project.target ?? ""} hint={t("The project keeps what it was before.")} />
        </FormButton>
      </div>
    </>
  );
}

export function LeaveOut() {
  const { id = "" } = useParams();
  const read = useRead("projects.get", { project: id });
  const tickets = useRead("projects.tickets", { project: id });
  return (
    <Page title={t("Choose what to leave out")} crumbs={[{ name: t("Plans"), to: "/plans" }, { name: read.data?.project.name ?? "", to: `/plans/p/${id}` }]}>
      <Loaded read={read}>{(detail) => <Loaded read={tickets}>{(all) => <Choosing id={id} detail={detail} tickets={all} />}</Loaded>}</Loaded>
    </Page>
  );
}
