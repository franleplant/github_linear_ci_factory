// Channels shared between two organizations (CHAT-13): offering one, taking one up, and who is in it.
import { Building2 } from "lucide-react";
import { type FormEvent, useState } from "react";
import { org, useAct, useRead } from "../../api/client";
import type { LinkOut, Ops, ShareOut } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Act, Avatar, Dialog, Loaded, Picker, RefusalText, Section, Tag, TextField, useMembers } from "../../ui";

/** What the other organization pastes: where the channel is, and the secret that opens it once. */
type Code = { host: string; share: string; secret: string };
export const write = (c: Code): string => `${c.host}/${c.share}/${c.secret}`;
export function read(text: string): Code | null {
  const [, host = "", share = "", secret = ""] = /^\s*([a-z0-9-]+)\/([a-z0-9]+)\/([a-f0-9]{64})\s*$/.exec(text) ?? [];
  return secret ? { host, share, secret } : null;
}
const hex = (b: Uint8Array): string => [...b].map((x) => x.toString(16).padStart(2, "0")).join("");
const hashed = async (secret: string): Promise<string> => hex(new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(secret))));

const kept = (days: number | null | undefined): string =>
  days ? plural(days, { one: "Messages are kept for {n} day, the shorter time of the two organizations.", other: "Messages are kept for {n} days, the shorter time of the two organizations." }) : t("Both organizations keep messages for good.");

/** Offers a channel, and shows the code for it once. */
function Offer(p: { channel: string }) {
  const share = useAct("chat.share_channel");
  const [open, setOpen] = useState(false);
  const [code, setCode] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const close = () => {
    setOpen(false);
    setCode(null);
    setCopied(false);
    share.reset();
  };
  const offer = async () => {
    const secret = hex(crypto.getRandomValues(new Uint8Array(32)));
    share.mutate({ channel: p.channel, hash: await hashed(secret) }, { onSuccess: (s) => setCode(write({ host: org(), share: s.id, secret })) });
  };
  return (
    <>
      <button type="button" className="button" aria-haspopup="dialog" onClick={() => setOpen(true)}>
        {t("Share with another organization")}
      </button>
      <Dialog open={open} label={t("Share with another organization")} onClose={close}>
        <div className="dialog-body sharing">
          {code ? (
            <>
              <p>{t("Send this code to an administrator there. They enter it under Chat settings, Shared channels. It works once, and is not shown again.")}</p>
              <output className="code-once mono" aria-label={t("Code")}>
                {code}
              </output>
              <div className="actions">
                <button
                  type="button"
                  className="button primary"
                  onClick={async () => {
                    await navigator.clipboard.writeText(code);
                    setCopied(true);
                  }}
                >
                  {copied ? t("Copied") : t("Copy code")}
                </button>
                <button type="button" className="button" onClick={close}>
                  {t("Close")}
                </button>
              </div>
            </>
          ) : (
            <>
              <p>{t("Their administrators choose who of their members joins. Those people read everything here, also what was written before, and see nothing else of this organization.")}</p>
              <p className="muted">{t("Messages are then kept for the shorter time of the two organizations. You can stop sharing at any time.")}</p>
              <RefusalText error={share.error} />
              <div className="actions">
                <button type="button" className="button primary" aria-busy={share.isPending} onClick={() => void offer()}>
                  {t("Make a code")}
                </button>
                <button type="button" className="button" onClick={close}>
                  {t("Cancel")}
                </button>
              </div>
            </>
          )}
        </div>
      </Dialog>
    </>
  );
}

function SharedWith(p: { share: ShareOut; canManage: boolean }) {
  const { share: s } = p;
  return (
    <li>
      <Building2 aria-hidden="true" />
      <div>
        {s.with ? <strong dir="auto">{s.name}</strong> : <span>{t("Offered by {name}, not taken up yet", { name: s.by.name })}</span>}
        {s.with && <p className="muted small">{plural(s.members.length, { one: "{n} of their members is here", other: "{n} of their members are here" })}</p>}
      </div>
      {p.canManage && <Act op="chat.stop_sharing" input={{ share: s.id }} label={s.with ? t("Stop sharing") : t("Take back")} />}
    </li>
  );
}
/** In the details of a channel. */
export function ChannelSharing(p: { channel: Ops["chat.channel"]["output"] }) {
  const { channel: c } = p;
  if (c.channel.kind === "direct" || (c.shared.length === 0 && !c.can_manage)) return null;
  return (
    <Section title={t("Other organizations")}>
      {c.shared.length === 0 ? (
        <p className="muted">{t("Only this organization sees this channel.")}</p>
      ) : (
        <>
          <ul className="shares">
            {c.shared.map((s) => (
              <SharedWith key={s.id} share={s} canManage={c.can_manage} />
            ))}
          </ul>
          {c.shared.some((s) => s.with) && <p className="muted small">{kept(c.keep_days)}</p>}
        </>
      )}
      {c.can_manage && !c.channel.archived && <Offer channel={c.channel.id} />}
    </Section>
  );
}
/** Beside the name of a channel, so that nobody forgets who else reads it. */
export function SharedMark(p: { shared: ShareOut[] }) {
  const names = p.shared.filter((s) => s.with).map((s) => s.name);
  if (names.length === 0) return null;
  return (
    <p className="shared-mark small">
      <Building2 aria-hidden="true" />
      {t("Shared with {names}", { names: names.join(", ") })}
    </p>
  );
}

