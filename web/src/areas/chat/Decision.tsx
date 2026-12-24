import { Plus, X } from "lucide-react";
import { useState } from "react";
import { Link, useLocation } from "react-router";
import { useAct, useAll, useRead } from "../../api/client";
import type { Decision, DecisionOut, MessageShown, Need, Silence } from "../../api/ops.gen";
import { plural, rich, t } from "../../text";
import { Holding } from "./Holding";
import { OfferStanding, SettledBy, WouldDo } from "./Standing";
import { EVERYONE, Act, AskedFor, By, CheckField, Dialog, Form, InShort, Loaded, Reference, RefusalText, Said, SelectField, StatusMark, Tag, TextField, Time, Written } from "../../ui";

function silence(s: Silence, options: Decision["options"]): string {
  if (s === "wait") return t("If nobody answers in time, it stays open.");
  if (s === "stop") return t("If nobody answers in time, what waits for it stops.");
  return t("If nobody answers in time, this is taken: {option}.", { option: options[s.take]?.label ?? "" });
}

export function DecisionState(p: { decision: Decision }) {
  const d = p.decision;
  const chosen = d.options[d.chosen ?? -1]?.label ?? "";
  if (d.state === "open")
    return (
      <StatusMark mark="paused" tone="wait">
        {t("Waits for an answer")}
      </StatusMark>
    );
  if (d.state === "answered")
    return (
      <StatusMark mark="done" tone="good">
        {rich("Decided: {option}", { option: <bdi key="o">{chosen}</bdi> })}
      </StatusMark>
    );
  if (d.state === "withdrawn") return <StatusMark mark="crossed">{t("Withdrawn")}</StatusMark>;
  return <StatusMark mark="crossed">{chosen ? rich("Nobody answered in time. Taken: {option}", { option: <bdi key="o">{chosen}</bdi> }) : t("Nobody answered in time")}</StatusMark>;
}

/** A request for approval, whose own page says exactly what would be done (FAC-9). */
const approvalOf = (d: Decision): string | undefined => (d.conversation.startsWith("approval:") ? d.conversation : undefined);

/** For a request for approval, what exactly is approved. Other questions say all of it themselves. */
export function DecisionInShort(p: { id: string }) {
  const d = useRead("decisions.get", { decision: p.id }).data?.decision;
  const approval = d && approvalOf(d);
  return approval ? <InShort subject={approval} /> : null;
}

/** A question with its options, answered where people talk (CHAT-9). */
export function DecisionBody(p: { out: DecisionOut; alone?: boolean }) {
  const { decision: d, can_answer, closed_by, asked_by } = p.out;
  const answer = useAct("decisions.answer");
  const [comment, setComment] = useState("");
  const [again, setAgain] = useState(false);
  const me = useRead("access.me", {}).data?.id;
  const open = d.state === "open";
  const approval = approvalOf(d);
  // Its own page shows what is approved above the question.
  const there = useLocation().pathname.includes("/agents/approval/");
  const about = d.about.filter((o) => (o !== approval || !there) && o !== p.out.for.ticket);
  return (
    <div role="group" className="decision" data-decision={d.id} data-state={d.state} aria-label={t("Decision")}>
      <header>
        <DecisionState decision={d} />
        {open && d.deadline && <span className="muted small">{rich("Ends {time}", { time: <Time key="t" at={d.deadline} /> })}</span>}
        {d.needs_person && <Tag>{t("A person decides")}</Tag>}
      </header>
      {p.alone ? <Said text={d.question} /> : <div className="question"><Said text={d.question} /></div>}
      {open && approval && !there && <InShort subject={approval} />}
      {open && !approval && <Known out={p.out} />}
      {open && <Written question={`decision:${d.id}`} />}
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
      {open && can_answer && (
        <input type="text" className="why" aria-label={t("Why, if it helps")} placeholder={t("Why, if it helps")} dir="auto" value={comment} onChange={(e) => setComment(e.target.value)} />
      )}
      <RefusalText error={answer.error} />
      {open && d.deadline && <p className="muted small">{silence(d.on_silence, d.options)}</p>}
      {open && <Holding out={p.out} />}
      {!open && (
        <p className="muted small">
          {p.out.settled_by ? <SettledBy out={p.out} /> : closed_by && d.closed_at ? rich("{who}, {time}", { who: <bdi key="w">{closed_by.name}</bdi>, time: <Time key="t" at={d.closed_at} /> }) : d.closed_at && <Time at={d.closed_at} />}
          {d.comment && <bdi className="comment">{d.comment}</bdi>}
        </p>
      )}
      <AskedFor of={p.out.for} />
      {p.out.offer && <OfferStanding offer={p.out.offer} />}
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
          <span className="muted">{t("Asked again, instead of")}</span>
          <Reference subject={`decision:${d.instead_of}`} />
        </p>
      )}
      {/* An answer stays as it was given. Whoever thinks better of it asks a new question that leads to it. */}
      {!open && (
        <p>
          <button type="button" className="button quiet" aria-haspopup="dialog" onClick={() => setAgain(true)}>
            {t("Ask again")}
          </button>
        </p>
      )}
      <Dialog open={again} label={t("Ask again")} onClose={() => setAgain(false)} wide>
        <AskDecision conversation={d.conversation} instead={d} onClose={() => setAgain(false)} />
      </Dialog>
      {open && asked_by.id === me && <Act op="decisions.withdraw" input={{ decision: d.id }} />}
    </div>
  );
}
/** What is known already: where whoever asks looked, and what a person answered to nearly the same question. */
function Known(p: { out: DecisionOut }) {
  const { decision: d, decided_before: before = [], asked_by } = p.out;
  const looked = d.looked_up ?? [];
  const silent = looked.length === 0 && asked_by.kind === "agent";
  if (!silent && looked.length + before.length === 0) return null;
  return (
    <div className="decision-known small">
      {before.map((b) => (
        <p key={b.about}>
          {rich("{who} answered this before, {time}: {option}", { who: <bdi key="w">{b.by.name}</bdi>, time: <Time key="t" at={b.at} />, option: <strong key="o" dir="auto">{b.option}</strong> })}
          {b.comment && <bdi className="comment">{b.comment}</bdi>} <Link to={`/at/${b.about}`}>{t("That question")}</Link>
        </p>
      ))}
      {looked.length > 0 && (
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
      )}
      {silent && <p className="muted">{t("It did not say where it looked for the answer first.")}</p>}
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
  return <Loaded read={read}>{(out) => <DecisionBody out={out} />}</Loaded>;
}

const HOUR = 3_600_000;
export function AskDecision(p: { conversation: string; from?: MessageShown; instead?: Decision; onClose: () => void }) {
  const before = p.instead;
  const [rows, setRows] = useState(before ? before.options.map((_, i) => i) : [0, 1]);
  const members = useAll("access.members", EVERYONE);
  const people = members.data?.items.filter((m) => m.active) ?? [];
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
export function DecisionRow(p: { out: DecisionOut; alike?: Need | undefined }) {
  const d = p.out.decision;
  return (
    <li className="decision-row">
      <p className="byline small muted">
        <By of={d.asked_by} />
        <Time at={d.asked_at} />
      </p>
      <DecisionBody out={p.out} />
      {p.alike?.same && (
        <p className="small">
          {plural(p.alike.same.length - 1, { one: "One more asks the same.", other: "{n} more ask the same." })}{" "}
          <Link to={`/home?need=${encodeURIComponent(`decision-${p.alike.about}`)}`}>{t("Answer them together")}</Link>
        </p>
      )}
    </li>
  );
}
