// What the author tried, assumed and is least sure of (PR-19). Assumptions come first, because a
// person can settle them, and the longer they stay open the more is built on them.
import { HelpCircle } from "lucide-react";
import type { ReactNode } from "react";
import type { AuthorDoubt } from "../../api/ops.gen";
import { plural, rich, t } from "../../text";
import { useRead } from "../../api/client";
import { Act, Anchored, By, FormButton, Reference, Said, SelectField, StatusMark, TextField, toast, useMembers } from "../../ui";
import { SetRight } from "../agents/Beliefs";
import { isFinished } from "./state";
import type { Detail } from "./types";

const lines = (form: FormData, name: string) => String(form.get(name)).split("\n").map((x) => x.trim()).filter(Boolean);

type Named = { n: number } | { said: string } | { about: { ticket: string; criterion: string } };

/** Confirm it or say what holds instead. Where several tickets are finished, which of them is to say so. */
export function Settle(p: { detail: Detail; what: Named; text: string; again?: "right" | "wrong"; children?: ReactNode }) {
  const { pull: x, access } = p.detail;
  const open = "about" in p.what;
  const agent = useMembers().get(x.author.member)?.kind === "agent";
  if (access === "read") return null;
  // What merged can still turn out wrong, and then the agent that made it repairs it.
  const alone = "about" in p.what || p.again || !agent ? null : <SetRight about={`pull:${x.id}`} pull={x.id} open={!isFinished(x)} guess={p.text} what={p.what} />;
  if (isFinished(x)) return x.state === "merged" && alone ? <div className="actions">{alone}</div> : null;
  const several = !open && !p.again && x.closes.length > 1;
  const ticket = several && <SelectField name="ticket" label={t("The ticket that is to say so")} options={x.closes.map((c) => ({ value: c, name: `#${c}` }))} />;
  const chosen = (form: FormData) => (several ? { ticket: String(form.get("ticket")) } : {});
  const right = p.again ? t("It was right after all") : open ? t("It may stay open") : t("That is right");
  return (
    <div className="actions">
      {p.again !== "right" &&
        (several ? (
          <FormButton op="pulls.settle_assumption" label={right} input={(form) => ({ pull: x.id, ...p.what, ...chosen(form) })}>
            {ticket}
          </FormButton>
        ) : (
          <Act op="pulls.settle_assumption" label={right} input={{ pull: x.id, ...p.what }} />
        ))}
      {alone && !several ? alone : p.again !== "wrong" && (
        <FormButton
          op="pulls.settle_assumption"
          label={open ? t("It has to be shown") : t("Correct it")}
          submit={t("Send back to the author")}
          input={(form) => ({ pull: x.id, ...p.what, ...chosen(form), correction: String(form.get("correction")) })}
        >
          <TextField name="correction" label={t("What holds instead")} hint={t("The ticket then asks for this, and evidence has to show it.")} required autoFocus rows={3} {...(open ? { defaultValue: p.text } : {})} />
          {ticket}
        </FormButton>
      )}
    </div>
  );
}

/** Nothing shows most of what its ticket asks for. One step sends it back for all of it. */
export function HaveShown(p: { detail: Detail }) {
  const { pull: x, access, unaddressed } = p.detail;
  const open = unaddressed.filter((u) => u.claim);
  if (isFinished(x) || access === "read" || open.length < 2) return null;
  return (
    <div className="actions pulls-show-all">
      <Act
        op="pulls.have_shown"
        label={plural(open.length, { one: "Ask its author to show {n}", other: "Ask its author to show these {n}" })}
        input={{ pull: x.id, criteria: open.map(({ ticket, criterion }) => ({ ticket, criterion })) }}
        done={t("Sent back to its author")}
      />
    </div>
  );
}

/** Someone asks for what the ticket asked for all along, so nothing that the author assumed was wrong. It stands on the claim. */
const isAsked = (d: AuthorDoubt) => d.about != null && d.settled?.correction === d.text;

/** What can be said about the claims that nothing shows, by the ticket and criterion they are from. */
export function openClaims(detail: Detail): Map<string, ReactNode> {
  const { pull: x, access, unaddressed, unsure } = detail;
  if (isFinished(x) || access === "read") return new Map();
  const key = (c: { ticket: string; criterion: string }) => `${c.ticket} ${c.criterion}`;
  const asked = unsure.flatMap((d) => {
    const { about, settled: s } = d;
    if (!about || !s || !isAsked(d) || s.head !== x.head) return [];
    const said = (
      <div className="pulls-asked" key="asked">
        <StatusMark mark="paused" tone="wait">
          {rich("{who} asked its author to show this", { who: <By key="who" of={s.by} /> })}
        </StatusMark>
        <Act op="pulls.settle_assumption" label={t("It may stay open")} input={{ pull: x.id, n: d.n }} />
      </div>
    );
    return [[key(about), said] as const];
  });
  const open = unaddressed.filter((u) => u.claim).map((u) => [key(u), <Settle key="settle" detail={detail} what={{ about: { ticket: u.ticket, criterion: u.criterion } }} text={u.text} />] as const);
  return new Map([...asked, ...open]);
}

