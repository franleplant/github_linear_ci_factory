// Many questions of one kind, such as the refunds that a workflow asks about, one below the other. Each has an
// answer of its own, and so has each ticket that an agent says is done. They are chosen first and given together, so that until then any can still be changed.
import { useEffect, useMemo, useRef, useState } from "react";
import { Link } from "react-router";
import { type Refused, useStart } from "../../api/client";
import type { Need, NeedAction, OpName } from "../../api/ops.gen";
import { fromServer, plural, rich, t } from "../../text";
import { By, Day, InBrief, Reference, SeenEnd, StatusMark, TextField, toast, useCommand } from "../../ui";
import { ToLookAt } from "./Done";
import { type Item, type Unlike, unlike } from "./alike";

/** The second choice for work that is said to be done. */
const BACK = 1;
/** What they are about: a ticket, or whatever else the run that asks was started for. */
const subject = (n: Need): string | undefined => n.for?.ticket ?? n.for?.case ?? undefined;
/** The same ticket can come back with other work, and what was chosen for that before does not count. */
const key = (n: Need): string => (n.handed_in ? `${n.about} ${n.since}` : n.about);
const page = (n: Need): string => `/chat/d/${n.about.slice("decision:".length)}`;

function Key(p: { n: number; name: string; run: () => void }) {
  useCommand({ id: `choose:${p.n}`, name: t("Choose: {option}", { option: p.name }), keys: String(p.n), run: p.run });
  return null;
}

