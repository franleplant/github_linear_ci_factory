// A person changes their mind about a ticket that an agent works on. Before they do, they read whom that reaches (FAC-7, TKT-12).
import { Repeat2 } from "lucide-react";
import type { Ops } from "../../api/ops.gen";
import { type Refused, useAll, useRead, useStart } from "../../api/client";
import { list, plural, t } from "../../text";
import { FormButton, SelectField, TextField, toast, useMembers } from "../../ui";
import { useAble } from "./Give";
import type { Detail } from "./types";

/** The agent that works on it now, which hears of a change at once. */
function useAtWork(d: Detail): string | undefined {
  const members = useMembers();
  const held = d.ticket.category === "in_progress" ? d.ticket.hold?.holder : undefined;
  const m = held ? members.get(held) : undefined;
  return m?.kind === "agent" ? m.name : undefined;
}

/** Above the fields of a ticket. */
export function HearsOfIt(p: { detail: Detail }) {
  const name = useAtWork(p.detail);
  return name ? <p className="muted">{t("{name} works on this, and is told at once if its text changes.", { name })}</p> : null;
}

/** What is known of a ticket says what cancelling it does, each in a short sentence. */
export function CancelTicket(p: { detail: Detail; epoch: number | null }) {
  const { ticket: x, blocks, pulls } = p.detail;
  const name = useAtWork(p.detail);
  const start = useStart();
  const open = pulls.filter((u) => u.state === "open" || u.state === "draft" || u.state === "queued").length;
  const waits = blocks.filter((b) => b.category !== "done" && b.category !== "cancelled").map((b) => b.title);
  const shown = waits.length > 3 ? [...waits.slice(0, 2), plural(waits.length - 2, { one: "1 more", other: "{n} more" })] : waits;
  const does = [
    ...(name ? [t("{name} stops working on it. Its notes and what it pushed stay.", { name })] : []),
    ...(waits.length > 0 ? [plural(waits.length, { one: "This no longer waits for it: {titles}.", other: "These no longer wait for it: {titles}." }, { titles: list(shown) })] : []),
    ...(open > 0 ? [plural(open, { one: "1 pull request stays open.", other: "{n} pull requests stay open." })] : []),
  ];
  return (
    <FormButton
      op="tickets.cancel"
      label={t("Cancel ticket")}
      input={(form) => ({ ticket: x.id, epoch: p.epoch, reason: String(form.get("reason")) })}
      onDone={() =>
        toast({
          text: t("Ticket cancelled"),
          // Whoever had it goes on where it was.
          undo: () => void start("tickets.reopen", { ticket: x.id, same_agent: true }).catch((e: Refused) => toast({ text: e.refusal.message, problem: true })),
        })
      }
    >
      {does.length > 0 && (
        <ul className="plain">
          {does.map((line) => (
            <li key={line}>{line}</li>
          ))}
        </ul>
      )}
      <TextField name="reason" label={t("Why it is not needed")} required autoFocus rows={2} />
    </FormButton>
  );
}

/** Another agent does it instead of the one that works on it, in one step. */
export function GiveInstead(p: { detail: Detail }) {
  const { ticket: x } = p.detail;
  const name = useAtWork(p.detail);
  const places = useAll("access.teams", {});
  const me = useRead("access.me", {}).data?.id;
  // Whoever gave it out can move it, and so can everyone who manages the team.
  const gave = p.detail.given?.by.member === me && p.detail.given?.agent === x.hold?.holder;
  const manages = gave || places.data?.items.some((i) => i.scope === `team:${x.team}` && i.access === "manage");
  const { agents } = useAble("tickets.claim", x.team);
  const others = agents.filter((a) => a.id !== x.hold?.holder);
  if (!name || !manages || others.length === 0) return null;
  return (
    <FormButton op="tickets.give" label={t("Give to another agent")} submit={t("Give")} icon={<Repeat2 aria-hidden="true" />} input={(form): Ops["tickets.give"]["input"] => ({ ticket: x.id, agent: String(form.get("agent")), why: String(form.get("why")) })}>
      <SelectField name="agent" label={t("Who does it instead")} tell={t("{name} stops working on it. Its notes and what it pushed stay.", { name })} options={others.map((a) => ({ value: a.id, name: a.name }))} />
      <TextField name="why" label={t("Why")} hint={t("Whoever goes on with it reads this first.")} maxLength={2000} required rows={2} />
    </FormButton>
  );
}
