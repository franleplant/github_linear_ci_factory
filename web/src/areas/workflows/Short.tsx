// What waits because a budget is used up, and what of it goes on first (FAC-16). In the inbox and on the page of
// budgets.
import { useState } from "react";
import { useRead } from "../../api/client";
import type { WaitsForMoney } from "../../api/ops.gen";
import { plural, rich, t } from "../../text";
import { Form, Reference, Tag, TextField, Time, Who, toast } from "../../ui";
import { dollars } from "./common";

const DIME = 100_000;
/** Stands for all that waits out of sight. */
const UNSEEN = "";
/** How much more these need than is left. The next step of each has to fit in as well. */
const lacking = (work: WaitsForMoney[], unseen: number, left: number): number => Math.max(0, Math.ceil((work.reduce((n, w) => n + (w.rest ?? w.next) + w.next, 2 * unseen) - left) / DIME) * DIME);
/** What is urgent or keeps other work waiting, if that is not all of it. */
const pressing = (work: WaitsForMoney[], unseen: number): WaitsForMoney[] => {
  const some = work.filter((w) => w.comes_first || w.holds_up > 0);
  return some.length < work.length + unseen ? some : [];
};

function Row(p: { of: WaitsForMoney; chosen: boolean; onChoose: ((on: boolean) => void) | undefined }) {
  const x = p.of;
  const name = x.title ?? x.name;
  return (
    <li>
      {p.onChoose && <input type="checkbox" aria-label={t("Choose {title}", { title: name })} checked={p.chosen} onChange={(e) => p.onChoose?.(e.target.checked)} />}
      <span className="short-what">
        <span className="short-name">
          <Reference subject={x.about ?? `run:${x.run}`} title={name} plain />
          {x.comes_first && <Tag tone="wait">{t("Comes first")}</Tag>}
          {x.holds_up > 0 && <Tag>{plural(x.holds_up, { one: "{n} ticket waits for it", other: "{n} tickets wait for it" })}</Tag>}
        </span>
        <span className="short-stands small muted">
          {x.agent && <Who id={x.agent} />}
          {x.parts > 0 && <span>{t("{done} of {parts} parts done", { done: x.done, parts: x.parts })}</span>}
          <span>{x.rest != null ? t("About {amount} to go", { amount: dollars(x.rest) }) : t("{amount} so far", { amount: dollars(x.cost) })}</span>
          {!x.waits && <span>{t("Goes on now")}</span>}
        </span>
      </span>
    </li>
  );
}

export function Short(p: { budget: string }) {
  const x = useRead("budgets.waiting", { budget: p.budget }).data;
  const [picked, setPicked] = useState<Set<string>>();
  const [typed, setTyped] = useState<string>();
  const [again, setAgain] = useState(false);
  const unseen = x?.unseen ?? 0;
  if (!x || x.work.length + unseen === 0) return null;
  // One agent or workflow run has nothing beside it that could go first.
  const shares = !/^(agent|run):/.test(p.budget) && x.work.length > 0 && x.work.length + unseen > 1;
  const begun = x.work.some((w) => w.goes_first) ? x.work.filter((w) => w.goes_first) : pressing(x.work, unseen);
  const now = picked ?? new Set(begun.map((w) => w.run));
  const chosen = shares ? x.work.filter((w) => now.has(w.run)) : [];
  // What is out of sight has no names, so it goes on only together with all the rest.
  const some = chosen.length > 0 && (chosen.length < x.work.length || (unseen > 0 && !now.has(UNSEEN)));
  const need = lacking((some ? chosen : x.work).filter((w) => w.waits), some ? 0 : (x.unseen_next ?? 0), x.left);
  const amount = typed ?? String(need / 1e6);
  const given = Math.min(...x.work.flatMap((w) => (w.until != null ? [w.until] : [])));
  const begins = x.budget.period ? x.budget.since + x.budget.period : Infinity;
  // Once someone chose, nothing is asked while that goes on.
  const first = x.work.filter((w) => w.goes_first);
  const settled = first.length > 0 && first.every((w) => !w.waits) && !again;
  const rest = x.budget.period ? t("The rest waits until these are done or the budget starts again.") : t("The rest waits until these are done.");
  const choose = (run: string, on: boolean) => setPicked(new Set(on ? [...now, run, ...(run === UNSEEN ? x.work.map((w) => w.run) : [])] : [...now].filter((r) => r !== run && r !== UNSEEN)));
  const list = (
    <ul className="short-work" aria-label={t("What waits for money")}>
      {x.work.map((w) => (
        <Row key={w.run} of={w} chosen={now.has(w.run)} onChoose={x.can_decide && shares && !settled ? (on) => choose(w.run, on) : undefined} />
      ))}
      {unseen > 0 && (
        <li>
          {x.can_decide && shares && !settled && <input type="checkbox" aria-label={t("What you cannot see")} checked={now.has(UNSEEN)} onChange={(e) => choose(UNSEEN, e.target.checked)} />}
          <span className="muted">{plural(unseen, { one: "{n} more that you cannot see, such as somebody's own assistant", other: "{n} more that you cannot see, such as people's own assistants" })}</span>
        </li>
      )}
    </ul>
  );
  const ends = given < begins && <p className="small muted">{rich("What still waits is given up {when}.", { when: <Time at={given} /> })}</p>;
  if (!x.can_decide || settled) {
    return (
      <div className="short">
        {list}
        {settled && <p className="small muted">{rest}</p>}
        {ends}
        {x.can_decide && (
          <div>
            <button type="button" className="button" onClick={() => setAgain(true)}>{t("Choose again")}</button>
          </div>
        )}
      </div>
    );
  }
  return (
    <div className="short">
      <Form
        op="budgets.let_go_on"
        // What others chose meanwhile is in the list, and this is a new choice.
        editing={undefined}
        about={`budget:${p.budget}`}
        submit={some ? plural(chosen.length, { one: "Let this one go on", other: "Let these {n} go on" }) : t("Let all go on")}
        input={(form) => ({ budget: p.budget, runs: some ? chosen.map((w) => w.run) : [], dollars: Number(form.get("dollars")) || 0 })}
        onDone={() => {
          setPicked(undefined);
          setTyped(undefined);
          setAgain(false);
          toast({ text: t("It goes on.") });
        }}
      >
        {list}
        <TextField
          key={typed === undefined ? need : "typed"}
          name="dollars"
          type="number"
          fractions
          min={0}
          label={x.budget.period ? t("More dollars, only until it starts again") : t("More dollars")}
          hint={need > 0 ? t("{left} is left. What goes on needs about {amount} more.", { left: dollars(x.left), amount: dollars(need) }) : t("{left} is left, which is about enough.", { left: dollars(x.left) })}
          defaultValue={amount}
          onChange={setTyped}
        />
        {some && <p className="small muted">{rest}</p>}
        {ends}
      </Form>
    </div>
  );
}
