import { useState } from "react";
import { org, useAct, useRead } from "../../api/client";
import type { Caps, LevelName, TokenInfo } from "../../api/ops.gen";
import { list, t } from "../../text";
import { Act, Copyable, Dialog, FormButton, RefusalText, Row, Rows, Section, SelectField, StatusMark, TextField, Time, levelOptions, levels, longSecret, useNow, useSecret, usePlaces } from "../../ui";

const DAY = 86_400_000;

/** What a token is limited to, in words. `names` are those of the places that the reader can see. */
function limits(caps: Caps[], names: Map<string, string>): string {
  if (caps.length === 0) return t("Everything its member can do");
  return caps
    .map((c) => {
      const places = Object.entries(c.places).map(([place, level]) => t("{place}: {level}", { place: names.get(place) ?? place, level: levels[level] }));
      const elsewhere = places.length ? t("elsewhere: {level}", { level: levels[c.elsewhere] }) : levels[c.elsewhere];
      return [...places, elsewhere, ...(c.operations ? [t("only {operations}", { operations: list(c.operations) })] : [])].join(", ");
    })
    .join("; ");
}

function AddToken(p: { member: string }) {
  const { secret, hash, next } = useSecret(longSecret);
  const [shown, setShown] = useState("");
  const places = usePlaces();
  return (
    <>
      <FormButton
        op="access.add_token"
        input={(form) => {
          const [place, level] = [String(form.get("place")).trim(), String(form.get("level")) as LevelName];
          const operations = String(form.get("operations")).split(/[\s,]+/).filter(Boolean);
          const days = Number(form.get("days"));
          const limited = place !== "" || level !== "manage" || operations.length > 0;
          const caps: Caps = { places: place ? { [place]: level } : {}, elsewhere: place ? "none" : level, ...(operations.length ? { operations } : {}) };
          return { member: p.member, name: String(form.get("name")), hash, ...(limited ? { caps } : {}), ...(days ? { expires: Date.now() + days * DAY } : {}) };
        }}
        onDone={() => {
          setShown(secret);
          next();
        }}
      >
        <TextField name="name" label={t("Name")} hint={t("Shown beside everything done with it.")} required autoFocus maxLength={100} />
        <SelectField name="level" label={t("At most")} options={levelOptions()} defaultValue="write" />
        <SelectField key={places.length} name="place" label={t("Only in")} options={[{ value: "", name: t("Everywhere") }, ...places]} />
        <TextField name="operations" label={t("Only these operations")} hint={t("Such as tickets.* or tickets.claim. All, if you leave it out.")} mono />
        <SelectField
          name="days"
          label={t("Works for")}
          defaultValue="90"
          options={[
            { value: "7", name: t("A week") },
            { value: "90", name: t("Three months") },
            { value: "365", name: t("A year") },
            { value: "0", name: t("Until it is revoked") },
          ]}
        />
      </FormButton>
      <Dialog open={shown !== ""} label={t("Your access token")} onClose={() => setShown("")} alert>
        <div className="dialog-body">
          <p>{t("Copy it now. Plumbline keeps only a fingerprint of it, so nobody can show it to you again.")}</p>
          <Copyable label={t("Access token")} value={shown} />
          <Copyable label={t("Address for MCP")} value={`${location.origin}/mcp/${org()}`} />
        </div>
      </Dialog>
    </>
  );
}

/** A token for Git on someone's own computer, made where they are told that they need one. */
export function GitToken() {
  const { secret, hash } = useSecret(longSecret);
  const me = useRead("access.me", {}).data;
  const make = useAct("access.add_token");
  if (!me || me.kind !== "person") return null;
  if (make.isSuccess)
    return (
      <Copyable label={t("Access token")} tell={t("Copy it now, it is not shown again. It works for three months, and you can revoke it on your own page.")} value={secret} />
    );
  return (
    <>
      <button
        type="button"
        className="button"
        disabled={!hash}
        aria-busy={make.isPending}
        onClick={() => make.mutate({ member: me.id, name: t("Git"), hash, caps: { places: {}, elsewhere: "write" }, expires: Date.now() + 90 * DAY })}
      >
        {t("Make an access token")}
      </button>
      <RefusalText error={make.error} />
    </>
  );
}

export function Tokens(p: { member: string; folded?: boolean }) {
  const tokens = useRead("access.tokens", { member: p.member });
  const now = useNow();
  const names = new Map(usePlaces().map((x) => [x.value, x.name]));
  // Only for whoever answers for them.
  if (!tokens.data) return null;
  const state = (x: TokenInfo) => {
    if (x.expires && x.expires <= now)
      return (
        <StatusMark mark="crossed" tone="bad">
          {t("Expired")}
        </StatusMark>
      );
    if (x.runs_out)
      return (
        <StatusMark mark="warn" tone="wait">
          {t("Runs out soon")}
        </StatusMark>
      );
    return (
      <span className="muted small">
        {x.last_used ? (
          <>
            {t("Last used")} <Time at={x.last_used} />
          </>
        ) : (
          t("Never used")
        )}
      </span>
    );
  };
  return (
    <Section title={t("Access tokens")} {...(p.folded && { folded: true })} actions={<AddToken member={p.member} />}>
      <p className="muted">{t("For signing in from a program. What it does is shown as done by it, and never counts as a person confirming something.")}</p>
      {tokens.data.length > 0 && (
        <Rows label={t("Access tokens")}>
          {tokens.data.map((x) => (
            <Row
              key={x.client}
              title={x.name}
              meta={
                <>
                  {limits(x.caps, names)}
                  {x.expires && (
                    <>
                      {" · "}
                      {t("until")} <Time at={x.expires} />
                    </>
                  )}
                </>
              }
              status={state(x)}
              actions={
                <>
                  {x.runs_out && <Act op="access.keep_tokens" input={{ clients: [x.client], days: 90 }} label={t("Keep for three months")} />}
                  <Act op="access.revoke_token" input={{ client: x.client }} label={t("Revoke")} />
                </>
              }
            />
          ))}
        </Rows>
      )}
    </Section>
  );
}
