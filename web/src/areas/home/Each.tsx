// Many questions of one kind, such as the refunds that a workflow asks about, one below the other. Each has an
// answer of its own. They are chosen first and given together, so that until then any can still be changed.
import { useEffect, useMemo, useRef, useState } from "react";
import { Link } from "react-router";
import { type Refused, useStart } from "../../api/client";
import type { Need, Ops } from "../../api/ops.gen";
import { fromServer, plural, rich, t } from "../../text";
import { By, Day, Reference, Said, SeenEnd, StatusMark, toast, useCommand } from "../../ui";
import { type Item, type Unlike, unlike } from "./alike";

/** What they are about: a ticket, or whatever else the run that asks was started for. */
const subject = (n: Need): string | undefined => n.for?.ticket ?? n.for?.case ?? undefined;
const page = (n: Need): string => `/chat/d/${n.about.slice("decision:".length)}`;

function Key(p: { n: number; name: string; run: () => void }) {
  useCommand({ id: `choose:${p.n}`, name: t("Choose: {option}", { option: p.name }), keys: String(p.n), run: p.run });
  return null;
}

function One(p: { need: Need; /** The question is the same for all, and stands above them. */ same: boolean; /** The day that all of them are due stands above them too. */ due: string | undefined; why: Unlike | undefined; chosen: number | undefined; problem: string | undefined; onChoose: (option: number) => void; onSeen: () => void }) {
  const { need, why } = p;
  const of = subject(need);
  const [first = "", ...rest] = (need.said ?? "").trim().split(/\n\s*\n/);
  return (
    <article className="each-one" data-each={need.about} aria-label={need.title ?? undefined}>
      <div className="each-what">
        <h3>{p.same && of ? <Reference subject={of} plain /> : <bdi>{need.title}</bdi>}</h3>
        {!p.same && of && (
          <p className="small">
            <Reference subject={of} plain />
          </p>
        )}
        {why && (
          <StatusMark mark="warn" tone="wait">
            {why === "nothing_found" ? t("Nothing was found out for this one") : rich("Far more than the others: {amount}", { amount: <bdi key="a">{why.amount}</bdi> })}
          </StatusMark>
        )}
        {first && <Said text={first} />}
        {rest.length > 0 && (
          <details>
            <summary className="muted small">{t("Read all of it")}</summary>
            <Said text={rest.join("\n\n")} />
          </details>
        )}
        <SeenEnd onSeen={p.onSeen} />
      </div>
      <div className="each-answer">
        <fieldset aria-label={t("Answer")}>
          {need.actions.map((a, i) => (
            <label key={a.label}>
              <input type="radio" name={`each-${need.about}`} checked={p.chosen === i} onChange={() => p.onChoose(i)} />
              <bdi>{a.label}</bdi>
            </label>
          ))}
        </fieldset>
        <p className="small muted each-more">
          {need.due && need.due !== p.due && (
            <span>
              {t("Due")} <Day day={need.due} />
            </span>
          )}
          <Link to={page(need)}>{t("Ask back or hand over")}</Link>
        </p>
      </div>
      {p.problem && (
        <p role="alert">
          <StatusMark mark="failed" tone="bad">
            {p.problem}
          </StatusMark>
        </p>
      )}
    </article>
  );
}

/** What was chosen and not given yet, and what was read, for whoever goes back to the list in between. */
const begun = new Map<string, { chosen: Record<string, number>; seen: string[] }>();

