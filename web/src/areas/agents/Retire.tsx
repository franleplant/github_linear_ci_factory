// Ends an agent for good (LIFE-8), after showing what it has open and what becomes of that.
import { useRead } from "../../api/client";
import type { LeftHow, Member } from "../../api/ops.gen";
import { inOrder, plural, rich, t } from "../../text";
import { By, FormButton, Notice, Reference, SelectField, TextField, Time, useMembers } from "../../ui";

const becomes: Record<LeftHow, string> = {
  passed_on: t("Goes to whoever takes over"),
  stays_open: t("Stays open, for whoever takes over to look at"),
  stopped: t("Stops, and cleans up"),
  withdrawn: t("Taken back"),
  paused: t("Pauses until someone takes it over"),
};

export function Retire(p: { agent: Member }) {
  const open = useRead("fleet.open_work", { agent: p.agent.id }).data;
  const members = [...useMembers().values()].filter((m) => m.active && m.id !== p.agent.id).sort((a, b) => inOrder(a.name, b.name));
  if (!open?.may_retire) return null;
  const options = [{ value: "", name: t("Nobody yet") }, ...members.map((m) => ({ value: m.id, name: m.kind === "agent" ? t("{name}, an agent", { name: m.name }) : m.name }))];
  return (
    <FormButton
      op="fleet.retire"
      lasting={t("It can do nothing more from now on, and cannot be brought back. What it did stays under its name.")}
      input={(form) => ({ agent: p.agent.id, why: String(form.get("why")), ...(form.get("to") ? { to: String(form.get("to")) } : {}) })}
    >
      {open.work.length === 0 ? (
        <p>{t("It has nothing open.")}</p>
      ) : (
        <ul className="left-work" aria-label={t("What it has open")}>
          {open.work.map((w) => (
            <li key={w.about}>
              {w.about.startsWith("run:") || w.about.startsWith("workflow:") ? <bdi>{w.title}</bdi> : <Reference subject={w.about} plain />}
              <span className="muted small">{becomes[w.how]}</span>
            </li>
          ))}
        </ul>
      )}
      {!!open.unseen && <p className="muted">{plural(open.unseen, { one: "{n} more is in a place that you cannot see.", other: "{n} more are in places that you cannot see." })}</p>}
      <SelectField name="to" label={t("Who takes over")} options={options} />
      <TextField name="why" label={t("Why")} maxLength={500} required />
    </FormButton>
  );
}

/** On the page of a retired agent: who ended it, when and why, for those who may know. */
export function WhyRetired(p: { agent: string }) {
  const taken = useRead("access.member", { member: p.agent }).data?.taken;
  return (
    <Notice title={t("This agent is retired")}>
      {taken && <p>{rich("{who} retired it {when}.", { who: <By of={taken.by} />, when: <Time at={taken.at} /> })}</p>}
      {taken?.why && <blockquote dir="auto">{taken.why}</blockquote>}
      <p>{t("It can do nothing any more. What it did stays under its name.")}</p>
    </Notice>
  );
}
