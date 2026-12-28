import { BellOff, Smile } from "lucide-react";
import { useRef, useState } from "react";
import { type Refused, useAct, useAll, useRead } from "../../api/client";
import type { WorkingHours } from "../../api/ops.gen";
import { fullTime, moment, plural, rich, t } from "../../text";
import { Act, Asked, Avatar, By, CheckField, Dialog, Emoji, Form, FormButton, Loaded, Page, Picker, RefusalText, Section, SelectField, TextField, toast, useMembers, useNames, useNow, usePrefs } from "../../ui";
import { EmojiPicker } from "./Message";
import { SharedChannels } from "./Sharing";
import { useMe } from "./talk";

const HOUR = 3_600_000;
const until = (choice: string): number | null => {
  if (choice === "today") return new Date().setHours(23, 59, 59, 0);
  return choice ? Date.now() + Number(choice) * HOUR : null;
};
const time = (minutes: number): string => `${String(Math.floor(minutes / 60)).padStart(2, "0")}:${String(minutes % 60).padStart(2, "0")}`;
const minutes = (s: string): number => Number(s.slice(0, 2)) * 60 + Number(s.slice(3, 5));
const zone = (): number => -new Date().getTimezoneOffset();
/** Monday to Sunday, in the reader's language. */
const days = (): string[] => [...Array(7).keys()].map((i) => moment(Date.UTC(2024, 0, 1 + i), { weekday: "short", timeZone: "UTC" }));

/** What others see about you, and when messages reach you (CHAT-11). */
export function MyStatus() {
  const read = useRead("chat.status", {});
  const now = useNow();
  const [open, setOpen] = useState(false);
  const [emoji, setEmoji] = useState<string | null>(null);
  const quiet = useAct("chat.set_quiet");
  const me = useMe();
  const s = read.data;
  const over = Boolean(s?.until && s.until <= now);
  const held = (s?.do_not_disturb_until ?? 0) > now;
  const close = () => {
    setOpen(false);
    setEmoji(null);
  };
  const hold = (h: number | null) => quiet.mutate({ hours: s?.hours ?? null, urgent_from: s?.urgent_from ?? "people", do_not_disturb_until: h === null ? null : Date.now() + h * HOUR });
  return (
    <>
      <button type="button" className="button quiet my-status" onClick={() => setOpen(true)} aria-haspopup="dialog">
        {held ? <BellOff aria-hidden="true" /> : s?.emoji && !over ? <Emoji of={s.emoji} /> : <Smile aria-hidden="true" />}
        <span>{held ? t("Not disturbed") : s?.text && !over ? <bdi>{s.text}</bdi> : t("Set status")}</span>
      </button>
      <Dialog open={open} label={t("Your status")} onClose={close}>
        <Form
          op="chat.set_status"
          editing={me && `member:${me}`}
          submit={t("Save status")}
          onCancel={close}
          onDone={close}
          input={(f) => ({ text: String(f.get("text")), emoji: emoji ?? s?.emoji ?? "", until: until(String(f.get("until"))) })}
        >
          <div className="status-line">
            <EmojiPicker label={t("Choose an emoji")} onPick={setEmoji}>
              {(emoji ?? s?.emoji) || <Smile aria-hidden="true" />}
            </EmojiPicker>
            <TextField name="text" label={t("What are you doing?")} defaultValue={over ? "" : (s?.text ?? "")} maxLength={100} autoFocus />
          </div>
          <SelectField
            name="until"
            label={t("Until")}
            options={[
              { value: "", name: t("I change it") },
              { value: "1", name: t("In an hour") },
              { value: "4", name: t("In 4 hours") },
              { value: "today", name: t("The end of today") },
            ]}
          />
        </Form>
        <div className="dialog-body quieting">
          <p>
            <strong>{t("Do not disturb")}</strong>
            <br />
            <span className="muted small">{held ? t("On until {time}. What is sent to you meanwhile arrives then.", { time: fullTime(s?.do_not_disturb_until ?? 0) }) : t("Holds messages back for a while. They arrive afterwards.")}</span>
          </p>
          <div className="actions">
            {held ? (
              <button type="button" className="button" onClick={() => hold(null)}>
                {t("Turn off")}
              </button>
            ) : (
              [1, 4, 24].map((h) => (
                <button key={h} type="button" className="button" onClick={() => hold(h)}>
                  {plural(h, { one: "{n} hour", other: "{n} hours" })}
                </button>
              ))
            )}
          </div>
          <RefusalText error={quiet.error} />
        </div>
      </Dialog>
    </>
  );
}