function One(p: { need: Need; /** The options are its own, so what each means stands beside it. */ own: boolean; /** The question is the same for all, and stands above them. */ same: boolean; /** The day that all of them are due stands above them too. */ due: string | undefined; why: Unlike | undefined; chosen: number | undefined; problem: string | undefined; /** What is missing, for work that is sent back. */ words: string; onWords: (words: string) => void; /** Who did it, where that is not the same for all. */ who: boolean; onChoose: (option: number) => void; onSeen: () => void }) {
  const { need, why } = p;
  const of = subject(need);
  return (
    <article className="each-one" data-own={p.own} data-each={key(need)} aria-label={need.title ?? undefined}>
      <div className="each-what">
        <h3>{need.handed_in || need.alike?.key === "left_over" ? <Reference subject={need.about} title={need.title} plain /> : p.same && of ? <Reference subject={of} plain /> : <bdi>{need.title}</bdi>}</h3>
        {!p.same && of && (
          <p className="small">
            <Reference subject={of} plain />
          </p>
        )}
        {why && (
          <StatusMark mark="warn" tone="wait">
            {why === "changed" ? t("An answer behind it was changed since") : why === "left" ? t("Something is left") : why === "guessed" ? t("It rests on a guess") : why === "says_nothing" ? t("It did not say what it did") : why === "shows_nothing" ? t("It made nothing to look at, unlike most") : why === "first" ? t("Its agent is new: none of its tickets was finished before") : why === "nothing_found" ? t("Nothing was found out for this one") : rich("Far more than the others: {amount}", { amount: <bdi key="a">{why.amount}</bdi> })}
          </StatusMark>
        )}
        {need.alike?.key === "left_over" && <p>{fromServer(need.what)}</p>}
        {need.said && <InBrief text={need.said} />}
        <ToLookAt need={need} who={p.who} said={why} />
        <SeenEnd onSeen={p.onSeen} />
      </div>
      <div className="each-answer">
        <fieldset aria-label={t("Answer")}>
          {need.actions.map((a, i) => {
            // What closing and keeping mean is the same for all, and stands above them.
            const says = need.alike?.key === "left_over" && a.op !== "pulls.edit" ? undefined : a.then;
            return (
            <label key={a.label}>
              <input type="radio" name={`each-${need.about}`} checked={p.chosen === i} onChange={() => p.onChoose(i)} />
              <span>
                <bdi>{a.label}</bdi>
                {p.own && (says || a.recommended) && (
                  <span className="muted small">
                    {a.recommended && <>{t("Recommended")}. </>}
                    <bdi>{says}</bdi>
                  </span>
                )}
              </span>
            </label>
            );
          })}
          {p.own && need.own_words && (
            <label>
              <input type="radio" name={`each-${need.about}`} checked={p.chosen === need.actions.length} onChange={() => p.onChoose(need.actions.length)} />
              <span>{t("Something else")}</span>
            </label>
          )}
        </fieldset>
        <p className="small muted each-more">
          {need.due && need.due !== p.due && (
            <span>
              {t("Due")} <Day day={need.due} />
            </span>
          )}
          {!need.handed_in && need.alike?.key !== "left_over" && <Link to={page(need)}>{p.own && need.own_words ? t("Hand over") : t("Ask back or hand over")}</Link>}
        </p>
      </div>
      {need.handed_in && p.chosen === BACK && (
        <div className="each-words">
          <TextField name={`missing-${key(need)}`} label={t("What is wrong or missing")} defaultValue={p.words} autoFocus={!p.words} rows={2} maxLength={2000} onChange={p.onWords} />
        </div>
      )}
      {p.own && p.chosen === need.actions.length && (
        <div className="each-words">
          <TextField name={`own-${key(need)}`} label={t("Your answer, or a question back")} defaultValue={p.words} autoFocus={!p.words} maxLength={200} onChange={p.onWords} />
        </div>
      )}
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
const begun = new Map<string, { chosen: Record<string, number>; seen: string[]; words: Record<string, string> }>();

const finishes = (good: number, back: number): string => (back === 0 ? plural(good, { one: "Finish {n} ticket", other: "Finish {n} tickets" }) : good === 0 ? plural(back, { one: "Send {n} ticket back", other: "Send {n} tickets back" }) : t("Finish {good}, send back {back}", { good, back }));

export function Each(p: { item: Item & { each: Need[] } }) {
  const start = useStart();
  const box = useRef<HTMLDivElement>(null);
  const odd = useMemo(() => unlike(p.item.each), [p.item.each]);
  // What needs a look of its own comes first. The others keep their order, whatever is chosen.
  const given = (n: Need): boolean => n.alike?.key === "left_over" && n.actions[0]?.recommended === true;
  // So does what was given up, because it is closed in one press.
  const all = [...p.item.each].sort((a, b) => Number(odd.has(b.about)) - Number(odd.has(a.about)) || Number(given(b)) - Number(given(a)));
  const [chosen, setChosen] = useState(begun.get(p.item.about)?.chosen ?? {});
  const [seen, setSeen] = useState(begun.get(p.item.about)?.seen ?? []);
  const [words, setWords] = useState(begun.get(p.item.about)?.words ?? {});
  useEffect(() => void begun.set(p.item.about, { chosen, seen, words }), [p.item.about, chosen, seen, words]);
  const [problems, setProblems] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);
  const [first] = all;
  if (!first) return null;
  const options = first.actions;
  const label = (i: number) => options[i]?.label ?? "";
  const same = all.every((n) => n.title === first.title);
  // Where each has options of its own, they stand with it, and what is recommended is what they have in common.
  const left = first.alike?.key === "left_over";
  const own = first.alike?.tickets === true || left;
  const says = (n: Need): string => words[key(n)]?.trim() ?? "";
  const ready = all.filter((n) => chosen[key(n)] !== undefined && (!own || chosen[key(n)] !== n.actions.length || says(n)));
  // Nothing is answered with the others that was not on screen to its end, or that is unlike them.
  const rest = all.filter((n) => chosen[key(n)] === undefined && !odd.has(n.about) && seen.includes(key(n)) && (!own || n.actions[0]?.recommended));
  const by = first.said_by;
  const done = first.handed_in != null;
  const found = by && all.every((n) => !n.said || n.said_by?.member === by.member) ? by : undefined;

  /** With the keyboard: answers the one that has the focus, or the first without an answer, and goes on to the next. */
  const press = (option: number) => {
    const at = document.activeElement?.closest<HTMLElement>("[data-each]")?.dataset.each;
    const here = all.find((n) => key(n) === at) ?? all.find((n) => chosen[key(n)] === undefined);
    if (!here || busy || option >= here.actions.length) return;
    // What is missing is written first.
    if (here.handed_in && option === BACK) return setChosen((c) => ({ ...c, [key(here)]: option }));
    setChosen((c) => ({ ...c, [key(here)]: option }));
    const after = all.slice(all.indexOf(here) + 1);
    const next = after.find((n) => chosen[key(n)] === undefined);
    const card = next && box.current?.querySelector<HTMLElement>(`[data-each="${key(next)}"]`);
    card?.querySelector("input")?.focus({ preventScroll: true });
    card?.scrollIntoView({ block: "center" });
  };
  const give = async (some = ready, all = chosen) => {
    if (busy || some.length === 0) return;
    setBusy(true);
    setProblems({});
    const given = new Map<string, number>();
    let failed = 0;
    for (const n of some) {
      const option = all[key(n)] ?? 0;
      try {
        const writes = own && option === n.actions.length;
        const { op, input } = n.actions[writes ? 0 : option] as NeedAction;
        const why = n.handed_in && option === BACK && words[key(n)]?.trim();
        await start(op as OpName, { ...(input as object), ...(writes ? { option, own_words: says(n) } : {}), ...(why ? { why } : {}) } as never);
        const name = own ? "" : label(option);
        given.set(name, (given.get(name) ?? 0) + 1);
      } catch (e) {
        failed++;
        setProblems((x) => ({ ...x, [key(n)]: fromServer((e as Refused).refusal.message) }));
      }
    }
    setBusy(false);
    const option = [...given].map(([name, n]) => `${n} × ${name}`).join(", ");
    if (failed > 0) toast({ text: plural(failed, { one: "{n} answer was not taken. Beside the question stands why.", other: "{n} answers were not taken. Beside each stands why." }), problem: true });
    else if (left) toast({ text: t("Done: {option}", { option: plural(some.length, { one: "{n} change", other: "{n} changes" }) }) });
    else if (own) toast({ text: plural(ready.length, { one: "{n} question answered", other: "{n} questions answered" }) });
    else toast({ text: done ? t("Done: {option}", { option }) : t("Answered: {option}", { option }) });
  };
  return (
    <div className="each" ref={box}>
      {(own ? all.reduce((most, n) => (n.actions.length > most.length ? n.actions : most), options) : options).slice(0, 9).map((o, i) => (
        <Key key={o.label} n={i + 1} name={own ? t("Option {n}", { n: i + 1 }) : (o.label ?? "")} run={() => press(i)} />
      ))}
      {!own && options.some((o) => o.then) && (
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
      {found && !done && <p className="muted small">{rich("{who} found out what stands below each.", { who: <By key="w" of={{ ...found, run: null }} /> })}</p>}
      {all.map((n) => (
        <One
          key={key(n)}
          need={n}
          own={own}
          same={same && !own}
          due={all.every((n) => n.due === first.due) ? (first.due ?? undefined) : undefined}
          why={odd.get(n.about)}
          chosen={chosen[key(n)]}
          problem={problems[key(n)]}
          who={done && !found}
          words={words[key(n)] ?? ""}
          onWords={(x) => setWords((w) => ({ ...w, [key(n)]: x }))}
          onChoose={(option) => !busy && setChosen((c) => ({ ...c, [key(n)]: option }))}
          onSeen={() => setSeen((s) => (s.includes(key(n)) ? s : [...s, key(n)]))}
        />
      ))}
      <div role="region" className="bulk each-bar" data-ready={ready.length > 0} aria-label={t("All of these")}>
        <strong role="status">{t("{n} of {all} chosen", { n: ready.length, all: all.length })}</strong>
        {left && rest.length > 0 && ready.length === 0 && !busy && (
          <button type="button" className="button primary" onClick={() => void give(rest, {})}>
            {plural(rest.length, { one: "Close the one that was given up", other: "Close the {n} that were given up" })}
          </button>
        )}
        {!left && rest.length > 1 && !busy && (
          <button type="button" className="button" onClick={() => setChosen((c) => ({ ...c, ...Object.fromEntries(rest.map((n) => [key(n), 0])) }))}>
            <span>{own ? t("What they recommend for the {n} seen", { n: rest.length }) : rich("{option} for the {n} seen", { option: <bdi key="o">{label(0)}</bdi>, n: rest.length })}</span>
          </button>
        )}
        {ready.length > 0 && (
          <button type="button" className="button primary" aria-disabled={busy} aria-busy={busy} onClick={() => void give()}>
            {left ? plural(ready.length, { one: "Do this for {n} change", other: "Do this for {n} changes" }) : done ? finishes(ready.filter((n) => chosen[key(n)] !== BACK).length, ready.filter((n) => chosen[key(n)] === BACK).length) : plural(ready.length, { one: "Give {n} answer", other: "Give {n} answers" })}
          </button>
        )}
      </div>
    </div>
  );
}
