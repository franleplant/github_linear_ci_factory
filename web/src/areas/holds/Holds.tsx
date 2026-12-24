// What stays although it is deleted or its time is over, for owners (ADM-14).
import { useState } from "react";
import { useAll, useRead } from "../../api/client";
import type { HoldOn, HoldShown } from "../../api/ops.gen";
import { t } from "../../text";
import { By, FormButton, Loaded, Notice, Page, Picker, Reference, Section, SelectField, Tag, TextField, Time, Who, subjectFrom, usePlaces, useSubjects } from "../../ui";

const often = [
  { value: "30", name: t("Every 30 days") },
  { value: "90", name: t("Every 90 days") },
  { value: "180", name: t("Every 180 days") },
  { value: "365", name: t("Every year") },
];

function On(p: { on: HoldOn }) {
  return "member" in p.on ? <Who id={p.on.member} /> : <Reference subject={p.on.place} />;
}

function OneHold(p: { hold: HoldShown }) {
  const h = p.hold;
  const decide = (form: FormData) => ({ hold: h.id, reason: String(form.get("reason")) });
  return (
    <li className="stacked">
      <p>
        <strong>
          <On on={h.on} />
        </strong>{" "}
        {h.ended ? <Tag>{t("Ended")}</Tag> : h.due && <Tag tone="wait">{t("Is it still needed?")}</Tag>}
      </p>
      <p dir="auto">{h.reason}</p>
      <p className="muted small">
        {t("Begun by")} <By of={h.by} /> <Time at={h.at} />
        {h.confirmed && (
          <>
            {". "}
            {t("Confirmed by")} <By of={h.confirmed.by} /> <Time at={h.confirmed.at} />
          </>
        )}
        {h.ended && (
          <>
            {". "}
            {t("Ended by")} <By of={h.ended.by} /> <Time at={h.ended.at} />
          </>
        )}
      </p>
      {!h.ended && (
        <>
          <p className="muted small">
            {t("Versions kept so far:")} {h.kept}. {t("Asked again")} <Time at={h.confirm_by} />
          </p>
          <div className="actions">
            <FormButton op="holds.confirm" label={t("Still needed")} submit={t("Still needed")} input={decide}>
              <TextField name="reason" label={t("Why is it still needed?")} rows={2} required autoFocus maxLength={1000} />
            </FormButton>
            <FormButton op="holds.end" label={t("End")} submit={t("End")} input={decide}>
              <p>{t("What it kept is erased for good, unless another hold keeps it too.")}</p>
              <TextField name="reason" label={t("Why is it not needed any more?")} rows={2} required autoFocus maxLength={1000} />
            </FormButton>
          </div>
        </>
      )}
    </li>
  );
}

function BeginForm() {
  const [on, setOn] = useState("member");
  const people = useSubjects().filter((o) => o.value.startsWith("member:"));
  const channels = useAll("chat.channels", {}).data?.items ?? [];
  const places = [...usePlaces(), ...channels.map((c) => ({ value: `channel:${c.id}`, name: c.name, note: t("Channel") }))];
  return (
    <>
      <p>{t("From now on, nothing under it is lost, although someone deletes or changes it or its time is over. To everyone else it still looks deleted. Only owners hear of it.")}</p>
      <SelectField
        name="what"
        label={t("Keep")}
        defaultValue="member"
        onChange={setOn}
        options={[
          { value: "member", name: t("What someone wrote") },
          { value: "place", name: t("What is in a place") },
          { value: "link", name: t("What is in a place I cannot see") },
        ]}
      />
      {on === "member" ? (
        <SelectField name="member" label={t("Who")} options={people} />
      ) : on === "place" ? (
        <Picker name="place" label={t("Place")} options={places} required />
      ) : (
        <TextField name="place" label={t("Place")} hint={t("Its kind and identifier, such as “channel:” and what the link to it ends with.")} mono required />
      )}
      <TextField name="reason" label={t("Why")} hint={t("Only owners read it.")} rows={2} required maxLength={1000} />
      <SelectField name="days" label={t("Ask owners whether it is still needed")} options={often} defaultValue="90" />
    </>
  );
}
const beginning = (form: FormData) => {
  const member = form.get("member") && subjectFrom(String(form.get("member")));
  const on: HoldOn = member && "member" in member ? { member: member.member } : { place: String(form.get("place")).trim() };
  return { on, reason: String(form.get("reason")), days: Number(form.get("days")) };
};

export function Holds() {
  const read = useRead("holds.list", {});
  return (
    <Page
      title={t("Legal holds")}
      actions={
        read.data && (
          <FormButton op="holds.begin" input={beginning}>
            <BeginForm />
          </FormButton>
        )
      }
    >
      <Section title={t("What is kept")}>
        <Loaded
          read={read}
          empty={(r) =>
            r.holds.length === 0 && (
              <Notice title={t("There is no legal hold")}>
                <p>{t("A legal hold keeps what someone wrote, or what is in a place, although it is deleted or its time is over. An export of the organization with private conversations has what was kept.")}</p>
              </Notice>
            )
          }
        >
          {(r) => (
            <ul className="plain-list" aria-label={t("Legal holds")}>
              {r.holds.map((h) => (
                <OneHold key={h.id} hold={h} />
              ))}
            </ul>
          )}
        </Loaded>
      </Section>
    </Page>
  );
}
