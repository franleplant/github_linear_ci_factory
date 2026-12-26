// Direct conversations: opening one, and who can read it when an agent is in it (CHAT-17).
import { Eye, Plus, X } from "lucide-react";
import { useState } from "react";
import { useNavigate } from "react-router";
import { useAct, useAll, useRead } from "../../api/client";
import type { AnsweringFor, Channel, Member } from "../../api/ops.gen";
import { list, plural, rich, t } from "../../text";
import { Act, Dialog, Picker, RefusalText, Who, useCommand, useMembers } from "../../ui";

/** Who reads a conversation because they are responsible for an agent in it. */
export function AnsweredFor(p: { sponsors: AnsweringFor[] }) {
  if (p.sponsors.length === 0) return null;
  // One line for each who answers, with all the agents they answer for.
  const by = new Map<string, AnsweringFor[]>();
  for (const s of p.sponsors) by.set(`${s.by_team} ${s.sponsor}`, [...(by.get(`${s.by_team} ${s.sponsor}`) ?? []), s]);
  return (
    <ul className="answered-for" aria-label={t("Who else can read this")}>
      {[...by].map(([key, all]) => {
        const [s] = all;
        if (!s) return null;
        const names = { sponsor: <bdi key="s">{s.sponsor}</bdi>, agent: <bdi key="a">{list(all.map((x) => x.agent.name))}</bdi> };
        return (
          <li key={key}>
            <Eye aria-hidden="true" />
            <span>{s.by_team ? <>{rich("The team {sponsor} answers for {agent}, and everyone in it can read this.", names)} {s.people > 0 && plural(s.people, { one: "That is {n} person now.", other: "That is {n} people now." })}</> : rich("{sponsor} answers for {agent}, and can read this.", names)}</span>
          </li>
        );
      })}
    </ul>
  );
}

/** In place of the message box, once an agent in the conversation has another sponsor. */
export function Over(p: { channel: Channel }) {
  const go = useNavigate();
  const me = useRead("access.me", {}).data?.id;
  return (
    <div className="join">
      <p>{t("Someone else answers for an agent here now, and may not read what was said before. The conversation goes on in a new one.")}</p>
      <Act op="chat.open_direct" input={{ members: others(p.channel, me) }} label={t("Go on in a new conversation")} onDone={(c) => void go(`/chat/c/${c.id}`)} primary />
    </div>
  );
}
export const others = (c: Channel, me: string | undefined): string[] => (c.between ?? []).filter((m) => m !== me);

/** Chooses who is in a new conversation, starting from those in another one if there is one. */
export function NewDirect(p: { from?: string[]; label?: string }) {
  const [open, setOpen] = useState(false);
  const show = () => setOpen(true);
  return (
    <>
      {p.from ? (
        <button type="button" className="button" onClick={show}>
          {p.label ?? t("Add someone")}
        </button>
      ) : (
        <Start show={show} />
      )}
      <Dialog open={open} label={p.from ? t("New conversation with more members") : t("New direct message")} onClose={() => setOpen(false)}>
        {open && <Choose from={p.from ?? []} onDone={() => setOpen(false)} />}
      </Dialog>
    </>
  );
}
function Start(p: { show: () => void }) {
  useCommand({ id: "chat:direct", name: t("New direct message"), icon: <Plus aria-hidden="true" />, run: p.show });
  return (
    <button type="button" className="icon-button" aria-label={t("New direct message")} title={t("New direct message")} onClick={p.show}>
      <Plus aria-hidden="true" />
    </button>
  );
}

function Choose(p: { from: string[]; onDone: () => void }) {
  const [who, setWho] = useState(p.from);
  const act = useAct("chat.open_direct");
  const go = useNavigate();
  const members = useMembers();
  const teams = new Map(useAll("access.teams", {}).data?.items.map((s) => [s.scope, s.name]));
  const me = useRead("access.me", {}).data?.id;
  const rest = [...members.values()].filter((m) => m.active && m.id !== me && !who.includes(m.id));
  const sponsors = who.flatMap((id) => {
    const m = members.get(id);
    return m?.sponsor ? [answering(m, m.sponsor, members, teams)] : [];
  });
  return (
    <div className="dialog-body">
      {p.from.length > 0 && <p className="muted small">{t("Whoever you add does not see what was written so far, because this starts a new conversation.")}</p>}
      {who.length > 0 && (
        <ul className="chosen">
          {who.map((id) => (
            <li key={id}>
              <Who id={id} />
              <button type="button" className="icon-button" aria-label={t("Remove {name}", { name: members.get(id)?.name ?? "" })} onClick={() => setWho(who.filter((x) => x !== id))}>
                <X aria-hidden="true" />
              </button>
            </li>
          ))}
        </ul>
      )}
      <Picker label={t("People and agents")} options={rest.map((m) => ({ value: m.id, name: m.name, note: m.kind === "agent" ? t("Agent") : "" }))} onPick={(id) => setWho([...who, id])} />
      <AnsweredFor sponsors={sponsors} />
      <RefusalText error={act.error} />
      <div className="end">
        <button
          type="button"
          className="button primary"
          disabled={who.length === 0}
          onClick={() =>
            act.mutate({ members: who }, {
              onSuccess: (c) => {
                p.onDone();
                void go(`/chat/c/${c.id}`);
              },
            })
          }
        >
          {t("Open")}
        </button>
      </div>
    </div>
  );
}
function answering(agent: Member, sponsor: NonNullable<Member["sponsor"]>, members: Map<string, Member>, teams: Map<string, string>): AnsweringFor {
  const name = "team" in sponsor ? teams.get(`team:${sponsor.team}`) : members.get(sponsor.member)?.name;
  return { agent, sponsor: name ?? t("Someone"), by_team: "team" in sponsor, people: 0 };
}
