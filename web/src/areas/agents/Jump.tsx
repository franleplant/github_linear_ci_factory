// An agent or a workflow that suddenly costs far more than it usually does: how much, and what whoever
// answers for it can do. In the inbox, on its page, and above the sums of what was spent.
import type { ReactNode } from "react";
import { useRead } from "../../api/client";
import type { Jumped } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Act, FormButton, Notice, Row, Rows, Tag, TextField } from "../../ui";
import { PauseAgent } from "./Pause";
import { dollars } from "./parts";

export const useJump = (of: string): Jumped | undefined => useRead("usage.jumps", { of }).data?.items[0];

const DAY = 86_400_000;
const period = (ms: number) => plural(Math.round(ms / DAY), { one: "each day", other: "each {n} days" });

/** What it may spend, whoever set it. */
export function MayCost(p: { agent: string }) {
  const read = useRead("budgets.get", { budget: `agent:${p.agent}` });
  if (!read.data) return null;
  const b = read.data.budget;
  if (!b) return <>{t("no limit of its own")}</>;
  const most = dollars(b.limit);
  return <>{b.period == null ? t("at most {amount}", { amount: most }) : t("at most {amount} {period}", { amount: most, period: period(b.period) })}</>;
}

/** Twice what is usual leaves room for a busy day, and ends what goes wrong within hours. */
function Limit(p: { jump: Jumped }) {
  const { of, usual } = p.jump;
  const now = useRead("budgets.get", { budget: of }).data?.budget;
  const twice = Math.max(1, Math.ceil((2 * usual) / 1e6));
  return (
    <FormButton op="budgets.set" editing={`budget:${of}`} label={t("Limit it")} submit={t("Limit it")} input={(form) => ({ budget: of, dollars: Number(form.get("dollars")), days: 1 })}>
      <TextField name="dollars" type="number" label={t("The most it may cost in a day, in dollars")} required autoFocus defaultValue={String(twice)} hint={t("Twice what is usual, and a dollar at least. A day begins when you set this.")} />
      <p>{t("Work that does not fit waits until the next day.")}</p>
      {now?.period != null && <p>{t("This takes the place of {amount} {period}.", { amount: dollars(now.limit), period: period(now.period) })}</p>}
    </FormButton>
  );
}

/** Cents say enough about a day. */
const cents = (n: number) => dollars(Math.round(n / 1e4) * 1e4);
const howMuch = (j: Jumped) => t("{most} in one day. Before, a day cost about {usual}.", { most: cents(j.most), usual: cents(j.usual) });

/** Stop it, limit it, or let it be. Its own page has a way to stop it already. */
function Steps(p: { jump: Jumped; stops?: boolean }) {
  const { of } = p.jump;
  const [kind, id = ""] = of.split(":");
  return (
    <>
      {!p.stops ? null : kind === "agent" ? <PauseAgent agent={id} because={t("It suddenly cost far more than usual.")} /> : <Act op="workflows.pause" input={{ workflow: id }} />}
      <Limit jump={p.jump} />
      <Act op="usage.expected" input={{ of }} done={t("You hear of it again if a day costs twice as much.")} />
    </>
  );
}

/** On its own page. */
export function CostsMore(p: { jump: Jumped }) {
  return (
    <Notice title={t("It costs far more than usual")}>
      <p>{howMuch(p.jump)}</p>
      <div className="actions">
        <Steps jump={p.jump} />
      </div>
    </Notice>
  );
}

export function WorkflowCostsMore(p: { of: string }) {
  const jump = useJump(p.of);
  return jump ? <CostsMore jump={jump} /> : null;
}

/** In the inbox of whoever answers for it. */
export function JumpNeed(p: { of: string; children: ReactNode }) {
  const jump = useJump(p.of);
  return jump ? (
    <div className="actions">
      <Steps jump={jump} stops />
      {p.children}
    </div>
  ) : null;
}

/** Above the sums, for those who can do something about it. */
export function AllThatCostMore() {
  const all = useRead("usage.jumps", {}).data?.items ?? [];
  if (all.length === 0) return null;
  return (
    <Rows label={t("Costs far more than usual")}>
      {all.map((j) => (
        <Row
          key={j.of}
          to={j.of.startsWith("agent:") ? `/agents/a/${j.of.slice(6)}` : `/workflows/w/${j.of.slice(9)}`}
          title={j.name}
          meta={howMuch(j)}
          status={<Tag tone="wait">{t("Far more than usual")}</Tag>}
        />
      ))}
    </Rows>
  );
}