/** It was merged when someone said that it is wrong. */
const late = (x: Detail["pull"], d: AuthorDoubt) => d.settled?.correction != null && x.landed != null && d.settled.at >= x.landed.at;

function Settled(p: { detail: Detail; doubt: AuthorDoubt }) {
  const { doubt: d, detail } = p;
  const s = d.settled;
  if (!s) return null;
  const wrong = s.correction != null;
  const lateOne = late(detail.pull, d);
  const waits = wrong && s.head === detail.pull.head && !isFinished(detail.pull);
  return (
    <Anchored subject={`pull:${detail.pull.id}`} part={`assumption-${d.n}`} label={t("assumption")}>
      <p dir="auto">{wrong ? <s>{d.text}</s> : d.text}</p>
      {wrong && <p dir="auto">{s.correction}</p>}
      <p className="pulls-byline small">
        <StatusMark mark={lateOne ? "warn" : waits ? "paused" : "done"} tone={lateOne || waits ? "wait" : "good"}>
          {wrong ? (lateOne ? t("Turned out wrong after it merged") : waits ? t("Corrected, and waits on its author") : t("Corrected, and new commits came since")) : d.about ? t("May stay open") : t("Right")}
        </StatusMark>
        <By of={s.by} />
        {s.ticket && <Reference subject={`ticket:${s.ticket}`} plain={!lateOne} />}
      </p>
      <Settle detail={detail} what={{ n: d.n }} text={d.text} again={wrong ? "wrong" : "right"} />
    </Anchored>
  );
}

export function Unsure(p: { detail: Detail }) {
  const { pull: x } = p.detail;
  const unsure = p.detail.unsure.filter((d) => !isAsked(d));
  const { left = [], assumed: guessed = [], settled: over = [], hidden = false } = p.detail.at_end ?? {};
  // What stands among the claims is settled there, and not said twice.
  const unaddressed = p.detail.unaddressed.filter((u) => !u.claim);
  const agent = useMembers().get(x.author.member)?.kind === "agent";
  const assumed = unsure.filter((d) => d.kind === "assumed");
  const open = assumed.filter((d) => !d.settled);
  // A correction that waits is what to look at. The rest is settled and folds away.
  const waits = (d: AuthorDoubt) => d.settled?.correction != null && (late(x, d) || (d.settled.head === x.head && !isFinished(x)));
  const settled = assumed.filter((d) => d.settled && !waits(d));
  const least = unsure.filter((d) => d.kind === "least_sure");
  const tried = unsure.filter((d) => d.kind === "tried");
  if (unsure.length === 0 && unaddressed.length === 0 && left.length === 0 && guessed.length === 0 && over.length === 0 && !hidden)
    return agent && !x.said_unsure && x.reverts == null ? <p className="muted small">{t("Its author has not said what it was unsure of.")}</p> : null;
  return (
    <div className="pulls-unsure">
      {hidden && (
        <StatusMark mark="warn" tone="wait">
          {t("Its agent left or guessed something that you cannot see. Ask whoever gave it the work before you merge.")}
        </StatusMark>
      )}
      {left.length > 0 && <StillToDo detail={p.detail} left={left} />}
      {(open.length > 0 || guessed.length > 0 || unaddressed.length > 0 || assumed.some(waits)) && (
        <section aria-label={t("Assumptions")}>
          <h3>
            <HelpCircle aria-hidden="true" /> {t("Assumed, because nobody had said")}
          </h3>
          <ul className="pulls-assumed">
            {assumed.filter(waits).map((d) => (
              <li key={d.n}>
                <Settled detail={p.detail} doubt={d} />
              </li>
            ))}
            {open.map((d) => (
              <li key={d.n}>
                <Anchored subject={`pull:${x.id}`} part={`assumption-${d.n}`} label={t("assumption")}>
                  <p dir="auto">{d.text}</p>
                  {d.by.member !== x.author.member && (
                    <p className="muted small">
                      <By of={d.by} />
                    </p>
                  )}
                  <Settle detail={p.detail} what={{ n: d.n }} text={d.text} />
                </Anchored>
              </li>
            ))}
            {guessed.map((text) => (
              <li key={text}>
                <p dir="auto">{text}</p>
                <Settle detail={p.detail} what={{ said: text }} text={text} />
                {x.state !== "closed" && p.detail.access !== "read" && <p className="muted small">{t("Answering shows this to everyone who can read the pull request.")}</p>}
              </li>
            ))}
            {unaddressed.map((u) => (
              <li key={`${u.ticket}-${u.criterion}`}>
                <p>{rich("No evidence says whether this holds: {what}", { what: <bdi key="what">{u.text}</bdi> })}</p>
                <Settle detail={p.detail} what={{ about: { ticket: u.ticket, criterion: u.criterion } }} text={u.text} />
              </li>
            ))}
          </ul>
        </section>
      )}
      {over.length > 0 && (
        <details>
          <summary>{plural(over.length, { one: "Its agent says that {n} thing it had left or assumed is settled", other: "Its agent says that {n} things it had left or assumed are settled" })}</summary>
          <ul>
            {over.map((text) => (
              <li key={text} dir="auto">
                {text}
              </li>
            ))}
          </ul>
        </details>
      )}
      {least.length > 0 && (
        <section aria-label={t("Least sure of")}>
          <h3>{t("Least sure of")}</h3>
          <ul>
            {least.map((d) => (
              <li key={d.n} dir="auto">
                {d.text}
              </li>
            ))}
          </ul>
        </section>
      )}
      {tried.length > 0 && (
        <details>
          <summary>{plural(tried.length, { one: "Tried {n} other way and gave it up", other: "Tried {n} other ways and gave them up" })}</summary>
          <ul>
            {tried.map((d) => (
              <li key={d.n} dir="auto">
                {d.text}
              </li>
            ))}
          </ul>
        </details>
      )}
      {settled.length > 0 && (
        <details>
          <summary>{plural(settled.length, { one: "{n} assumption is settled", other: "{n} assumptions are settled" })}</summary>
          <ul className="pulls-assumed">
            {settled.map((d) => (
              <li key={d.n}>
                <Settled detail={p.detail} doubt={d} />
              </li>
            ))}
          </ul>
        </details>
      )}
    </div>
  );
}

