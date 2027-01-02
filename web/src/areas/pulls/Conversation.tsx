// What people said, first and in full, and what programs reported, folded (PR-8).
import { Bot, Megaphone } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Link } from "react-router";
import type { Discounted, MessageShown, PullThreadView, Review } from "../../api/ops.gen";
import { useRead } from "../../api/client";
import { plural, rich, t } from "../../text";
import { By, Act, Anchored, Form, FormButton, Reference, Said, Section, StatusMark, Tag, TextField, Time, Who, useMembers } from "../../ui";
import { ThreadBox, partOfThread, useComments } from "./Comments";
import { HandOver, Requests } from "./Requests";
import { home, isFinished, tabOf, verdicts } from "./state";
import type { Detail } from "./types";
import { Unsure } from "./Unsure";

/** What was asked and what this changes, and whether that still fits (PR-2). Its heading is for whoever shows it. */
export function Intent(p: { detail: Detail }) {
  const { pull: x, description_is_old, access } = p.detail;
  return (
    <>
      {x.closes.length > 0 && (
        <p className="linked">
          <span className="muted">{x.state === "merged" ? t("Closed") : t("Closes")}</span>
          {x.closes.map((c) => (
            <Reference key={c} subject={`ticket:${c}`} plain />
          ))}
        </p>
      )}
      {x.reverts != null && <TakesBack pull={x.reverts} />}
      {x.description ? <Said text={x.description} /> : <p className="muted">{t("The ticket says what was asked. Nobody added how this answers it.")}</p>}
      {description_is_old && !isFinished(x) && (
        <div className="old-intent">
          <StatusMark mark="warn" tone="wait">{t("Written for an earlier version")}</StatusMark>
          <span className="muted small">{t("New commits came after this description.")}</span>
          {access !== "read" && <Act op="pulls.edit" input={{ pull: x.id, description: x.description }} label={t("It still fits")} />}
        </div>
      )}
      <Unsure detail={p.detail} />
    </>
  );
}

/** Whose work goes, because they, or whoever answers for them, are asked about it. */
function TakesBack(p: { pull: number }) {
  const author = useRead("pulls.get", { pull: p.pull }).data?.pull.author;
  return (
    <p className="linked">
      <span className="muted">{t("Takes back")}</span> <Reference subject={`pull:${p.pull}`} plain /> {author && <Who id={author.member} />} <Link to={home(p.pull)}>{t("What showed that it worked")}</Link>
    </p>
  );
}

const whyNot: Record<Discounted, string> = {
  no_write: t("Does not count, because they cannot write here"),
  contributed: t("Does not count, because some of the commits are theirs"),
  took_part: t("Does not count, because they took part in making it"),
  related: t("Does not count, because one of these agents added or changed the other, or the same agent made both"),
  sponsor_contributed: t("Does not count, because the person who answers for this agent made some of the commits or approved it too"),
  agent: t("Does not count, because the branch asks for a person here"),
  same_sponsor: t("Does not count, because the same person stands behind it and the change"),
  asked: t("Does not count, because they asked for the work"),
  outdated: t("Does not count any more, because it was for an earlier version"),
};

/** The evidence that was there when someone reviewed, and how much came after that (PR-5). */
function Seen(p: { review: Review; detail: Detail }) {
  const { pull: x, evidence } = p.detail;
  const [open, setOpen] = useState(false);
  const saw = p.review.evidence;
  const later = evidence.filter((e) => !saw.includes(e)).length;
  return (
    <>
      {saw.length === 0 ? (
        <p className="muted small">{t("No evidence counted yet when this was written.")}</p>
      ) : (
        <details className="pulls-seen small" onToggle={(e) => setOpen(e.currentTarget.open)}>
          <summary className="muted">{plural(saw.length, { one: "{n} item of evidence counted then", other: "{n} items of evidence counted then" })}</summary>
          {open && (
            <ul>
              {saw.slice(0, MOST_SEEN).map((e) => (
                <li key={e}>
                  <Reference subject={`evidence:${e}`} />
                </li>
              ))}
              {saw.length > MOST_SEEN && <li className="muted">{plural(saw.length - MOST_SEEN, { one: "and {n} more", other: "and {n} more" })}</li>}
            </ul>
          )}
        </details>
      )}
      {later > 0 && !isFinished(x) && (
        <p className="muted small">
          <Link to={home(x.id)}>{plural(later, { one: "{n} item counts now that did not then", other: "{n} items count now that did not then" })}</Link>
        </p>
      )}
    </>
  );
}
/** Each one is looked up by itself, so there is an end to it. */
const MOST_SEEN = 30;