export function Each(p: { item: Item & { each: Need[] } }) {
  const start = useStart();
  const box = useRef<HTMLDivElement>(null);
  const odd = useMemo(() => unlike(p.item.each), [p.item.each]);
  // What needs a look of its own comes first. The others keep their order, whatever is chosen.
  const all = [...p.item.each].sort((a, b) => Number(odd.has(b.about)) - Number(odd.has(a.about)));
  const [chosen, setChosen] = useState(begun.get(p.item.about)?.chosen ?? {});
  const [seen, setSeen] = useState(begun.get(p.item.about)?.seen ?? []);
  useEffect(() => void begun.set(p.item.about, { chosen, seen }), [p.item.about, chosen, seen]);
  const [problems, setProblems] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);
  const [first] = all;
  if (!first) return null;
  const options = first.actions;
  const label = (i: number) => options[i]?.label ?? "";
  const same = all.every((n) => n.title === first.title);
  const ready = all.filter((n) => chosen[n.about] !== undefined);
  // Nothing is answered with the others that was not on screen to its end, or that is unlike them.
  const rest = all.filter((n) => chosen[n.about] === undefined && !odd.has(n.about) && seen.includes(n.about));
  const by = first.said_by;
  const found = by && all.every((n) => !n.said || n.said_by?.member === by.member) ? by : undefined;

  /** With the keyboard: answers the one that has the focus, or the first without an answer, and goes on to the next. */
  const press = (option: number) => {
    const at = document.activeElement?.closest<HTMLElement>("[data-each]")?.dataset.each;
    const here = all.find((n) => n.about === at) ?? all.find((n) => chosen[n.about] === undefined);
    if (!here || busy) return;
    setChosen((c) => ({ ...c, [here.about]: option }));
    const after = all.slice(all.indexOf(here) + 1);
    const next = after.find((n) => chosen[n.about] === undefined);
    const card = next && box.current?.querySelector<HTMLElement>(`[data-each="${next.about}"]`);
    card?.querySelector("input")?.focus({ preventScroll: true });
    card?.scrollIntoView({ block: "center" });
  };
  const give = async () => {
    if (busy || ready.length === 0) return;
    setBusy(true);
    setProblems({});
    const given = new Map<string, number>();
    let failed = 0;
    for (const n of ready) {
      const option = chosen[n.about] ?? 0;
      try {
        await start("decisions.answer", n.actions[option]?.input as Ops["decisions.answer"]["input"]);
        given.set(label(option), (given.get(label(option)) ?? 0) + 1);
      } catch (e) {
        failed++;
        setProblems((x) => ({ ...x, [n.about]: fromServer((e as Refused).refusal.message) }));
      }
    }
    setBusy(false);
    if (failed > 0) toast({ text: plural(failed, { one: "{n} answer was not taken. Beside the question stands why.", other: "{n} answers were not taken. Beside each question stands why." }), problem: true });
    else toast({ text: t("Answered: {option}", { option: [...given].map(([name, n]) => `${n} × ${name}`).join(", ") }) });
  };
  return (
    <div className="each" ref={box}>
      {options.slice(0, 9).map((o, i) => (
        <Key key={o.label} n={i + 1} name={o.label ?? ""} run={() => press(i)} />
      ))}
      {options.some((o) => o.then) && (
        <dl className="each-options small">
          {options.map((o) => (
            <div key={o.label}>
              <dt dir="auto">{o.label}</dt>
              <dd className="muted" dir="auto">
                {o.then}
              </dd>
            </div>
          ))}
        </dl>
      )}
      {found && <p className="muted small">{rich("{who} found out what stands below each.", { who: <By key="w" of={{ ...found, run: null }} /> })}</p>}
      {all.map((n) => (
        <One
          key={n.about}
          need={n}
          same={same}
          due={all.every((n) => n.due === first.due) ? (first.due ?? undefined) : undefined}
          why={odd.get(n.about)}
          chosen={chosen[n.about]}
          problem={problems[n.about]}
          onChoose={(option) => !busy && setChosen((c) => ({ ...c, [n.about]: option }))}
          onSeen={() => setSeen((s) => (s.includes(n.about) ? s : [...s, n.about]))}
        />
      ))}
      <div role="region" className="bulk each-bar" data-ready={ready.length > 0} aria-label={t("All of these")}>
        <strong role="status">{t("{n} of {all} chosen", { n: ready.length, all: all.length })}</strong>
        {rest.length > 1 && !busy && (
          <button type="button" className="button" onClick={() => setChosen((c) => ({ ...c, ...Object.fromEntries(rest.map((n) => [n.about, 0])) }))}>
            <span>{rich("{option} for the {n} seen", { option: <bdi key="o">{label(0)}</bdi>, n: rest.length })}</span>
          </button>
        )}
        {ready.length > 0 && (
          <button type="button" className="button primary" aria-disabled={busy} aria-busy={busy} onClick={() => void give()}>
            {plural(ready.length, { one: "Give {n} answer", other: "Give {n} answers" })}
          </button>
        )}
      </div>
    </div>
  );
}