/** Channels of other organizations that you are in. They open there, in that organization. */
export function Elsewhere() {
  const all = useRead("chat.shared", {});
  const mine = all.data?.filter((l) => l.path) ?? [];
  if (mine.length === 0) return null;
  return (
    <nav aria-label={t("Shared by others")}>
      <header>
        <h2>{t("Shared by others")}</h2>
      </header>
      {mine.map((l) => (
        <a key={l.id} href={l.path ?? ""}>
          <Building2 aria-hidden="true" />
          <span>
            <bdi>{l.now?.name}</bdi> <span className="muted small" dir="auto">{l.now?.organization}</span>
          </span>
        </a>
      ))}
    </nav>
  );
}

function Who(p: { chosen: string[]; set: (all: string[]) => void }) {
  const all = useMembers();
  const can = [...all.values()].filter((m) => m.active && m.kind === "person" && !p.chosen.includes(m.id));
  return (
    <>
      <Picker label={t("Add a member")} options={can.map((m) => ({ value: m.id, name: m.name }))} onPick={(id) => p.set([...p.chosen, id])} />
      <ul className="chosen">
        {p.chosen.map((id) => (
          <li key={id}>
            <Avatar member={all.get(id)} />
            <bdi>{all.get(id)?.name}</bdi>
            <button type="button" className="button quiet" onClick={() => p.set(p.chosen.filter((x) => x !== id))}>
              {t("Remove")}
            </button>
          </li>
        ))}
      </ul>
    </>
  );
}

function Connect() {
  const connect = useAct("chat.connect_channel");
  const [open, setOpen] = useState(false);
  const [members, setMembers] = useState<string[]>([]);
  const [wrong, setWrong] = useState(false);
  const close = () => {
    setOpen(false);
    setMembers([]);
    setWrong(false);
    connect.reset();
  };
  const submit = async (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const code = read(String(new FormData(e.currentTarget).get("code")));
    setWrong(!code);
    if (code) connect.mutate({ host: code.host, share: code.share, hash: await hashed(code.secret), members }, { onSuccess: close });
  };
  return (
    <>
      <button type="button" className="button" aria-haspopup="dialog" onClick={() => setOpen(true)}>
        {t("Enter a code")}
      </button>
      <Dialog open={open} label={t("Connect a shared channel")} onClose={close}>
        <form className="dialog-body sharing" onSubmit={(e) => void submit(e)}>
          <TextField name="code" label={t("Code from the other organization")} required autoFocus mono autoComplete="off" />
          {wrong && (
            <p className="refusal" role="alert">
              {t("This is not a whole code. Copy all of it, with both slashes.")}
            </p>
          )}
          <Who chosen={members} set={setMembers} />
          <p className="muted small">{t("They read and write there as guests. You can change who it is at any time.")}</p>
          <RefusalText error={connect.error} />
          <div className="actions">
            <button type="submit" className="button primary" aria-busy={connect.isPending}>
              {t("Connect")}
            </button>
            <button type="button" className="button" onClick={close}>
              {t("Cancel")}
            </button>
          </div>
        </form>
      </Dialog>
    </>
  );
}

function Choose(p: { link: LinkOut; onClose: () => void }) {
  const set = useAct("chat.set_shared_members");
  const [members, setMembers] = useState(p.link.members.map((m) => m.id));
  return (
    <Dialog open label={t("Who is in {channel}", { channel: p.link.now?.name ?? "" })} onClose={p.onClose}>
      <div className="dialog-body sharing">
        <Who chosen={members} set={setMembers} />
        <RefusalText error={set.error} />
        <div className="actions">
          <button type="button" className="button primary" aria-busy={set.isPending} onClick={() => set.mutate({ share: p.link.id, members }, { onSuccess: p.onClose })}>
            {t("Save")}
          </button>
          <button type="button" className="button" onClick={p.onClose}>
            {t("Cancel")}
          </button>
        </div>
      </div>
    </Dialog>
  );
}
const states = (): Record<LinkOut["state"], string> => ({
  asking: t("Waits for the other organization"),
  open: t("Connected"),
  refused: t("The code was not good, or was used already"),
  ended: t("Not shared any more"),
});

/** For administrators: every channel that others share with this organization. */
export function SharedChannels() {
  const all = useRead("chat.shared", {});
  const [choosing, setChoosing] = useState<LinkOut | null>(null);
  return (
    <Section title={t("Shared channels")} actions={<Connect />}>
      <Loaded read={all} empty={(r) => r.length === 0 && <p className="muted">{t("None yet. When another organization shares a channel with yours, enter the code they send and choose who joins it.")}</p>}>
        {(r) => (
          <ul className="shares">
            {r.map((l) => (
              <li key={l.id}>
                <Building2 aria-hidden="true" />
                <div>
                  {l.path ? (
                    <a href={l.path}>
                      <strong dir="auto">{l.now?.name}</strong>
                    </a>
                  ) : (
                    <strong dir="auto">{l.now?.name ?? l.host}</strong>
                  )}{" "}
                  {l.now && <span className="muted">{t("of {organization}", { organization: l.now.organization })}</span>} {l.state !== "open" && <Tag>{states()[l.state]}</Tag>}
                  {l.state === "open" && (
                    <p className="muted small">
                      {plural(l.members.length, { one: "{n} of you is in it.", other: "{n} of you are in it." })} {kept(l.now?.keep_days)}
                    </p>
                  )}
                </div>
                {l.state === "open" && (
                  <>
                    <button type="button" className="button quiet" onClick={() => setChoosing(l)}>
                      {t("Choose who")}
                    </button>
                    <Act op="chat.disconnect_channel" input={{ share: l.id }} label={t("Leave channel")} />
                  </>
                )}
              </li>
            ))}
          </ul>
        )}
      </Loaded>
      {choosing && <Choose link={choosing} onClose={() => setChoosing(null)} />}
    </Section>
  );
}
