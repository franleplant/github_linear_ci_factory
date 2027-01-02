// Changes of one maker that someone wants to take back together, for one reason. That is one decision, unless whoever
// is asked leaves some of them out, which then wait by themselves.
import { useState } from "react";
import { type Refused, useStart } from "../../api/client";
import type { Need, Ops } from "../../api/ops.gen";
import { fromServer, plural, rich, t } from "../../text";
import { By, Reference, Said, StatusMark, TextField, toast } from "../../ui";

type Which = Ops["pulls.approve"]["input"];

/** Two that are on the same lines go together: the earlier change cannot be taken back while the later one stays. */
function without(all: Need[], out: Set<string>, need: Need, leave: boolean): Set<string> {
  const next = new Set(out);
  const walk = (n: Need | undefined) => {
    if (!n || next.has(n.about) === leave) return;
    if (leave) next.add(n.about);
    else next.delete(n.about);
    const along = leave ? all.filter((o) => o.alike?.after?.includes(n.about)) : all.filter((o) => n.alike?.after?.includes(o.about));
    along.forEach(walk);
  };
  walk(need);
  return next;
}

export function TakenBack(p: { each: Need[] }) {
  const start = useStart();
  const [out, setOut] = useState<Set<string>>(new Set());
  const [keeps, setKeeps] = useState(false);
  const [why, setWhy] = useState("");
  const [busy, setBusy] = useState(false);
  const [problems, setProblems] = useState<Record<string, string>>({});
  const [first] = p.each;
  const chosen = p.each.filter((n) => !out.has(n.about));
  const n = chosen.length;
  if (!first) return null;
  const give = async (keep: boolean) => {
    if (busy || n === 0 || (keep && !why.trim())) return;
    setBusy(true);
    setProblems({});
    let failed = 0;
    for (const need of chosen) {
      const { pull, head } = need.actions[0]?.input as Which;
      try {
        if (keep) await start("pulls.request_changes", { pull, head, text: why.trim() });
        else await start("pulls.approve", { pull, head });
      } catch (e) {
        failed++;
        setProblems((x) => ({ ...x, [need.about]: fromServer((e as Refused).refusal.message) }));
      }
    }
    setBusy(false);
    if (failed > 0) toast({ text: plural(failed, { one: "{n} answer was not taken. Beside it stands why.", other: "{n} answers were not taken. Beside each stands why." }), problem: true });
    else toast({ text: keep ? plural(n, { one: "Said for {n} change why it should stay", other: "Said for {n} changes why they should stay" }) : plural(n, { one: "{n} approved", other: "{n} approved" }) });
  };
  return (
    <div className="back-all">
      {first.said && (
        <blockquote className="home-said">
          {first.said_by && <By of={{ ...first.said_by, run: null }} />}
          <Said text={first.said} />
        </blockquote>
      )}
      <fieldset>
        <legend className="unseen">{t("Which of them")}</legend>
        {p.each.map((need) => (
          <div key={need.about} className="back-one">
            <input
              type="checkbox"
              id={`back-${need.about}`}
              checked={!out.has(need.about)}
              onChange={(e) => setOut(without(p.each, out, need, !e.target.checked))}
            />
            <label htmlFor={`back-${need.about}`} className="unseen">
              {need.title}
            </label>
            <Reference subject={need.about} title={need.title} plain />
            {(need.alike?.after ?? []).map((a) => (
              <span key={a} className="back-with muted small">
                {rich("Only together with {other}", { other: <bdi key="o">{p.each.find((n) => n.about === a)?.title ?? a}</bdi> })}
              </span>
            ))}
            {problems[need.about] && (
              <p role="alert">
                <StatusMark mark="failed" tone="bad">
                  {problems[need.about]}
                </StatusMark>
              </p>
            )}
          </div>
        ))}
      </fieldset>
      {keeps && <TextField name="keep" label={t("Why they should stay")} rows={3} maxLength={2000} autoFocus required onChange={setWhy} />}
      <div className="home-do">
        {keeps ? (
          <>
            <button type="button" className="button primary" aria-disabled={busy || n === 0 || !why.trim()} aria-busy={busy} onClick={() => void give(true)}>
              {plural(n, { one: "Ask to keep {n}", other: "Ask to keep {n}" })}
            </button>
            <button type="button" className="button" onClick={() => setKeeps(false)}>
              {t("Cancel")}
            </button>
          </>
        ) : (
          <>
            <button type="button" className="button primary" aria-disabled={busy || n === 0} aria-busy={busy} onClick={() => void give(false)}>
              {plural(n, { one: "Approve {n}", other: "Approve {n}" })}
            </button>
            <button type="button" className="button" aria-disabled={busy || n === 0} onClick={() => n > 0 && setKeeps(true)}>
              {t("Ask to keep them")}
            </button>
          </>
        )}
      </div>
    </div>
  );
}
