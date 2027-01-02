// What an agent made of what a person had asked for in a ticket (TKT-1, NAV-15). Whoever builds it goes by what it says
// now, so this stands where people decide about the work: on the ticket, and on a pull request that closes it.
import { RotateCcw } from "lucide-react";
import { useState } from "react";
import { useAll, useRead } from "../api/client";
import type { RewordedByAgent, Stretch } from "../api/ops.gen";
import { rich, t } from "../text";
import { Act } from "./act";
import { StatusMark } from "./status";
import { Reference } from "./things";
import { By, Who } from "./who";

type AskedDifference = Pick<RewordedByAgent, "title" | "title_now" | "description" | "criteria">;
/** So much of what stayed the same is shown around each change. */
const AROUND = 90;

const Run = (p: { of: Stretch; text?: string }) => {
  const text = p.text ?? p.of.text;
  return p.of.fate === "added" ? <ins>{text}</ins> : p.of.fate === "removed" ? <del>{text}</del> : <span>{text}</span>;
};
function shortened(text: string, first: boolean, last: boolean): string {
  const all = [...text];
  const before = first ? 0 : AROUND;
  const after = last ? 0 : AROUND;
  return all.length <= before + after + 20 ? text : `${all.slice(0, before).join("")} … ${after ? all.slice(-after).join("") : ""}`;
}

/** What was taken out and written. */
export function AskedChange(p: { of: AskedDifference }) {
  const { title, description: text, criteria } = p.of;
  return (
    <div className="reworded-places">
      {title && (
        <div>
          <p className="muted small">{t("Title")}</p>
          <p dir="auto">
            <del>{title}</del> {p.of.title_now && <ins>{p.of.title_now}</ins>}
          </p>
        </div>
      )}
      {text && (
        <div>
          <p className="muted small">{t("Description")}</p>
          <p className="reworded-text" dir="auto">
            {text.map((s, n) => (
              <Run key={`${n} ${s.fate}`} of={s} {...(s.fate === "same" ? { text: shortened(s.text, n === 0, n === text.length - 1) } : {})} />
            ))}
          </p>
        </div>
      )}
      {criteria && (
        <div>
          <p className="muted small">{t("Acceptance criteria")}</p>
          <ul className="plain" dir="auto">
            {criteria.map((s) => (
              <li key={`${s.fate} ${s.text}`}>
                <Run of={s} />
              </li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
}
const before = (all: Stretch[]) => all.filter((s) => s.fate !== "added").map((s) => s.text);

/** Says who changed whose words, and with one more press what, and what can be done about it. */
export function Reworded(p: { ticket: string; of: RewordedByAgent; canWrite: boolean; /** On another page, which ticket it is. */ named?: boolean }) {
  const [open, setOpen] = useState(false);
  const { by, whose, title, description, criteria } = p.of;
  if (!p.of.less) return null;
  const who = by[0] ? <By key="who" of={by[0]} /> : t("An agent");
  const whom = whose[0];
  const back = { ticket: p.ticket, ...(title ? { title } : {}), ...(description ? { description: before(description).join("") } : {}), ...(criteria ? { criteria: before(criteria) } : {}) };
  return (
    <section className="reworded" aria-label={t("What an agent changed")}>
      <StatusMark mark="warn" tone="wait">
        {whom && whose.length === 1 ? rich("{who} changed what {whom} asked for", { who, whom: <Who key="whom" id={whom} /> }) : rich("{who} changed what people asked for", { who })}
      </StatusMark>
      {p.named && <Reference subject={`ticket:${p.ticket}`} plain />}
      {open ? (
        <>
          <AskedChange of={p.of} />
          {p.canWrite && (
            <div className="actions">
              <Act op="tickets.agree" input={{ ticket: p.ticket, version: p.of.version }} label={t("Keep the change")} />
              <Act op="tickets.update" input={back} label={t("Put it back")} icon={RotateCcw} />
            </div>
          )}
        </>
      ) : (
        <button type="button" className="button" aria-expanded={false} onClick={() => setOpen(true)}>
          {t("See what changed")}
        </button>
      )}
    </section>
  );
}
/** The same for a ticket that is only known by its identifier. */
export function RewordedTicket(p: { ticket: string }) {
  const { data: d } = useRead("tickets.get", { ticket: p.ticket });
  const writes = useAll("access.teams", {}).data?.items.some((x) => x.scope === `team:${d?.ticket.team}` && x.access !== "read");
  return d?.reworded ? <Reworded ticket={p.ticket} of={d.reworded} canWrite={writes === true} named /> : null;
}
