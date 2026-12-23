// Who signed what, and the keys that show it (CODE-11).
import { KeyRound, Plus } from "lucide-react";
import { useRead } from "../../api/client";
import type { Signed } from "../../api/ops.gen";
import { rich, t } from "../../text";
import { Act, CodeSnippet, FormButton, Loaded, Notice, Page, Row, Rows, StatusMark, Tag, TextField, Time, Who } from "../../ui";

/** One line about a signature. */
export function SignedBy(p: { signed: Signed }) {
  const s = p.signed;
  switch (s.state) {
    case "by":
      return <StatusMark mark="done" tone="good">{rich("Signed by {who}", { who: <Who id={s.member} /> })}</StatusMark>;
    case "by_plumbline":
      return <StatusMark mark="done" tone="good">{t("Made here and signed by Plumbline")}</StatusMark>;
    case "removed":
      return <StatusMark mark="dashed">{rich("Signed with a key that {who} has removed", { who: <Who id={s.member} /> })}</StatusMark>;
    case "unknown":
      return <StatusMark mark="dashed">{t("Signed with a key that nobody here has added")}</StatusMark>;
    case "wrong":
      return <StatusMark mark="failed" tone="bad">{t("The signature is for something else. This may have been altered.")}</StatusMark>;
    case "no":
      return <StatusMark mark="empty">{t("Not signed")}</StatusMark>;
  }
}

function AddKey() {
  return (
    <FormButton op="code.add_key" primary icon={<Plus aria-hidden="true" />} input={(form) => ({ name: String(form.get("name")), key: String(form.get("key")) })}>
      <TextField name="name" label={t("Name")} hint={t("Such as the computer it is on")} required autoFocus maxLength={80} />
      <TextField name="key" label={t("Public key")} hint={t("A line that starts with ssh-ed25519 or similar, or an OpenPGP public key block")} rows={5} required mono />
    </FormButton>
  );
}

/** The keys of whoever is signed in. */
export function Keys() {
  const read = useRead("code.keys", {});
  return (
    <Page title={t("Your keys")} crumbs={[{ name: t("Code"), to: "/code" }]} actions={<AddKey />}>
      <p>{t("Commits you sign with one of these show that they are yours, and an SSH key lets you clone and push over SSH. Commits you make here on screen are signed by Plumbline for you.")}</p>
      <Loaded
        read={read}
        empty={(all) =>
          all.length === 0 && (
            <Notice title={t("No keys yet")} icon={KeyRound}>
              <p>{t("If you have none, make one and have Git sign with it. Then add the public part, which is the file that ends in .pub.")}</p>
              <CodeSnippet language="sh" text={"ssh-keygen -t ed25519\ngit config --global gpg.format ssh\ngit config --global user.signingkey ~/.ssh/id_ed25519.pub\ngit config --global commit.gpgsign true"} />
            </Notice>
          )
        }
      >
        {(all) => (
          <Rows label={t("Your keys")}>
            {all.map((k) => (
              <Row
                key={k.fingerprint}
                lead={<KeyRound aria-hidden="true" />}
                title={k.name}
                meta={
                  <>
                    <span className="mono">{k.fingerprint.slice(0, 20)}…</span> <Time at={k.added_at} />
                    {k.last_used != null && <>, {rich("last used {when}", { when: <Time at={k.last_used} /> })}</>}
                  </>
                }
                status={k.removed_at != null && <Tag>{t("Removed")}</Tag>}
                actions={k.removed_at == null && <Act op="code.remove_key" label={t("Remove")} input={{ fingerprint: k.fingerprint }} />}
              />
            ))}
          </Rows>
        )}
      </Loaded>
    </Page>
  );
}
