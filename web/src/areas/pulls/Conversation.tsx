// What people said, first and in full, and what programs reported, folded (PR-8).
import { Bot, Megaphone } from "lucide-react";
import type { ReactNode } from "react";
import { Link } from "react-router";
import type { Discounted, MessageShown, PullThreadView, Review } from "../../api/ops.gen";
import { plural, rich, t } from "../../text";
import { By, Act, Anchored, Form, FormButton, Notice, Reference, Said, Section, StatusMark, Tag, TextField, Time, useMembers } from "../../ui";
import { ThreadBox, partOfThread, useComments } from "./Comments";
import { HandOver, Requests } from "./Requests";
import { isFinished, tabOf, verdicts } from "./state";
import type { Detail } from "./types";

/** What was asked and what this changes, and whether that still fits (PR-2). */
export function Intent(p: { detail: Detail }) {
  const { pull: x, description_is_old, access } = p.detail;
  return (
    <Section title={t("What it is for")}>
      {x.closes.length > 0 && (
        <p className="linked">
          <span className="muted">{x.state === "merged" ? t("Finished") : t("Finishes")}</span>
          {x.closes.map((c) => (
            <Reference key={c} subject={`ticket:${c}`} />
          ))}
        </p>
      )}
      {x.reverts != null && (
        <p className="linked">
          <span className="muted">{t("Takes back")}</span> <Reference subject={`pull:${x.reverts}`} />
        </p>
      )}
      {x.description ? <Said text={x.description} /> : <p className="muted">{t("The ticket says what was asked. Nobody added how this answers it.")}</p>}
      {description_is_old && !isFinished(x) && (
        <Notice title={t("Written for an earlier version")}>
          <p>{t("New commits came after this description. Read it against what the pull request does now.")}</p>
          {access !== "read" && <Act op="pulls.edit" input={{ pull: x.id, description: x.description }} label={t("It still fits")} />}
        </Notice>
      )}
    </Section>
  );
}

const whyNot: Record<Discounted, string> = {
  no_write: t("Does not count, because they cannot write here"),
  contributed: t("Does not count, because some of the commits are theirs"),
  took_part: t("Does not count, because they took part in making it"),
  agent: t("Does not count, because the branch asks for a person here"),
  same_sponsor: t("Does not count, because the same person stands behind it and the change"),
  asked: t("Does not count, because they asked for the work"),
  outdated: t("Does not count any more, because it was for an earlier version"),
};

function OneReview(p: { review: Review; detail: Detail; me: string | undefined }) {
  const { review: r, detail } = p;
  const { pull: x, approvals, access } = detail;
  const { mark, tone, name } = verdicts[r.verdict];
  const counted = approvals.find((a) => a.review === r.id);
  const old = r.version < x.versions;
  const may = !isFinished(x) && !r.set_aside && r.verdict !== "comment" && (access === "manage" || r.by.member === p.me);
  return (
    <Anchored subject={`pull:${x.id}`} part={`review-${r.id}`} label={t("review")}>
      <article className="thread" aria-label={t("Review")}>
        <p className="byline">
          <By of={r.by} />
          <StatusMark mark={r.set_aside || old ? "dashed" : mark} {...(tone && !old && !r.set_aside ? { tone } : {})}>
            {name}
          </StatusMark>
          <Time at={r.at} />
          {counted?.asked_for_it && <Tag tone="wait">{t("Asked for this work")}</Tag>}
        </p>
        {r.text && <Said text={r.text} />}
        <p className="muted small">
          {t("About version {n}", { n: r.version })}
          {r.evidence.length > 0 && <>, {plural(r.evidence.length, { one: "with {n} item of evidence", other: "with {n} items of evidence" })}</>}.{" "}
          {old && !isFinished(x) && <Link to={tabOf(x.id, "code", `?since=${r.version}`)}>{t("See what changed since")}</Link>}
        </p>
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
function useVoices(detail: Detail, me: string | undefined) {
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
    ...reviews.filter(holds).map((r) => ({ at: r.at, key: `r${r.id}`, show: <OneReview review={r} detail={detail} me={me} /> })),
    ...loud.map((c) => ({ at: c.at, key: c.id, show: box(c) })),
  ].sort((a, b) => a.at - b.at);
  return { comments, people, quiet, quietReviews: reviews.filter((r) => !holds(r)), box };
}

const firstLine = (m: MessageShown | undefined): string => (m?.text ?? "").replace(/^[#>*\s-]+/, "").split("\n")[0] ?? "";

/** One folded line for each program, with how much it said and the last of it. */
function Programs(p: { detail: Detail; voices: ReturnType<typeof useVoices>; me: string | undefined }) {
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
              <span className="one-line muted">{verdict && (!last || verdict.at > last.at) ? verdicts[verdict.verdict].name : firstLine(last && comments.message(last.id))}</span>
            </summary>
            {judged.map((r) => (
              <OneReview key={r.id} review={r} detail={p.detail} me={p.me} />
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

/** What people said about it. For the evidence tab too (EV-1). */
export function People(p: { detail: Detail; me: string | undefined }) {
  const { people } = useVoices(p.detail, p.me);
  if (people.length === 0) return null;
  return (
    <Section title={t("From people")}>
      <div className="voices">
        {people.map((v) => (
          <div key={v.key}>{v.show}</div>
        ))}
      </div>
    </Section>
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

export function Conversation(p: { detail: Detail; me: string | undefined }) {
  const x = p.detail.pull;
  const voices = useVoices(p.detail, p.me);
  return (
    <>
      <Intent detail={p.detail} />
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
      <Programs detail={p.detail} voices={voices} me={p.me} />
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