function Quiet() {
  const me = useMe();
  const read = useRead("chat.status", {});
  return (
    <Section title={t("When messages reach you")}>
      <Loaded read={read}>
        {(s) => {
          const h: WorkingHours = s.hours ?? { days: [1, 2, 3, 4, 5], from: 540, to: 1080, utc_offset: zone() };
          return (
            <Form
              op="chat.set_quiet"
              editing={me && `member:${me}`}
              submit={t("Save times")}
              onDone={() => toast({ text: t("Times saved") })}
              input={(f) => {
                const chosen = f.getAll("day").map(Number);
                return {
                  hours: f.has("use") && chosen.length ? { days: chosen, from: minutes(String(f.get("from"))), to: minutes(String(f.get("to"))), utc_offset: zone() } : null,
                  do_not_disturb_until: s.do_not_disturb_until ?? null,
                  urgent_from: String(f.get("urgent")) as "people" | "nobody" | "anyone",
                };
              }}
            >
              <CheckField name="use" label={t("Only during my working hours")} hint={t("What is sent at other times waits until you are back.")} defaultChecked={Boolean(s.hours)} />
              {/* Only there while the box above is ticked. */}
              <div className="chat-hours">
                <fieldset className="chat-days">
                  <legend>{t("Days")}</legend>
                  {days().map((name, i) => (
                    <label key={i}>
                      <input type="checkbox" name="day" value={i + 1} defaultChecked={h.days.includes(i + 1)} /> {name}
                    </label>
                  ))}
                </fieldset>
                <div className="hours">
                  <div className="field">
                    <label htmlFor="hours-from">{t("From")}</label>
                    <input id="hours-from" type="time" name="from" defaultValue={time(h.from)} required />
                  </div>
                  <div className="field">
                    <label htmlFor="hours-to">{t("To")}</label>
                    <input id="hours-to" type="time" name="to" defaultValue={time(h.to)} required />
                  </div>
                </div>
              </div>
              <SelectField
                name="urgent"
                label={t("Who can reach you at any time with an urgent message")}
                defaultValue={s.urgent_from ?? "people"}
                options={[
                  { value: "people", name: t("People") },
                  { value: "anyone", name: t("People and agents") },
                  { value: "nobody", name: t("Nobody") },
                ]}
              />
            </Form>
          );
        }}
      </Loaded>
    </Section>
  );
}

async function base64(file: File): Promise<string> {
  const bytes = new Uint8Array(await file.arrayBuffer());
  let s = "";
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s);
}
function OwnEmoji() {
  const read = useAll("chat.emoji", {});
  const add = useAct("chat.add_emoji");
  const { full } = usePrefs();
  const file = useRef<HTMLInputElement>(null);
  const [problem, setProblem] = useState<Refused | null>(null);
  return (
    <Section title={t("The organization's own emoji")}>
      <Loaded read={read} empty={(r) => r.items.length === 0 && <p className="muted">{t("None yet. Add a small square picture and write its name between colons.")}</p>}>
        {(r) => (
          <ul className="own-emoji">
            {r.items.map((e) => (
              <li key={e.name}>
                <img src={e.image} alt="" />
                <span className="mono">{`:${e.name}:`}</span>
                <span className="muted small">{rich("added by {who}", { who: <By of={e.by} /> })}</span>
                <Act op="chat.remove_emoji" input={{ name: e.name }} label={t("Remove")} />
              </li>
            ))}
          </ul>
        )}
      </Loaded>
      <details open={full}>
        <summary>{t("Add one")}</summary>
        <form
          className="add-emoji"
          onSubmit={async (e) => {
            e.preventDefault();
            const form = e.currentTarget;
            const picture = file.current?.files?.[0];
            if (!picture) return;
            setProblem(null);
            add.mutate(
              { name: String(new FormData(form).get("name")).replaceAll(":", "").trim(), base64: await base64(picture) },
              { onSuccess: () => form.reset(), onError: setProblem },
            );
          }}
        >
          <TextField name="name" label={t("Name")} required maxLength={40} mono />
          <div className="field">
            <label htmlFor="emoji-file">{t("Picture")}</label>
            <input id="emoji-file" ref={file} type="file" accept="image/png,image/gif,image/webp,image/jpeg" required />
          </div>
          <button type="submit" className="button" aria-busy={add.isPending}>
            {t("Add emoji")}
          </button>
        </form>
      </details>
      <RefusalText error={problem} />
    </Section>
  );
}

