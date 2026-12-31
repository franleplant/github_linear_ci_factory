// Work that an agent says is done: what is left all the same, what it made, and the way to what it did.
import { Link } from "react-router";
import type { Need } from "../../api/ops.gen";
import { t } from "../../text";
import { Act, Reference, Said, useNames } from "../../ui";
import { ChangedSince } from "../chat/Decision";
import { SendBack } from "../tickets/Give";
import type { Unlike } from "./alike";

/** What there is to look at. */
export function ToLookAt(p: { need: Need; /** Who did it, where nothing else says so. */ who?: boolean; /** What it says above already. */ said?: Unlike | undefined }) {
  const { handed_in: h, said_by: by } = p.need;
  const name = useNames();
  if (!h) return null;
  return (
    <>
      {h.changed && h.changed.length > 0 && (
        <div>
          {p.said !== "changed" && <p className="muted small">{t("An answer behind it was changed since")}</p>}
          <ChangedSince all={h.changed} />
        </div>
      )}
      {h.left.length > 0 && (
        <div>
          <p className="muted small">{t("Still to do, as it says itself")}</p>
          <ul className="plain">
            {h.left.map((x) => (
              <li key={x}>
                <Said text={x} />
              </li>
            ))}
          </ul>
        </div>
      )}
      {h.assumed && h.assumed.length > 0 && (
        <div>
          {p.said !== "guessed" && <p className="muted small">{t("It took this for granted")}</p>}
          <ul className="plain">
            {h.assumed.map((x) => (
              <li key={x}>
                <Said text={x} />
              </li>
            ))}
          </ul>
        </div>
      )}
      {h.made.length > 0 && (
        <ul className="plain">
          {h.made.map((m) => (
            <li key={m}>
              <Reference subject={m} plain whenNear />
            </li>
          ))}
        </ul>
      )}
      {h.asked && (
        <div className="muted small">
          <p>{t("What was missing before")}</p>
          <Said text={h.asked} />
        </div>
      )}
      {by?.run && (
        <p className="muted small">
          {p.who && <bdi>{name(by.member)}</bdi>} <Link to={`/agents/run/${by.run}`}>{h.evidence ? t("What it did, with evidence") : t("What it did")}</Link>
        </p>
      )}
    </>
  );
}

/** Beside one by itself. Where there are many, those that stand out say why. */
export const FirstOne = (p: { need: Need }) => (p.need.handed_in?.first ? <p className="muted small">{t("Its agent is new: none of its tickets was finished before")}</p> : null);

/** One by itself. Many are looked through together, in `Each`. */
export function DoneNeed(p: { need: Need }) {
  const ticket = p.need.about.slice("ticket:".length);
  return (
    <div className="home-do">
      <Act op="tickets.finish" input={{ ticket }} label={t("Finish")} primary />
      <SendBack ticket={ticket} agent={p.need.said_by?.member ?? ""} />
    </div>
  );
}
