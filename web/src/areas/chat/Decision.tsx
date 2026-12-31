import { Plus, X } from "lucide-react";
import { createContext, useContext, useState } from "react";
import { Link, useLocation } from "react-router";
import { useAct, useAll, useRead } from "../../api/client";
import type { Decision, DecisionFinding, DecisionOut, MessageShown, Need, Silence } from "../../api/ops.gen";
import { inOrder, plural, rich, t } from "../../text";
import { DecisionState } from "./DecisionState";
import { Holding } from "./Holding";
import { OfferStanding, SettledBy, WouldDo } from "./Standing";
import { EVERYONE, Act, AskedFor, By, CheckField, Dialog, Form, InShort, Loaded, Reference, RefusalText, Said, SelectField, Tag, TextField, Time, Written, Who, useNames, usePrefs } from "../../ui";

function silence(s: Silence, options: Decision["options"]): string {
  if (s === "wait") return t("If nobody answers in time, it stays open.");
  if (s === "stop") return t("If nobody answers in time, what waits for it stops.");
  return t("If nobody answers in time, this is taken: {option}.", { option: options[s.take]?.label ?? "" });
}

/** None of the options may fit. A workflow only knows its own, and an approval is of exactly what is written. */
const takesOwn = (d: Decision): boolean => !d.step && !d.needs_person && !d.options.some((o) => o.approves);
/** A request for approval, whose own page says exactly what would be done (FAC-9). */
const approvalOf = (d: Decision): string | undefined => (d.conversation.startsWith("approval:") ? d.conversation : undefined);

/** For a request for approval, what exactly is approved. Other questions say all of it themselves. */
export function DecisionInShort(p: { id: string }) {
  const d = useRead("decisions.get", { decision: p.id }).data?.decision;
  const approval = d && approvalOf(d);
  return approval ? <InShort subject={approval} /> : null;
}

/** A question with its options, answered where people talk (CHAT-9). */
/**
 * Questions that several asked in the same words, by the decision. On a page with all of them only the
 * first is there with its answers, and the others are one line each.
 */
export const Repeats = createContext<Map<string, { first: string; need: Need }>>(new Map());