function GroupFields(p: { members: string[]; set: (m: string[]) => void; handle?: string; name?: string }) {
  const all = useMembers();
  return (
    <>
      <TextField name="name" label={t("Name")} required autoFocus={!p.handle} defaultValue={p.name ?? ""} />
      {!p.handle && <TextField name="handle" label={t("Written as @")} hint={t("Lower case, with dashes: on-call")} required mono />}
      <Picker label={t("Add a member")} options={[...all.values()].filter((m) => m.active && !p.members.includes(m.id)).map((m) => ({ value: m.id, name: m.name }))} onPick={(id) => p.set([...p.members, id])} />
      <ul className="chat-chosen">
        {p.members.map((id) => (
          <li key={id}>
            <Avatar member={all.get(id)} />
            <bdi>{all.get(id)?.name}</bdi>
            <button type="button" className="button quiet" onClick={() => p.set(p.members.filter((x) => x !== id))}>
              {t("Remove")}
            </button>
          </li>
        ))}
      </ul>
    </>
  );
}
function Groups() {
  const read = useAll("chat.groups", {});
  const name = useNames();
  const [members, setMembers] = useState<string[]>([]);
  const [editing, setEditing] = useState<string | null>(null);
  const group = read.data?.items.find((g) => g.handle === editing);
  return (
    <Section
      title={t("Groups to mention")}
      actions={
        <FormButton op="chat.save_group" label={t("New group")} submit={t("Save group")} onDone={() => setMembers([])} input={(f) => ({ name: String(f.get("name")), handle: String(f.get("handle")).replace("@", "").trim(), members })}>
          <GroupFields members={members} set={setMembers} />
        </FormButton>
      }
    >
      <Loaded read={read} empty={(r) => r.items.length === 0 && <p className="muted">{t("None yet. A group is for reaching the same people often, such as whoever is on call.")}</p>}>
        {(r) => (
          <ul className="people">
            {r.items.map((g) => (
              <li key={g.handle}>
                <strong dir="auto">{g.name}</strong>
                <span className="mono muted">{`@${g.handle}`}</span>
                <span className="muted small">{g.members.map(name).join(", ")}</span>
                <button
                  type="button"
                  className="button quiet"
                  onClick={() => {
                    setMembers(g.members);
                    setEditing(g.handle);
                  }}
                >
                  {t("Change")}
                </button>
                <Act op="chat.delete_group" input={{ handle: g.handle }} label={t("Delete")} />
              </li>
            ))}
          </ul>
        )}
      </Loaded>
      <Dialog open={Boolean(group)} label={t("Change group")} onClose={() => setEditing(null)}>
        {group && (
          <Form
            op="chat.save_group"
            submit={t("Save group")}
            onCancel={() => setEditing(null)}
            onDone={() => {
              setEditing(null);
              setMembers([]);
            }}
            input={(f) => ({ handle: group.handle, name: String(f.get("name")), members })}
          >
            <GroupFields members={members} set={setMembers} handle={group.handle} name={group.name} />
          </Form>
        )}
      </Dialog>
    </Section>
  );
}

function Retention() {
  const read = useRead("chat.retention", {});
  const [open, setOpen] = useState<{ public: number | null; private: number | null; direct: number | null } | null>(null);
  const kept = Object.values(read.data ?? {}).filter((n) => typeof n === "number" && n > 0);
  const kinds = [
    ["public", t("Public channels")],
    ["private", t("Private channels")],
    ["direct", t("Direct messages")],
  ] as const;
  return (
    <Section title={t("How long messages are kept")} folded note={read.data && (kept.length > 0 ? t("some are removed") : t("for good"))}>
      <p className="muted small">{t("Older messages are removed for good. Discussions of tickets, pull requests and runs are kept as long as those are.")}</p>
      <Loaded read={read}>
        {(r) => (
          <form
            key={JSON.stringify(r)}
            className="retention"
            onSubmit={(e) => {
              e.preventDefault();
              const f = new FormData(e.currentTarget);
              const n = (k: string) => Number(f.get(k)) || null;
              setOpen({ public: n("public"), private: n("private"), direct: n("direct") });
            }}
          >
            {kinds.map(([k, label]) => (
              <TextField key={k} name={k} type="number" label={label} tell={t("Days. Empty keeps them for good.")} defaultValue={r[k] ? String(r[k]) : ""} />
            ))}
            <button type="submit" className="button">
              {t("Change how long")}
            </button>
          </form>
        )}
      </Loaded>
      {open && <RetentionAsked input={open} onClose={() => setOpen(null)} />}
    </Section>
  );
}
function RetentionAsked(p: { input: { public: number | null; private: number | null; direct: number | null }; onClose: () => void }) {
  const say = (n: number | null) => (n ? plural(n, { one: "{n} day", other: "{n} days" }) : t("for good"));
  const asks = t("Public channels: {public}. Private channels: {private}. Direct messages: {direct}. What is older is removed for good.", { public: say(p.input.public), private: say(p.input.private), direct: say(p.input.direct) });
  return <Asked op="chat.set_retention" input={p.input} label={t("Change how long")} asks={asks} done={t("Changed")} onClose={p.onClose} />;
}

export function ChatSettings() {
  return (
    <Page title={t("Chat settings")}>
      <Quiet />
      <Groups />
      <OwnEmoji />
      <SharedChannels />
      <Retention />
      <p className="muted">{t("To change a channel, open it and choose its number of members.")}</p>
    </Page>
  );
}
