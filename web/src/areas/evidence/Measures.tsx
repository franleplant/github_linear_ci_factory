import { Link } from "react-router";
import type { Measurement } from "../../api/ops.gen";
import { number, plural, t } from "../../text";
import { StatusMark } from "../../ui";
import { measured, named } from "./words";

/** What the repeats say, in one sentence (EV-17). */
function verdict(m: Measurement): string {
  const by = m.percent == null ? "" : number(Math.abs(m.percent) / 100, { style: "percent", maximumFractionDigits: 0 });
  const lower = (m.percent ?? 0) < 0;
  switch (m.difference) {
    case "better":
      return lower ? t("{by} lower. That is better, and more than repeats differ.", { by }) : t("{by} higher. That is better, and more than repeats differ.", { by });
    case "worse":
      return lower ? t("{by} lower. That is worse, and more than repeats differ.", { by }) : t("{by} higher. That is worse, and more than repeats differ.", { by });
    case "within_variation":
      return t("No difference that is larger than the one between repeats.");
    default:
      return m.before ? t("Too few repeats to say whether it differs.") : t("Nothing was measured before the change.");
  }
}
const marks = { better: ["done", "good"], worse: ["warn", "wait"], within_variation: ["empty", undefined], unknown: ["dashed", undefined] } as const;
const words = { better: t("Better"), worse: t("Worse"), within_variation: t("Same"), unknown: t("Not known") };

function Strip(p: { name: string; all: number[]; middle: number; unit: string; at: (v: number) => number; now?: boolean }) {
  const [low, high] = [Math.min(...p.all), Math.max(...p.all)];
  return (
    <div className="strip" data-now={p.now}>
      <span className="muted small">{p.name}</span>
      <div className="strip-line">
        <i className="range" style={{ insetInlineStart: `${p.at(low)}%`, inlineSize: `${p.at(high) - p.at(low)}%` }} />
        {p.all.map((v, i) => (
          <i key={i} className="repeat" title={measured(v, p.unit)} style={{ insetInlineStart: `${p.at(v)}%` }} />
        ))}
        <i className="middle" style={{ insetInlineStart: `${p.at(p.middle)}%` }} />
      </div>
      <span className="tabular small">{measured(p.middle, p.unit)}</span>
    </div>
  );
}

/** Every repeat of a measurement on one scale, before and after. The tick is the middle one. */
export function Measure(p: { of: Measurement; /** On the page of the result itself, where nothing is compared. */ alone?: boolean }) {
  const m = p.of;
  const all = [...m.samples, ...m.base];
  const [low, high] = [Math.min(...all), Math.max(...all)];
  const room = (high - low || Math.abs(high) || 1) * 0.08;
  const at = (v: number) => (100 * (v - low + room)) / (high - low + 2 * room);
  const [mark, tone] = marks[m.difference];
  const { tool, name } = named(m.check);
  return (
    <div className="measure">
      <header>
        <h3>
          {p.alone ? (
            <span dir="auto">{m.name}</span>
          ) : (
            <Link to={`/evidence/e/${m.evidence}`} dir="auto">
              {name}, {m.name}
            </Link>
          )}
        </h3>
        {!p.alone && (
          <>
            <StatusMark mark={mark} {...(tone ? { tone } : {})}>
              {words[m.difference]}
            </StatusMark>
            <bdi className="muted small">{tool}</bdi>
          </>
        )}
      </header>
      {!p.alone && <p>{verdict(m)}</p>}
      <div className="strips">
        {m.before && <Strip name={t("Before")} all={m.base} middle={m.before.middle} unit={m.unit} at={at} />}
        <Strip name={m.before ? t("After") : t("Now")} all={m.samples} middle={m.after.middle} unit={m.unit} at={at} now />
      </div>
      <details className="fold">
        <summary>{plural(all.length, { one: "{n} repeat", other: "All {n} repeats" })}</summary>
        <table className="numbers">
          <thead>
            <tr>
              <th scope="col">{t("Repeat")}</th>
              {m.before && <th scope="col">{t("Before")}</th>}
              <th scope="col">{m.before ? t("After") : t("Now")}</th>
            </tr>
          </thead>
          <tbody>
            {Array.from({ length: Math.max(m.samples.length, m.base.length) }, (_, i) => (
              <tr key={i}>
                <th scope="row">{i + 1}</th>
                {m.before && <td>{m.base[i] !== undefined && measured(m.base[i], m.unit)}</td>}
                <td>{m.samples[i] !== undefined && measured(m.samples[i], m.unit)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </details>
    </div>
  );
}
