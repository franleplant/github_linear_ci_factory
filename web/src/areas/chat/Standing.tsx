// Questions that a person has settled in advance, within limits (NAV-14).
import { type ReactNode, useState } from "react";
import { Link } from "react-router";
import { titleOf, useRead } from "../../api/client";
import type { DecisionOut, DecisionWould, Ops, StandingOffer, StandingOut } from "../../api/ops.gen";
import { fromServer, plural, rich, shortDate, t } from "../../text";
import { Facts, FormButton, Loaded, Notice, Reference, StatusMark, TextField, Time } from "../../ui";

const title = (operation: string): string => titleOf(operation as keyof Ops);
const FEW = 5;

/** What choosing an option would do, as Plumbline found by trying it. */
export function WouldDo(p: { would: DecisionWould }) {
  const [all, setAll] = useState(false);
  const { operation, touches } = p.would;
  if (!touches)
    return <span className="muted small">{t("{action}: whoever asks may not do this now, so what it would touch is not known.", { action: title(operation) })}</span>;
  const there = touches.filter((x) => !x.is_new);
  const made = touches.length - there.length;
  const shown = all ? there : there.slice(0, FEW);
  return (
    <span className="decision-would small">
      <span className="muted">{title(operation)}</span>
      {shown.map((x) => (
        <Reference key={x.about} subject={x.about} />
      ))}
      {made > 0 && <span className="muted">{plural(made, { one: "{n} new", other: "{n} new" })}</span>}
      {shown.length < there.length && (
        <button type="button" className="link" onClick={() => setAll(true)}>
          {plural(there.length - shown.length, { one: "{n} more", other: "{n} more" })}
        </button>
      )}
    </span>
  );
}

const day = (at: number): string => new Date(at).toISOString().slice(0, 10);

function Limits(p: { of: { place_names: string[]; most: number; until: number } }) {
  return (
    <>
      <Facts facts={[[t("Where"), <Places key="p" of={p.of.place_names} />]]} />
      <TextField name="most" label={t("At most, for each run")} hint={t("How many things it may change or make. More than that goes to a person.")} type="number" defaultValue={String(p.of.most)} required />
      <TextField name="until" label={t("Until")} type="date" defaultValue={day(p.of.until)} required />
    </>
  );
}
function Places(p: { of: string[] }) {
  return (
    <span className="decision-would">
      {p.of.map((x) => (
        <bdi key={x}>{fromServer(x)}</bdi>
      ))}
    </span>
  );
}
const limits = (form: FormData) => ({ most: Number(form.get("most")), until: new Date(`${form.get("until")}T23:59:59`).getTime(), reason: String(form.get("reason")) });

/** After several like answers: settle the next ones in advance. */
export function OfferStanding(p: { offer: StandingOffer }) {
  const { operation, places, times } = p.offer;
  return (
    <div className="offer-standing">
      <p>{rich("You said yes to this {times} times in a row: {action}.", { times, action: <strong key="a">{title(operation)}</strong> })}</p>
      <FormButton op="decisions.set_standing" label={t("Say yes from now on")} editing={undefined} input={(form) => ({ operation, places, ...limits(form) })}>
        <p>{rich("{action} is then done without asking anyone, within these limits. Each time is recorded, and you can end it whenever you like.", { action: <strong key="a">{title(operation)}</strong> })}</p>
        <Limits of={p.offer} />
        <TextField name="reason" label={t("Why")} hint={t("For whoever wonders later that nobody was asked.")} rows={2} required autoFocus />
      </FormButton>
    </div>
  );
}

/** Whose answer settled it, where nobody was asked. */
export function SettledBy(p: { out: DecisionOut }) {
  const { settled_by: by, decision: d } = p.out;
  if (!by || !d.closed_at) return null;
  return (
    <>
      {rich("Settled in advance by {who}, {time}", { who: <bdi key="w">{by.name}</bdi>, time: <Time key="t" at={d.closed_at} /> })}
      {" · "}
      <Link to="/chat/decisions?view=standing">{t("Standing answers")}</Link>
    </>
  );
}

function One(p: { of: StandingOut }) {
  const x = p.of;
  const { id, operation, places } = x;
  return (
    <li className="standing-answer">
      <header>
        <h2>{title(operation)}</h2>
        {x.over && <StatusMark mark="crossed">{t("Its time is over")}</StatusMark>}
      </header>
      <Facts
        facts={[
          [t("Where"), <Places key="p" of={x.place_names} />],
          [t("At most, for each run"), plural(x.most, { one: "{n} thing", other: "{n} things" })],
          [t("Until"), shortDate(x.until)],
          [t("Whose answer"), <bdi key="w">{x.set_by_member.name}</bdi>],
          ...(x.reason ? [[t("Why"), <bdi key="y">{x.reason}</bdi>] as [string, ReactNode]] : []),
          [
            t("Used"),
            x.last ? (
              <span key="u">
                <Link to={`/chat/decisions?view=closed&standing=${id}`}>{plural(x.times, { one: "{n} time", other: "{n} times" })}</Link>, {rich("last {time}", { time: <Time key="t" at={x.last} /> })}
              </span>
            ) : (
              t("Not yet")
            ),
          ],
        ]}
      />
      {x.can_change && (
        <span className="actions">
          <FormButton op="decisions.set_standing" label={t("Change")} submit={t("Change")} editing={`rule:standing_answer:${id}`} input={(form) => ({ id, operation, places, ...limits(form) })}>
            <Limits of={x} />
            <TextField name="reason" label={t("Why")} rows={2} required />
          </FormButton>
          <FormButton op="decisions.end_standing" label={t("End it")} submit={t("End it")} input={(form) => ({ id, reason: String(form.get("reason")) })}>
            <p>{t("People are asked again from now on.")}</p>
            <TextField name="reason" label={t("Why")} rows={2} required autoFocus />
          </FormButton>
        </span>
      )}
    </li>
  );
}

export function StandingAnswers() {
  const read = useRead("decisions.standing", {});
  return (
    <Loaded
      read={read}
      empty={(all) =>
        all.length === 0 && (
          <Notice title={t("Every question goes to a person")}>
            <p>{t("After you say yes to the same kind of question three times, you can settle the next ones in advance.")}</p>
          </Notice>
        )
      }
    >
      {(all) => (
        <ul className="excerpts">
          {all.map((x) => (
            <One key={x.id} of={x} />
          ))}
        </ul>
      )}
    </Loaded>
  );
}
