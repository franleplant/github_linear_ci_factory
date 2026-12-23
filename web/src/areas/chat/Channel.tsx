import { UserMinus } from "lucide-react";
import { useEffect, useId, useState } from "react";
import { useAct, useAll, useRead } from "../../api/client";
import type { ChannelMember } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Act, Asked, Avatar, FormButton, Loaded, Picker, RefusalText, Section, Tag, TextField, useMembers } from "../../ui";
import { NewDirect, others } from "./Direct";
import { useDo } from "./Message";
import { ChannelSharing } from "./Sharing";

/** Follows the discussion of an object here, as a thread (CHAT-6). */
function FollowObject(p: { channel: string }) {
  return (
    <FormButton op="chat.show_discussion" submit={t("Follow here")} input={(f) => ({ channel: p.channel, object: String(f.get("object")).trim().replace(/^.*\/at\//, "").replace(/^#/, "ticket:") })}>
      <TextField name="object" label={t("Ticket, pull request or run")} hint={t("Its address or name, such as ticket:k3f9")} required autoFocus />
      <p className="muted small">{t("Its discussion appears as a thread. Those who cannot see the object see only that something private is linked.")}</p>
    </FormButton>
  );
}

/** Changes at once, and then follows what the server says. */
function Toggle(p: { label: string; hint: string; on: boolean; set: (on: boolean) => void }) {
  const id = useId();
  const [on, setOn] = useState(p.on);
  useEffect(() => setOn(p.on), [p.on]);
  return (
    <>
      <input
        id={id}
        type="checkbox"
        checked={on}
        aria-describedby={`${id}-hint`}
        onChange={(e) => {
          setOn(e.target.checked);
          p.set(e.target.checked);
        }}
      />
      <label htmlFor={id}>{p.label}</label>
      <p className="hint" id={`${id}-hint`}>
        {p.hint}
      </p>
    </>
  );
}

export function ChannelDetails(p: { id: string; onGone: () => void }) {
  const read = useRead("chat.channel", { channel: p.id });
  const members = useMembers();
  const teams = useAll("access.teams", {});
  const me = useRead("access.me", {}).data?.id;
  const add = useAct("chat.add_members");
  const act = useDo();
  const [leaving, setLeaving] = useState<ChannelMember | null>(null);
  return (
    <Loaded read={read}>
      {(c) => {
        const { channel: x } = c;
        const here = new Set(c.members.map((m) => m.author.id));
        const options = [
          ...[...members.values()].filter((m) => m.active && !here.has(m.id)).map((m) => ({ value: m.id, name: m.name, note: m.kind === "agent" ? t("Agent") : "" })),
          ...(teams.data?.items ?? []).filter((s) => !c.teams.includes(s.scope.slice(5))).map((s) => ({ value: s.scope, name: s.name, note: t("Team") })),
        ];
        const direct = x.kind === "direct";
        return (
          <div className="details">
            {!direct && (
              <Section
                title={t("About")}
                actions={
                  c.can_manage && (
                    <FormButton
                      op="chat.edit_channel"
                      editing={{ subject: `channel:${x.id}`, version: c.version }}
                      submit={t("Save")}
                      input={(f) => ({ channel: x.id, name: String(f.get("name")), purpose: String(f.get("purpose")), topic: String(f.get("topic")), ...(f.get("keep") ? { keep_days: Number(f.get("keep")) } : {}) })}
                    >
                      <TextField name="name" label={t("Name")} defaultValue={x.name} required />
                      <TextField name="purpose" label={t("What it is for")} defaultValue={x.purpose} />
                      <TextField name="topic" label={t("What is going on now")} defaultValue={x.topic} />
                      <TextField name="keep" type="number" label={t("Remove messages after this many days")} hint={t("The organization's own limit applies as well.")} defaultValue={x.keep_days ? String(x.keep_days) : ""} />
                    </FormButton>
                  )
                }
              >
                {x.purpose ? <p dir="auto">{x.purpose}</p> : <p className="muted">{t("Nobody said yet what this channel is for.")}</p>}
                {x.topic && (
                  <p>
                    <span className="muted small">{t("Now:")}</span> <bdi>{x.topic}</bdi>
                  </p>
                )}
              </Section>
            )}
            <p className="muted small">{c.keep_days ? plural(c.keep_days, { one: "Messages here are removed after {n} day.", other: "Messages here are removed after {n} days." }) : t("Messages here are kept for good.")}</p>
            {c.joined && !x.over && (
              <Section title={t("What you hear")}>
                <div className="check">
                  <Toggle label={t("Mute everything")} hint={t("Messages that mention you by name still reach you.")} on={c.muted} set={(muted) => act("chat.mute_channel", { channel: x.id, muted, bots_muted: c.bots_muted })} />
                  <Toggle label={t("Mute only automation")} hint={t("Posts by workflows, agents and programs do not count as new.")} on={c.bots_muted} set={(bots_muted) => act("chat.mute_channel", { channel: x.id, muted: c.muted, bots_muted })} />
                </div>
              </Section>
            )}
            <Section title={t("Members")}>
              {c.teams.length > 0 && <p className="muted small">{t("Everyone in these teams is here: {teams}", { teams: c.teams.join(", ") })}</p>}
              <ul className="people">
                {c.members.map((m) => (
                  <li key={m.author.id}>
                    <Avatar member={m.author} />
                    <bdi>{m.author.name}</bdi>
                    {m.author.kind === "agent" && <Tag>{t("Agent")}</Tag>}
                    {c.shared.filter((s) => s.members.some((x) => x.id === m.author.id)).map((s) => (
                      <Tag key={s.id}>{s.name}</Tag>
                    ))}
                    {m.level === "manage" && !direct && <Tag>{t("Manages this")}</Tag>}
                    {m.presence && (
                      <span className="muted small">
                        {m.presence.emoji} <bdi>{m.presence.text}</bdi> {m.presence.quiet && t("Off now")}
                      </span>
                    )}
                    {c.can_manage && !direct && !m.team && (
                      <button type="button" className="icon-button" aria-label={t("Remove {name}", { name: m.author.name })} onClick={() => setLeaving(m)}>
                        <UserMinus aria-hidden="true" />
                      </button>
                    )}
                  </li>
                ))}
              </ul>
              {direct && <NewDirect from={others(x, me)} />}
              {!direct && (
                <>
                  <Picker
                    label={t("Add someone")}
                    busy={add.isPending}
                    options={options}
                    onPick={(v) => add.mutate(v.startsWith("team:") ? { channel: x.id, teams: [v.slice(5)] } : { channel: x.id, members: [v] })}
                  />
                  <RefusalText error={add.error} />
                </>
              )}
            </Section>
            <ChannelSharing channel={c} />
            {leaving && <Remove channel={x.id} who={leaving} onClose={() => setLeaving(null)} />}
            {!direct && (
              <div className="actions">
                {!x.archived && <FollowObject channel={x.id} />}
                {c.can_manage && (
                  <Act
                    op="chat.archive_channel"
                    input={{ channel: x.id, archived: !x.archived }}
                    label={x.archived ? t("Open it again") : t("Archive channel")}
                    done={x.archived ? t("Channel opened again") : t("Channel archived")}
                    undo={() => ({ op: "chat.archive_channel", input: { channel: x.id, archived: x.archived } })}
                  />
                )}
                {c.joined && <Act op="chat.leave_channel" input={{ channel: x.id }} onDone={p.onGone} />}
              </div>
            )}
          </div>
        );
      }}
    </Loaded>
  );
}
function Remove(p: { channel: string; who: ChannelMember; onClose: () => void }) {
  return <Asked op="chat.remove_member" input={{ channel: p.channel, who: { member: p.who.author.id } }} label={t("Remove {name}", { name: p.who.author.name })} onClose={p.onClose} />;
}
