// What an agent is able to do, as opposed to what it may do. Tickets go by themselves only to agents
// that have the skills a ticket needs (TKT-9), so a gap has to be seen before the night and not after.
import { useState } from "react";
import { Link } from "react-router";
import { useAct, useRead } from "../../api/client";
import type { FreeTeam, SuitsNone } from "../../api/ops.gen";
import { list, number, plural, t } from "../../text";
import { Act, Dialog, FormButton, Menu, Reference, Section, Tag, TextField, toast, useNames } from "../../ui";
import { NobodyAble, lacksInShort } from "../tickets/Give";
import { CanButPaused } from "./Pause";

const words = (text: FormDataEntryValue | null) =>
  String(text ?? "")
    .split(",")
    .map((x) => x.trim())
    .filter(Boolean);

/** On the page of an agent: its skills, and a way to change them. */
export function Skills(p: { agent: string }) {
  const x = useRead("tickets.abilities", { member: p.agent }).data;
  if (!x) return null;
  const all = [...x.said, ...x.uses.filter((u) => !x.said.includes(u))];
  if (all.length === 0 && !x.can_change) return null;
  const tried = new Map((x.tried ?? []).map((s) => [s.ability, s]));
  const doubted = all.filter((s) => (tried.get(s)?.in_a_row ?? 0) >= 2);
  return (
    <Section
      title={t("Skills")}
      folded
      note={all.length > 0 && (doubted.length > 0 ? <>{t("Gave up what needs it: {skills}", { skills: list(doubted) })}</> : <bdi>{list(all)}</bdi>)}
      actions={
        x.can_change && (
          <FormButton
            op="tickets.can_do"
            label={t("Change skills")}
            submit={t("Save")}
            input={(form) => {
              const now = words(form.get("skills"));
              // Naming one again lets the agent try again, so what stays as it is is left out.
              const added = now.filter((s) => !x.said.includes(s));
              const same = added.length === 0 && x.said.every((s) => now.includes(s));
              return { member: p.agent, add: same ? now.filter((s) => !doubted.includes(s)) : added, remove: x.said.filter((s) => !now.includes(s)) };
            }}
          >
            <TextField name="skills" label={t("Skills")} tell={t("Separated by commas, such as rust or design. Use the words that tickets have.")} defaultValue={x.said.join(", ")} autoFocus />
          </FormButton>
        )
      }
    >
      {all.length === 0 ? (
        <p className="muted">{t("It has no skills on record. Tickets that need a skill do not go to it by themselves.")}</p>
      ) : (
        <ul className="skills">
          {all.map((s) => {
            const of = tried.get(s);
            return (
              <li key={s}>
                <Tag long>
                  <bdi>{s}</bdi>
                </Tag>
                {of && <span className="small muted">{t("{done} done, {left} given up", { done: number(of.done), left: number(of.gave_up) })}</span>}
                {doubted.includes(s) && (
                  <>
                    <span className="small">{t("Gets no more of these by itself.")}</span>
                    {x.can_change && <Act op="tickets.can_do" input={{ member: p.agent, add: [s] }} label={t("Let it try again")} />}
                  </>
                )}
              </li>
            );
          })}
        </ul>
      )}
      {x.uses.length > 0 && <p className="small muted">{t("From the services it can use: {names}", { names: list(x.uses) })}</p>}
    </Section>
  );
}

/** Tickets that miss the same thing are put right together. */
function sameGap(all: SuitsNone[]): SuitsNone[][] {
  const by = new Map<string, SuitsNone[]>();
  for (const x of all) {
    const key = JSON.stringify([x.needs ?? [], x.repositories ?? [], x.paused ?? []]);
    by.set(key, [...(by.get(key) ?? []), x]);
  }
  return [...by.values()];
}