/** What its agent left undone is lost once this merges, unless someone writes it down. */
function StillToDo(p: { detail: Detail; left: string[] }) {
  const { pull: x, access } = p.detail;
  const of = x.closes[0];
  const ticket = useRead("tickets.get", { ticket: of ?? "" }, of !== undefined && access !== "read").data?.ticket;
  return (
    <section aria-label={t("Still to do")}>
      <h3>{t("Still to do, as its agent says")}</h3>
      <ul className="pulls-assumed">
        {p.left.map((text) => (
          <li key={text}>
            <Said text={text} />
            {ticket && (
              <div className="actions">
                <FormButton
                  op="tickets.create"
                  about={text}
                  label={t("Make it a ticket")}
                  submit={t("Create ticket")}
                  input={(form) => ({ team: ticket.team, title: String(form.get("title")), description: String(form.get("description")), ...(ticket.project ? { project: ticket.project } : {}) })}
                  onDone={(made) => toast({ text: t("Made: {title}", { title: made.title }), to: `/tickets/t/${made.id}` })}
                >
                  <TextField name="title" label={t("Title")} required autoFocus defaultValue={text.length > 120 ? "" : text} maxLength={300} />
                  <TextField name="description" label={t("Description")} rows={4} defaultValue={`${text.length > 120 ? `${text}\n\n` : ""}${t("Left over from {what}.", { what: `pull:${x.id}` })}`} />
                </FormButton>
              </div>
            )}
          </li>
        ))}
      </ul>
    </section>
  );
}

/** For its author, and for whoever can write here. */
export function SayUnsure(p: { pull: number }) {
  const hint = t("One on each line.");
  return (
    <FormButton op="pulls.say_unsure" icon={<HelpCircle aria-hidden="true" />} submit={t("Save")} input={(form) => ({ pull: p.pull, assumed: lines(form, "assumed"), least_sure: lines(form, "least_sure"), tried: lines(form, "tried") })}>
      <TextField name="assumed" label={t("What you assumed, because nobody had said")} tell={hint} autoFocus rows={3} />
      <TextField name="least_sure" label={t("What you are least sure of")} tell={hint} rows={3} />
      <TextField name="tried" label={t("What you tried and gave up, and why")} tell={hint} rows={3} />
    </FormButton>
  );
}