/** `alone`: on a page of its own, where nothing is folded. */
export function DecisionBody(p: { out: DecisionOut; alone?: boolean }) {
  const { decision: d, can_answer, closed_by, asked_by, waits_for } = p.out;
  const answer = useAct("decisions.answer");
  const [comment, setComment] = useState("");
  const [again, setAgain] = useState(false);
  const { full } = usePrefs();
  const me = useRead("access.me", {}).data?.id;
  const open = d.state === "open";
  const own = open && can_answer && takesOwn(d) && comment.trim() !== "";
  const changes = p.out.can_change === true && !p.out.settled_by;
  const approval = approvalOf(d);
  // Its own page shows what is approved above the question.
  const there = useLocation().pathname.includes("/agents/approval/");
  // Where people talk, what is settled is its question and its answer. The rest waits for a click.
  const settled = !open && !p.alone && !full;
  // Whoever answers needs the question, the answers, and what it is for. The rest waits for a click too.
  const short = open && !p.alone && !full;
  const onlyMe = !d.taken && !d.handed?.length && waits_for.length === 1 && waits_for[0]?.id === me;
  const about = d.about.filter((o) => (o !== approval || !there) && o !== p.out.for.ticket);
  const options = (
    <ol className="choices-of">
      {d.options.map((o, i) => (
        <li key={i} data-chosen={d.chosen === i}>
          {open && can_answer ? (
            <button type="button" className="choice" aria-disabled={answer.isPending} onClick={() => !answer.isPending && answer.mutate({ decision: d.id, option: i, ...(comment.trim() ? { comment } : {}) })}>
              <Option option={o} recommended={d.recommended === i} plain={!!approval} />
            </button>
          ) : (
            <div className="choice">
              <Option option={o} recommended={open && d.recommended === i} plain={!!approval} />
            </div>
          )}
          {(d.would ?? []).filter((w) => w.option === i && (open || d.chosen === i)).map((w) => (
            <WouldDo key={i} would={w} />
          ))}
        </li>
      ))}
    </ol>
  );
  // A run is about itself where nothing else started it, and that says nothing here.
  const of = p.out.for.ticket ?? (d.case && !/^(run|workflow):/.test(d.case) ? d.case : undefined);
  const links = (
    <>
      {about.length > 0 && (
        <p className="small became">
          <span className="muted">{t("Affects")}</span>
          {about.map((o) => (
            <Reference key={o} subject={o} />
          ))}
        </p>
      )}
      {d.instead_of && (
        <p className="small became">
          <span className="muted">{t("Instead of")}</span>
          <Reference subject={`decision:${d.instead_of}`} />
        </p>
      )}
    </>
  );
  return (
    <div role="group" className="decision" data-decision={d.id} data-state={d.state} aria-label={t("Decision")}>
      <header>
        <DecisionState decision={d} />
        {open && d.deadline && <span className="muted small">{rich("Ends {time}", { time: <Time key="t" at={d.deadline} /> })}</span>}
        {d.needs_person && <Tag>{t("A person decides")}</Tag>}
      </header>
      <div className="question"><Said text={d.question} /></div>
      {open && approval && !there && <InShort subject={approval} />}
      {open && <Found of={d.found ?? []} />}
      {open && !approval && <Before out={p.out} />}
      {open && !approval && !short && <Looked out={p.out} />}
      {!settled && options}
      {open && can_answer && (
        <div className="own-words">
          <input
            type="text"
            className="why"
            aria-label={takesOwn(d) ? t("Why, or another answer") : t("Why, if it helps")}
            placeholder={takesOwn(d) ? t("Why, or another answer") : t("Why, if it helps")}
            dir="auto"
            value={comment}
            onChange={(e) => setComment(e.target.value)}
          />
          {own && (
            <button type="button" className="button" aria-disabled={answer.isPending} onClick={() => !answer.isPending && answer.mutate({ decision: d.id, option: d.options.length, own_words: comment })}>
              {t("Answer with this")}
            </button>
          )}
        </div>
      )}
      <RefusalText error={answer.error} />
      {open && d.deadline && <p className="muted small">{silence(d.on_silence, d.options)}</p>}
      {open && !(short && onlyMe) && <Holding out={p.out} />}
      {!open && (
        <p className="muted small">
          {p.out.settled_by ? <SettledBy out={p.out} /> : closed_by && d.closed_at ? rich("{who}, {time}", { who: <bdi key="w">{closed_by.name}</bdi>, time: <Time key="t" at={d.closed_at} /> }) : d.closed_at && <Time at={d.closed_at} />}
          {d.comment && <bdi className="comment">{d.comment}</bdi>}
        </p>
      )}
      {!open && d.replaced_by && (
        <p className="small became">
          <span className="muted">{t("This no longer holds. Now it is")}</span>
          <Reference subject={`decision:${d.replaced_by}`} />
        </p>
      )}
      {!open && !d.replaced_by && d.hears && <Told decision={d} />}
      {open && <Written question={`decision:${d.id}`} />}
      {short && of && (
        <p className="small became">
          <span className="muted">{t("For")}</span>
          <Reference subject={of} />
        </p>
      )}
      {!settled && !short && <AskedFor of={p.out.for} />}
      {p.out.offer && <OfferStanding offer={p.out.offer} />}
      {!settled && !short && links}
      {short && (
        <details>
          <summary>{can_answer && onlyMe ? t("Its goal, or hand it over") : t("Its goal, and what is known")}</summary>
          <div className="decision-more">
            <AskedFor of={{ ...p.out.for, ticket: null }} />
            {links}
            {!approval && <Looked out={p.out} />}
            {onlyMe && <Holding out={p.out} />}
          </div>
        </details>
      )}
      {settled && (
        <details>
          <summary>{t("What else was possible, and for what")}</summary>
          <div className="decision-more">
            {options}
            <AskedFor of={p.out.for} />
            {links}
          </div>
        </details>
      )}
      {/* An answer stays as it was given, and a new one leads to it. A standing answer never settles what a person asks again. */}
      {!open && !d.replaced_by && (
        <p>
          <button type="button" className="button quiet" aria-haspopup="dialog" onClick={() => setAgain(true)}>
            {changes ? t("Change the answer") : t("Ask again")}
          </button>
        </p>
      )}
      <Dialog open={again} label={changes ? t("Change the answer") : t("Ask again")} onClose={() => setAgain(false)} wide={!changes}>
        {changes ? <ChangeAnswer out={p.out} onClose={() => setAgain(false)} /> : <AskDecision conversation={d.conversation} instead={d} onClose={() => setAgain(false)} />}
      </Dialog>
      {open && asked_by.id === me && <Act op="decisions.withdraw" input={{ decision: d.id }} />}
    </div>
  );
}
/** Whether whoever waits for the answer knows it. An agent that works elsewhere hears it with the next thing it does here. */
function Told(p: { decision: Decision }) {
  const { hears, heard_at } = p.decision;
  if (!hears) return null;
  const who = <Who key="w" id={hears} />;
  return (
    <p className="muted small">
      {heard_at ? rich("{who} was told {time}.", { who, time: <Time key="t" at={heard_at} /> }) : rich("{who} is told with the next thing it does here.", { who })}
    </p>
  );
}
/** For a list that says how a question ended: decides it differently from there. */
export function ChangeIt(p: { id: string }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" className="link finger" aria-haspopup="dialog" onClick={() => setOpen(true)}>
        {t("Change the answer")}
      </button>
      <Dialog open={open} label={t("Change the answer")} onClose={() => setOpen(false)}>
        {open && <ChangeOf id={p.id} onClose={() => setOpen(false)} />}
      </Dialog>
    </>
  );
}
function ChangeOf(p: { id: string; onClose: () => void }) {
  const read = useRead("decisions.get", { decision: p.id });
  return (
    <Loaded read={read}>
      {(out) => <ChangeAnswer out={out} asks onClose={p.onClose} />}
    </Loaded>
  );
}
/** Decisions with another answer than the one that some work was done with, and what they say now. */
export const ChangedSince = (p: { all: string[] }) => (
  <ul className="plain">
    {p.all.map((d) => (
      <li key={d}>
        <NowDecided id={d.slice("decision:".length)} />
      </li>
    ))}
  </ul>
);
function NowDecided(p: { id: string }) {
  const d = useRead("decisions.get", { decision: p.id }).data?.decision;
  return (
    <>
      <Reference subject={`decision:${p.id}`} plain /> <strong dir="auto">{d?.options[d.chosen ?? -1]?.label}</strong>
    </>
  );
}
/** Another answer in one step. The first one stays on record. */
/** `asks`: the question is not on the page behind it. */
function ChangeAnswer(p: { out: DecisionOut; asks?: boolean; onClose: () => void }) {
  const { decision: d, built_on: built = [] } = p.out;
  const [at, setAt] = useState(d.chosen ?? 0);
  const other = d.options.length;
  return (
    <Form
      op="decisions.change"
      // It replaces nothing: a second change of the same answer is refused, and says which one holds.
      editing={undefined}
      submit={t("Change the answer")}
      onCancel={p.onClose}
      onDone={p.onClose}
      input={(f) => ({ decision: d.id, option: at, comment: String(f.get("comment")), send_back: f.get("back") !== null, ...(at === other ? { own_words: String(f.get("own")) } : {}) })}
    >
      {p.asks && (
        <p>
          <strong dir="auto">{d.question}</strong>
        </p>
      )}
      <fieldset className="asking">
        <legend>{t("Answer")}</legend>
        {d.options.map((o, i) => (
          <label className="check-line" key={i}>
            <input type="radio" name="option" value={i} checked={at === i} onChange={() => setAt(i)} />
            <bdi>{o.label}</bdi>
            <span className="small muted">{d.chosen === i && t("the answer now")}</span>
          </label>
        ))}
        <label className="check-line">
          <input type="radio" name="option" value={other} checked={at === other} onChange={() => setAt(other)} />
          <span>{t("Something else")}</span>
        </label>
      </fieldset>
      {at === other && <TextField name="own" label={t("Your answer")} required autoFocus maxLength={200} />}
      <TextField name="comment" label={t("Why")} />
      {built.length > 0 ? (
        <CheckField name="back" defaultChecked label={<BuiltOn all={built} />} />
      ) : (
        <p className="muted">{t("Whoever asked is told. What was done since the first answer stays as it is.")}</p>
      )}
    </Form>
  );
}
/** What was finished with the answer so far, and goes back with the new one. */
function BuiltOn(p: { all: NonNullable<DecisionOut["built_on"]> }) {
  const one = p.all.length === 1 ? p.all[0] : undefined;
  const title = useRead("tickets.get", { ticket: one?.ticket.slice("ticket:".length) ?? "" }, one !== undefined).data?.ticket.title ?? "";
  const name = useNames();
  if (!one) return plural(p.all.length, { one: "Send {n} ticket back that was done with the old answer", other: "Send {n} tickets back that were done with the old answer" });
  const who = <bdi key="w">{name(one.agent.slice("member:".length))}</bdi>;
  const ticket = <bdi key="t">{title}</bdi>;
  return one.finished ? rich("Reopen “{ticket}” and send it back to {who}, who worked with the old answer", { ticket, who }) : rich("Send “{ticket}” back to {who}, who worked with the old answer", { ticket, who });
}
/** What a person answered to nearly the same question. It is always shown, because it can settle this one. */
function Before(p: { out: DecisionOut }) {
  const before = p.out.decided_before ?? [];
  if (before.length === 0) return null;
  return (
    <div className="decision-known small">
      {before.map((b) => (
        <p key={b.about}>
          {rich("{who} answered this before, {time}: {option}", { who: <Who key="w" id={b.by.id} client={b.client} />, time: <Time key="t" at={b.at} />, option: <strong key="o" dir="auto">{b.option}</strong> })}
          {b.comment && <bdi className="comment">{b.comment}</bdi>} <Link to={`/at/${b.about}`}>{t("That question")}</Link>
        </p>
      ))}
    </div>
  );
}
/** What the steps before a question found out. It is read before the answer is given. */
function Found(p: { of: DecisionFinding[] }) {
  return p.of.map((f) => (
    <figure key={f.step} className="decision-found">
      <figcaption className="small muted">{f.by ? rich("{who} in {step}", { who: <By key="w" of={{ ...f.by, run: null }} />, step: <bdi key="s">{f.step}</bdi> }) : <bdi>{f.step}</bdi>}</figcaption>
      <Said text={f.text} />
    </figure>
  ));
}
/** Where whoever asks looked for the answer first. */
function Looked(p: { out: DecisionOut }) {
  const looked = p.out.decision.looked_up ?? [];
  if (looked.length === 0 && p.out.asked_by.kind !== "agent") return null;
  return (
    <div className="decision-known looked small">
      {looked.length > 0 ? (
        <details open={looked.length < 3}>
          <summary>{t("Where it looked first")}</summary>
          <ul>
            {looked.map((l) => (
              <li key={l}>
                <Said text={l} />
              </li>
            ))}
          </ul>
        </details>
      ) : (
        <p className="muted">{t("It did not say where it looked for the answer first.")}</p>
      )}
    </div>
  );
}
function Option(p: { option: Decision["options"][number]; recommended: boolean; plain?: boolean }) {
  return (
    <>
      <span className="label">
        <bdi>{p.option.label}</bdi> {p.recommended && <Tag tone="active">{t("Recommended")}</Tag>} {p.option.approves && !p.plain && <Tag>{t("Approves")}</Tag>}
      </span>
      {p.option.consequence && (
        <span className="muted small" dir="auto">
          {p.option.consequence}
        </span>
      )}
    </>
  );
}
export function DecisionCard(p: { id: string }) {
  const read = useRead("decisions.get", { decision: p.id });
  const repeat = useContext(Repeats).get(p.id);
  return (
    <Loaded read={read}>
      {(out) =>
        repeat && repeat.first !== p.id && out.decision.state === "open" ? (
          <p className="decision-again">
            <Link to={`/at/decision:${p.id}`} dir="auto">{out.decision.question}</Link> <span className="muted small">{t("The same question as above")}</span>
          </p>
        ) : (
          <>
            <DecisionBody out={out} />
            {repeat && out.decision.state === "open" && <Together need={repeat.need} />}
          </>
        )
      }
    </Loaded>
  );
}
/** One answer settles the same question for all who asked it. */
function Together(p: { need: Need }) {
  const { same } = p.need;
  if (!same) return null;
  return (
    <p className="small">
      {plural(same.length - 1, { one: "One more asks the same.", other: "{n} more ask the same." })} <Link to={`/home?need=${encodeURIComponent(`decision-${p.need.about}`)}`}>{t("Answer them together")}</Link>
    </p>
  );
}