/** The agent that someone names here gets such tickets from now on. */
export function SayWhoCan(p: { needs: string[]; who: { agent: string; gave_up?: string[] }[] }) {
  const names = useNames();
  const say = useAct("tickets.can_do");
  return (
    <Menu
      label={t("Which agent can do this")}
      button={t("Say who can")}
      choices={p.who.map((a) => ({
        name: names(a.agent),
        ...((a.gave_up ?? []).length > 0 ? { note: t("gave up the last ones") } : {}),
        run: () =>
          say.mutate(
            { member: a.agent, add: p.needs },
            {
              onSuccess: () => toast({ text: t("{name} gets such tickets from now on", { name: names(a.agent) }) }),
              onError: (e) => toast({ text: e.refusal.message, problem: true }),
            },
          ),
      }))}
    />
  );
}

function Gap(p: { of: SuitsNone[] }) {
  const [first] = p.of;
  const who = useRead("tickets.who_can", { ticket: first?.ticket.id ?? "" }).data;
  if (!first) return null;
  const needs = first.needs ?? [];
  const repositories = first.repositories ?? [];
  const paused = first.paused ?? [];
  return (
    <li>
      <div className="gap-head">
        <h3>
          <bdi>{needs.length > 0 ? list(needs) : t("A repository that they cannot change")}</bdi>
        </h3>
        {needs.length > 0 && paused.length === 0 && who && who.length > 0 && (
          <SayWhoCan needs={needs} who={who} />
        )}
      </div>
      {paused.slice(0, 3).map((a) => (
        <div className="gap-head" key={a}>
          <CanButPaused agent={a} />
        </div>
      ))}
      {(first.gave_up ?? []).length > 0 && <p className="small muted">{t("Those who are said to have this gave up the last ones.")}</p>}
      {(paused.length > 0 ? [] : repositories).map((r) => (
        <p key={r}>
          <Link to={`/code/${r}/settings`}>{t("Give access")}</Link> <Reference subject={`repo:${r}`} plain />
        </p>
      ))}
      <ul className="gap-tickets">
        {p.of.map((x) => (
          <li key={x.ticket.id}>
            <Link to={`/tickets/t/${x.ticket.id}`} dir="auto">
              {x.ticket.title}
            </Link>
          </li>
        ))}
      </ul>
    </li>
  );
}

/** How many tickets no agent of the team can do. What is missing, and who has it, is one press away. */
export function NobodyCan(p: { team: FreeTeam }) {
  const [open, setOpen] = useState(false);
  const all = p.team.suits_none ?? [];
  const count = p.team.suits_none_count ?? 0;
  const left = count - all.length;
  if (count === 0) return null;
  return (
    <>
      <button type="button" className="link nobody-can" aria-haspopup="dialog" onClick={() => setOpen(true)}>
        {plural(count, { one: "No agent there can do {n} of them", other: "No agent there can do {n} of them" })}
      </button>
      <Dialog open={open} label={t("What is missing")} onClose={() => setOpen(false)}>
        <div className="dialog-body">
          <ul className="gaps">
            {sameGap(all).map((of) => (
              <Gap key={of[0]?.ticket.id} of={of} />
            ))}
          </ul>
          {left > 0 && <p className="muted">{plural(left, { one: "{n} more ticket is not listed.", other: "{n} more tickets are not listed." })}</p>}
          <NobodyAble about={t("Or have an agent that can.")} />
        </div>
      </Dialog>
    </>
  );
}

/** On the page of one agent: what of the ready tickets is not for it. */
export function NotForIt(p: { team: FreeTeam }) {
  const all = p.team.suits_none ?? [];
  if (all.length === 0) return null;
  const lacks = { needs: [...new Set(all.flatMap((x) => x.needs ?? []))], gave_up: [...new Set(all.flatMap((x) => x.gave_up ?? []))], repositories: [...new Set(all.flatMap((x) => x.repositories ?? []))] };
  return (
    <span className="small muted">
      {plural(p.team.suits_none_count ?? 0, { one: "It is left out of {n}:", other: "It is left out of {n}:" })} {lacksInShort(lacks)}
    </span>
  );
}
