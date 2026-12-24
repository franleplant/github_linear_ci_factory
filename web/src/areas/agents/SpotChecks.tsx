// Spot checks (FAC-33): work that nobody looked at, picked at random for a person to look at afterwards.
import { useState } from "react";
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { SpotCheckCounts, SpotCheckOut, SpotCheckPolicy, WorkRisk } from "../../api/ops.gen";
import { number, plural, t } from "../../text";
import { Act, By, FormButton, Loaded, Notice, Row, Rows, Section, SelectField, StatusMark, TextField, Time, Who, useKind, useGlance, usePlaces } from "../../ui";
import { AreaPage } from "./AreaPage";
import { CorrectForGood } from "./Corrections";

const risks: Record<WorkRisk, string> = { low: t("Low risk"), medium: t("Medium risk"), high: t("High risk") };

/** How much was looked at, out of how much, and what that says. */
export function CheckCounts(p: { of: SpotCheckCounts }) {
  const n = p.of;
  if (n.unseen === 0) return <p className="muted">{t("No work has ended without a person having looked at it since shares were set.")}</p>;
  return (
    <p>
      {plural(n.unseen, { one: "{n} piece of work ended without a person having looked at it.", other: "{n} pieces of work ended without a person having looked at them." })}{" "}
      {n.looked === 0 ? t("{picked} picked, none looked at yet.", { picked: n.picked }) : t("{picked} picked, {looked} looked at, {accepted} of those would have been accepted.", { picked: n.picked, looked: n.looked, accepted: n.accepted })}{" "}
      {n.cut && t("Only the latest are counted.")}{" "}
      {n.too_few && n.looked > 0 && <span className="muted">{t("Too few were looked at to say anything about the rest.")}</span>}
    </p>
  );
}

function CheckRow(p: { of: SpotCheckOut }) {
  const x = p.of;
  const { kind, id } = useKind(x.subject);
  const name = useGlance(x.subject).data?.title;
  return (
    <Row
      to={kind?.to(id) ?? "/agents/checks"}
      title={name ? `${kind?.name ?? ""} ${id}: ${name}` : id}
      meta={
        <>
          {x.agents.map((a) => (
            <Who key={a} id={a} />
          ))}{" "}
          · {risks[x.risk]} · <Time at={x.at} />
        </>
      }
      status={
        x.seen ? (
          x.seen.accept ? <StatusMark mark="done" tone="good">{t("Would have been accepted")}</StatusMark> : <StatusMark mark="failed" tone="bad">{t("Would not have been accepted")}</StatusMark>
        ) : x.may ? (
          <StatusMark mark="half" tone="wait">{t("You can look")}</StatusMark>
        ) : (
          <StatusMark mark="empty">{t("Nobody has looked")}</StatusMark>
        )
      }
    />
  );
}

/** On the page of the work: whether you would have accepted it, and what can follow. */
export function SpotCheck(p: { subject: string }) {
  const x = useRead("spotchecks.list", { subject: p.subject }).data?.items[0];
  if (x?.seen)
    return (
      <Notice title={x.seen.accept ? t("Looked at afterwards, and it would have been accepted") : t("Looked at afterwards, and it would not have been accepted")}>
        {x.seen.why && <p dir="auto">{x.seen.why}</p>}
        <p className="small muted">
          <By of={x.seen.by} /> <Time at={x.seen.at} /> {x.seen.took_part && t("They took part in it. Nobody else could look.")}
        </p>
        {!x.seen.accept && <CorrectForGood about={p.subject} />}
      </Notice>
    );
  if (!x) return null;
  const which = { subject: x.subject, version: x.version };
  return (
    <Notice title={t("No person looked at this before it was done")}>
      <p>{x.may ? t("It was picked at random for a spot check. Read what was asked, what was done and the evidence. Would you have accepted it?") : t("It was picked at random for a spot check. Someone who took no part in it looks at it.")}</p>
      {x.took_part && <p>{t("You took part in it. You are asked because nobody else can look, and the result says so.")}</p>}
      {x.may && (
        <div className="actions">
          <Act op="spotchecks.look" input={{ ...which, accept: true }} label={t("I would have")} primary />
          <FormButton op="spotchecks.look" label={t("I would not have")} submit={t("Save")} input={(form) => ({ ...which, accept: false, why: String(form.get("why")) })}>
            <TextField name="why" label={t("Why not?")} rows={3} required autoFocus />
          </FormButton>
        </div>
      )}
    </Notice>
  );
}

