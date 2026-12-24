// What people reported, who is blocked, and where only some may take part for now (ADM-13).
import { useState } from "react";
import { useSearchParams } from "react-router";
import { useAll, useRead } from "../../api/client";
import type { Report } from "../../api/ops.gen";
import { t } from "../../text";
import { Act, By, CheckField, FormButton, Loaded, Notice, Page, Picker, Preview, Reference, Section, SelectField, Tag, TextField, Time, Who, useSubjects } from "../../ui";
import { BlockFields, blocking, whys } from "./parts";

const EMAIL = "email:";
/** A member, by name, or an address, which is all that is known of someone who wrote to a form. */
function Whom() {
  const [kind, setKind] = useState("member");
  const members = useSubjects({ teams: false }).map((o) => ({ ...o, value: o.value.slice("member:".length) }));
  return (
    <>
      <SelectField
        name="kind"
        label={t("Whom")}
        defaultValue="member"
        onChange={setKind}
        options={[
          { value: "member", name: t("A member") },
          { value: "email", name: t("Someone who wrote to a form") },
        ]}
      />
      {kind === "member" ? <Picker name="whom" label={t("Name")} options={members} required /> : <TextField name="whom" type="email" label={t("Email address")} required />}
    </>
  );
}
const whom = (f: FormData) => (f.get("kind") === "email" ? EMAIL : "") + String(f.get("whom")).trim();

const hours = [
  { value: "3", name: t("For 3 hours") },
  { value: "24", name: t("For a day") },
  { value: "72", name: t("For 3 days") },
  { value: "168", name: t("For a week") },
  { value: "720", name: t("For 30 days") },
];

function OneReport(p: { report: Report }) {
  const { report: r } = p;
  return (
    <li className="stacked">
      <p>
        <Tag tone="wait">{whys[r.why]}</Tag> <Reference subject={r.on} />
      </p>
      <Preview subject={r.on} />
      {r.text && <p dir="auto">{r.text}</p>}
      <p className="muted small">
        {r.by.member ? <By of={r.by} /> : t("Someone who was not signed in")} <Time at={r.at} />
        {r.settled && <> {r.settled.acted ? t("Something was done about it.") : t("It was found to be fine.")}</>}
      </p>
      {!r.settled && (
        <div className="actions">
          <Act op="moderation.settle" input={{ report: r.id, acted: true }} label={t("I did something about it")} />
          <Act op="moderation.settle" input={{ report: r.id, acted: false }} label={t("It is fine")} />
        </div>
      )}
    </li>
  );
}
function Reports(p: { place: string | null }) {
  const read = useAll("moderation.reports", { place: p.place });
  return (
    <Section title={t("Reports")}>
      <Loaded
        read={read}
        empty={(r) =>
          r.items.length === 0 && (
            <Notice title={t("Nothing was reported")}>
              <p>{t("Anyone who can see something can report it, also without signing in. Hide it or lock it from its own page or menu.")}</p>
            </Notice>
          )
        }
      >
        {(r) => (
          <ul className="plain-list" aria-label={t("Reports")}>
            {r.items.map((x) => (
              <OneReport key={x.id} report={x} />
            ))}
          </ul>
        )}
      </Loaded>
    </Section>
  );
}

function TakingPart(p: { place: string | null }) {
  const { place } = p;
  const read = useRead("moderation.get", { place });
  return (
    <Loaded read={read}>
      {(now) => (
        <>
          <Section
            title={t("Who may take part")}
            actions={
              now.yours &&
              (now.limited ? (
                <Act op="moderation.end_limit" input={{ place: now.limited.place }} />
              ) : (
                <FormButton op="moderation.limit" input={(f) => ({ place, hours: Number(f.get("hours")), only_members: f.get("members") === "on", reason: String(f.get("reason")) })}>
                  <p className="muted">{t("Everyone else can still read what is public, and nothing is lost.")}</p>
                  <SelectField name="hours" label={t("For how long")} options={hours} defaultValue="24" />
                  <CheckField name="members" label={t("Only members")} hint={t("Guests wait too, and so do those from another organization who share a channel.")} />
                  <TextField name="reason" label={t("Why")} hint={t("Only those who manage this place read it.")} rows={2} required maxLength={2000} />
                </FormButton>
              ))
            }
          >
            {now.limited ? (
              <p>
                {now.limited.only_members ? t("Only members, until") : t("Only those who are invited, until")} <Time at={now.limited.until} />. <span dir="auto">{now.limited.reason}</span>
              </p>
            ) : (
              <p className="muted">{t("Everyone who can see it and is signed in.")}</p>
            )}
          </Section>
          {now.yours && (
            <Section
              title={t("Blocked")}
              actions={
                <FormButton op="moderation.block" input={(f) => blocking(f, place, whom(f))}>
                  <Whom />
                  <BlockFields />
                </FormButton>
              }
            >
              {now.blocked.length === 0 ? (
                <p className="muted">{t("Nobody.")}</p>
              ) : (
                <ul className="plain-list" aria-label={t("Blocked")}>
                  {now.blocked.map((b) => (
                    <li key={`${b.place} ${b.whom}`}>
                      {b.whom.startsWith("email:") ? <bdi>{b.whom.slice(6)}</bdi> : <Who id={b.whom} />} <span dir="auto">{b.reason}</span>{" "}
                      <span className="muted small">
                        {b.until ? <>{t("until")} <Time at={b.until} /></> : t("until someone lifts it")}
                      </span>{" "}
                      <Act op="moderation.unblock" input={{ place: b.place, whom: b.whom }} />
                    </li>
                  ))}
                </ul>
              )}
            </Section>
          )}
        </>
      )}
    </Loaded>
  );
}

export function Moderation() {
  const [params] = useSearchParams();
  const place = params.get("in");
  return (
    <Page title={t("Moderation")}>
      <Reports place={place} />
      <TakingPart place={place} />
    </Page>
  );
}