function OneReview(p: { review: Review; detail: Detail }) {
  const { review: r, detail } = p;
  const { pull: x, approvals } = detail;
  const { mark, tone, name } = verdicts[r.verdict];
  const counted = approvals.find((a) => a.review === r.id);
  const old = r.version < x.versions;
  const may = detail.may_set_aside.includes(r.id);
  return (
    <Anchored subject={`pull:${x.id}`} part={`review-${r.id}`} label={t("review")}>
      <article className="thread" aria-label={t("Review")}>
        <p className="pulls-byline">
          <By of={r.by} />
          <StatusMark mark={r.set_aside || old ? "dashed" : mark} {...(tone && !old && !r.set_aside ? { tone } : {})}>
            {name}
          </StatusMark>
          <Time at={r.at} />
          {counted?.asked_for_it && <Tag tone="wait">{t("Asked for this work")}</Tag>}
        </p>
        {r.text && <Said text={r.text} lines />}
        <p className="muted small">
          {t("About version {n}", { n: r.version })}
.{" "}
          {old && !isFinished(x) && <Link to={tabOf(x.id, "code", `?since=${r.version}`)}>{t("See what changed since")}</Link>}
        </p>
        <Seen review={r} detail={detail} />
        {counted?.not && !isFinished(x) && <p className="muted small">{whyNot[counted.not]}</p>}
        {r.set_aside && (
          <p className="muted small">
            {rich("Set aside by {who}: {reason}", { who: <By of={r.set_aside.by} />, reason: <bdi key="reason">{r.set_aside.reason}</bdi> })}
          </p>
        )}
        <div className="actions">
          {may && (
            <FormButton op="pulls.set_aside_review" editing={`pull:${x.id}`} input={(form) => ({ pull: x.id, review: r.id, reason: String(form.get("reason")) })}>
              <TextField name="reason" label={t("Why it should not count")} required autoFocus rows={2} />
            </FormButton>
          )}
          {r.verdict === "request_changes" && !r.set_aside && !isFinished(x) && <HandOver pull={x.id} about={{ review: r.id }} />}
        </div>
      </article>
    </Anchored>
  );
}

type Voice = { at: number; key: string; show: ReactNode };

/** Reviews and comments by people, and by agents whose review holds this up, in order. */
function useVoices(detail: Detail) {
  const { pull: x, reviews } = detail;
  const comments = useComments(x);
  const members = useMembers();
  const agent = (id: string) => members.get(id)?.kind === "agent";
  // An agent that asks for changes holds the merge up, so it is not folded away.
  const holds = (r: Review) => !agent(r.by.member) || (r.verdict === "request_changes" && !r.set_aside && !r.answered);
  const lines = (c: PullThreadView) => {
    const part = partOfThread(c);
    return (
      c.on &&
      part && (
        <p className="small">
          <Link className="mono" dir="ltr" to={tabOf(x.id, "code", `#${encodeURIComponent(part)}`)}>
            {part.replace(/:[LR](\d+)-[LR](\d+)$/, (_, a: string, b: string) => (a === b ? `:${a}` : `:${a}-${b}`))}
          </Link>
        </p>
      )
    );
  };
  const box = (c: PullThreadView) => (
    <ThreadBox pull={x} thread={c} comments={comments}>
      {lines(c)}
    </ThreadBox>
  );
  const loud = comments.all.filter((c) => c.by_person || c.promoted);
  const quiet = comments.all.filter((c) => !c.by_person && !c.promoted);
  const people: Voice[] = [
    ...reviews.filter(holds).map((r) => ({ at: r.at, key: `r${r.id}`, show: <OneReview review={r} detail={detail} /> })),
    ...loud.map((c) => ({ at: c.at, key: c.id, show: box(c) })),
  ].sort((a, b) => a.at - b.at);
  return { comments, people, quiet, quietReviews: reviews.filter((r) => !holds(r)), box };
}