const HOUR = 3_600_000;
export function AskDecision(p: { conversation: string; from?: MessageShown; instead?: Decision; onClose: () => void }) {
  const before = p.instead;
  const [rows, setRows] = useState(before ? before.options.map((_, i) => i) : [0, 1]);
  const members = useAll("access.members", EVERYONE);
  // People come first. Most questions are theirs to answer, and there can be hundreds of agents.
  const active = members.data?.items.filter((m) => m.active) ?? [];
  const people = active.sort((a, b) => Number(a.kind === "agent") - Number(b.kind === "agent") || inOrder(a.name, b.name));
  return (
    <Form
      op="decisions.ask"
      submit={t("Ask")}
      onCancel={p.onClose}
      onDone={p.onClose}
      input={(f) => {
        const all = rows.map((r) => ({ r, label: String(f.get(`label${r}`)).trim(), consequence: String(f.get(`then${r}`)).trim(), approves: f.has(`approves${r}`), ...(before?.options[r]?.does ? { does: before.options[r].does } : {}) })).filter((o) => o.label);
        const best = all.findIndex((o) => String(o.r) === f.get("recommended"));
        const hours = Number(f.get("deadline"));
        const quiet = String(f.get("silence"));
        return {
          conversation: p.conversation,
          question: String(f.get("question")),
          options: all.map(({ r: _, ...o }) => o),
          ask: f.getAll("ask").map(String).filter(Boolean),
          needs_person: f.has("person"),
          ...(best >= 0 ? { recommended: best } : {}),
          ...(hours ? { deadline: Date.now() + hours * HOUR } : {}),
          on_silence: quiet === "take" ? { take: Math.max(best, 0) } : (quiet as "wait" | "stop"),
          ...(p.from ? { from_message: p.from.id } : {}),
          ...(before ? { instead_of: before.id, about: before.about } : {}),
        };
      }}
    >
      <TextField name="question" label={t("Question")} required rows={2} autoFocus defaultValue={before?.question ?? p.from?.text ?? ""} />
      <fieldset className="asking">
        <legend>{t("Options")}</legend>
        {rows.map((r, i) => (
          <div key={r} className="asking-row">
            <input type="radio" name="recommended" value={r} aria-label={t("Recommend option {n}", { n: i + 1 })} title={t("Recommend this one")} />
            <input type="text" name={`label${r}`} aria-label={t("Option {n}", { n: i + 1 })} placeholder={t("Option {n}", { n: i + 1 })} required={i < 2} dir="auto" defaultValue={before?.options[r]?.label} />
            <input type="text" name={`then${r}`} aria-label={t("What happens with option {n}", { n: i + 1 })} placeholder={t("What happens then")} dir="auto" defaultValue={before?.options[r]?.consequence} />
            <label className="small">
              <input type="checkbox" name={`approves${r}`} defaultChecked={before?.options[r]?.approves ?? false} /> {t("Approves")}
            </label>
            <button type="button" className="icon-button" aria-label={t("Remove option {n}", { n: i + 1 })} disabled={rows.length <= 2} onClick={() => setRows(rows.filter((x) => x !== r))}>
              <X aria-hidden="true" />
            </button>
          </div>
        ))}
        <button type="button" className="button quiet" onClick={() => setRows([...rows, Math.max(...rows) + 1])}>
          <Plus aria-hidden="true" />
          {t("Another option")}
        </button>
      </fieldset>
      <SelectField name="ask" label={t("Who should answer")} options={[{ value: "", name: t("Anyone who can write here") }, ...people.map((m) => ({ value: m.id, name: m.name }))]} />
      <SelectField
        name="deadline"
        label={t("Until when")}
        options={[
          { value: "", name: t("No limit") },
          ...[1, 4, 24, 72].map((h) => ({ value: String(h), name: plural(h, { one: "Within {n} hour", other: "Within {n} hours" }) })),
        ]}
      />
      <SelectField
        name="silence"
        label={t("If nobody answers in time")}
        options={[
          { value: "wait", name: t("Keep it open") },
          { value: "take", name: t("Take what is recommended") },
          { value: "stop", name: t("Stop what waits for it") },
        ]}
      />
      <CheckField name="person" defaultChecked={before?.needs_person ?? false} label={t("Only a person may answer")} hint={t("With their own sign-in, and not through an agent.")} />
    </Form>
  );
}

/** A decision's own page, which its permanent address leads to. */
export function DecisionRow(p: { out: DecisionOut; alike?: Need | undefined; alone?: boolean }) {
  const d = p.out.decision;
  return (
    <li className="decision-row">
      <p className="byline small muted">
        <By of={d.asked_by} />
        <Time at={d.asked_at} />
      </p>
      <DecisionBody out={p.out} alone={p.alone ?? false} />
      {p.alike && <Together need={p.alike} />}
    </li>
  );
}