function PolicyForm(p: { of?: SpotCheckPolicy; places: { value: string; name: string }[]; first?: boolean }) {
  const s = p.of?.shares ?? { low: 5, medium: 20, high: 100 };
  const share = (form: FormData, name: string) => Number(form.get(name));
  return (
    <FormButton
      op="spotchecks.set_policy"
      primary={p.first ?? false}
      label={p.of ? t("Change") : t("Set shares")}
      submit={t("Save")}
      editing={p.of && `rule:spot_checks:${p.of.place}`}
      input={(form) => ({ place: p.of?.place ?? String(form.get("place")), shares: { low: share(form, "low"), medium: share(form, "medium"), high: share(form, "high") }, reason: String(form.get("reason")) })}
    >
      {!p.of && <SelectField name="place" label={t("Where")} options={p.places} />}
      {(["low", "medium", "high"] as const).map((r) => (
        <TextField key={r} name={r} type="number" min={0} max={100} label={t("{risk}, percent", { risk: risks[r] })} required defaultValue={String(s[r])} />
      ))}
      <TextField name="reason" label={t("Why")} rows={2} required />
    </FormButton>
  );
}

export function SpotChecks() {
  const [opened, setOpened] = useState(false);
  const read = useRead("spotchecks.list", {});
  const done = useRead("spotchecks.list", { which: "done" }, opened);
  const set = useRead("spotchecks.policies", {}).data?.items;
  const policies = set ?? [];
  const places = [{ value: "org", name: t("Everywhere") }, ...usePlaces()];
  const name = (place: string) => places.find((x) => x.value === place)?.name ?? place;
  const free = places.filter((x) => !policies.some((o) => o.place === x.value));
  // Without a share nothing is counted either, so there is nothing true to say about the work.
  if (set?.length === 0)
    return (
      <AreaPage at="/agents/checks">
        <Notice title={t("Nobody is asked to look yet")}>
          <p>{t("Agents finish work that no person has seen. Say how much of it should be picked, and Plumbline asks someone who took no part in it whether they would have accepted it. So you learn how good the rest is without reading all of it.")}</p>
          <p className="muted">{t("It covers changes that merged and tickets that agents closed. The server picks at random once the work has ended, so no agent can know it before.")}</p>
          <PolicyForm places={places} first />
        </Notice>
      </AreaPage>
    );
  return (
    <AreaPage at="/agents/checks">
      <Loaded read={read}>
        {(x) => (
          <Section title={t("Work that nobody looked at")}>
            <CheckCounts of={x.counts} />
            {x.items.length === 0 ? (
              <p className="muted">{t("Nothing waits for a look.")}</p>
            ) : (
              <Rows label={t("To look at")}>
                {x.items.map((c) => (
                  <CheckRow key={`${c.subject} ${c.version}`} of={c} />
                ))}
              </Rows>
            )}
            {x.counts.looked > 0 && (
              <details onToggle={(e) => setOpened(e.currentTarget.open)}>
                <summary>{t("{n} looked at", { n: number(x.counts.looked) })}</summary>
                <Loaded read={done}>
                  {(all) => (
                    <Rows label={t("Looked at")}>
                      {all.items.map((c) => (
                        <CheckRow key={`${c.subject} ${c.version}`} of={c} />
                      ))}
                    </Rows>
                  )}
                </Loaded>
              </details>
            )}
          </Section>
        )}
      </Loaded>
      <Section title={t("How much is picked")} actions={<PolicyForm places={free} />}>
        <p className="muted">{t("Changes that merged and tickets that agents closed. The server picks at random once the work has ended, so no agent can know it before.")}</p>
        <ul className="plain">
          {policies.map((o) => (
            <li key={`${o.place} ${o.version}`}>
              <Link to={`/agents/rule/${encodeURIComponent(`spot_checks:${o.place}`)}`}>
                <bdi>{name(o.place)}</bdi>
              </Link>{" "}
              {t("{low} percent with a low risk, {medium} percent with a medium risk, {high} percent with a high risk", { low: o.shares.low, medium: o.shares.medium, high: o.shares.high })} <PolicyForm of={o} places={places} />
            </li>
          ))}
        </ul>
      </Section>
    </AreaPage>
  );
}