const firstLine = (m: MessageShown | undefined): string => (m?.text ?? "").replace(/^[#>*\s-]+/, "").split("\n")[0] ?? "";

/** One folded line for each program, with how much it said and the last of it. */
function Programs(p: { detail: Detail; voices: ReturnType<typeof useVoices> }) {
  const { quiet, quietReviews, comments, box } = p.voices;
  const x = p.detail.pull;
  const members = useMembers();
  // An agent, or a program that acts for someone.
  const who = (by: PullThreadView["by"]) => (members.get(by.member)?.kind === "agent" ? by.member : `${by.member}|${by.client ?? ""}`);
  const groups = [...new Set([...quiet.map((c) => who(c.by)), ...quietReviews.map((r) => who(r.by))])];
  if (groups.length === 0) return null;
  return (
    <Section title={t("From programs and agents")}>
      {groups.map((g) => {
        const [member = "", client] = g.split("|");
        const mine = quiet.filter((c) => who(c.by) === g);
        const judged = quietReviews.filter((r) => who(r.by) === g);
        const last = mine.at(-1);
        const verdict = judged.at(-1);
        const n = mine.length + judged.length;
        return (
          <details key={g} className="program">
            <summary>
              <By of={{ member, ...(client ? { client } : {}) }} />
              <span className="muted small tabular">{plural(n, { one: "{n} comment", other: "{n} comments" })}</span>
              <span className="one-line muted" dir="auto">{verdict && (!last || verdict.at > last.at) ? verdicts[verdict.verdict].name : firstLine(last && comments.message(last.id))}</span>
            </summary>
            {judged.map((r) => (
              <OneReview key={r.id} review={r} detail={p.detail} />
            ))}
            {mine.map((c) => (
              <div key={c.id}>
                {box(c)}
                <Act op="pulls.promote_comment" input={{ pull: x.id, thread: c.id, on: true }} icon={Megaphone} />
              </div>
            ))}
          </details>
        );
      })}
    </Section>
  );
}

/** What people said about it, for the evidence tab too (EV-1). Nothing if nobody did. */
export function usePeople(detail: Detail): ReactNode {
  const { people } = useVoices(detail);
  if (people.length === 0) return undefined;
  return (
    <div className="voices">
      {people.map((v) => (
        <div key={v.key}>{v.show}</div>
      ))}
    </div>
  );
}

/** One line for everything else, which leads to it. */
export function Rest(p: { detail: Detail }) {
  const x = p.detail.pull;
  const all = useComments(x).all.filter((c) => !c.by_person && !c.promoted);
  return (
    <p className="rest small">
      <Bot aria-hidden="true" />
      <Link to={tabOf(x.id, "conversation")}>
        {all.length > 0 ? plural(all.length, { one: "{n} comment by programs", other: "{n} comments by programs" }) : t("Conversation")}
      </Link>
      <Link to={tabOf(x.id, "code")}>{t("All of the code")}</Link>
      <Link to={tabOf(x.id, "history")}>{t("Everything that happened")}</Link>
    </p>
  );
}

export function Conversation(p: { detail: Detail }) {
  const x = p.detail.pull;
  const voices = useVoices(p.detail);
  return (
    <>
      <Section title={t("What it is for")}>
        <Intent detail={p.detail} />
      </Section>
      <Section title={t("From people")}>
        {voices.people.length === 0 && <p className="muted">{t("Nobody has said anything yet.")}</p>}
        <div className="voices">
          {voices.people.map((v) => (
            <div key={v.key}>{v.show}</div>
          ))}
        </div>
        <Say pull={x.id} />
      </Section>
      <Requests pull={x.id} />
      <Programs detail={p.detail} voices={voices} />
    </>
  );
}

function Say(p: { pull: number }) {
  return (
    // A new, empty one after each comment.
    <Form op="chat.post" submit={t("Comment")} input={(form) => ({ conversation: `pull:${p.pull}`, text: String(form.get("text")) })} onDone={() => (document.activeElement as HTMLElement | null)?.closest("form")?.reset()}>
      <TextField name="text" label={t("Add a comment")} hint={t("Markdown works, and @ with a name tells someone.")} required rows={3} />
    </Form>
  );
}
