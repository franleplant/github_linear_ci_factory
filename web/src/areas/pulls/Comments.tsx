// Comments on lines: what was said, whether it is settled, and what should be there instead (PR-10, PR-11).
import { MessageSquarePlus } from "lucide-react";
import { type ReactNode, useState } from "react";
import { useLocation } from "react-router";
import { useAct, useRead } from "../../api/client";
import type { KeptComment, Line, MessageShown, PullRequest, PullThreadView } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { By, Act, Anchored, CodeSnippet, NamesLead, type ChangedRange, Form, FormButton, RefusalText, Said, SelectField, StatusMark, Tag, TextField, Time } from "../../ui";
import { HandOver } from "./Requests";
import { isFinished } from "./state";

export type Comments = {
  all: PullThreadView[];
  message: (id: string) => MessageShown | undefined;
  /** Those that end at this line. */
  on: (path: string, line: Line) => PullThreadView[];
  /** Those on this file whose lines are not among these. */
  elsewhere: (path: string, parts: Line[][]) => PullThreadView[];
  /** How many on this file are not settled. */
  count: (path: string) => number;
};

/** Every comment of a pull request, with its words. */
export function useComments(pull: PullRequest, since?: number): Comments {
  const all = useRead("pulls.threads", { pull: pull.id }).data?.threads ?? [];
  const said = useMessages(pull.id);
  const lined = all.filter((x) => x.on);
  const at = (x: PullThreadView, l: Line): boolean => {
    if (!x.on || !x.now) return false;
    // Compared with an earlier version, lines as they were are not those on the target branch.
    if (x.on.side === "before") return !since && l.before === x.now.to;
    return l.after === x.now.to;
  };
  return {
    all,
    message: (id) => said.get(id),
    on: (path, line) => lined.filter((x) => x.on?.path === path && at(x, line)),
    elsewhere: (path, parts) => lined.filter((x) => x.on?.path === path && !parts.some((part) => part.some((l) => at(x, l)))),
    count: (path) => lined.filter((x) => x.on?.path === path && !x.resolved).length,
  };
}

/** The messages in the discussion of a pull request, the newest 200. */
export function useMessages(pull: number): Map<string, MessageShown> {
  const conversation = `pull:${pull}`;
  const last = useRead("chat.read", { conversation });
  const block = last.data?.block ?? 0;
  const before = [1, 2, 3].map((n) => useRead("chat.read", { conversation, block: Math.max(0, block - n) }, last.data !== undefined && block >= n));
  const pages = [...before.reverse(), last].flatMap((r) => r.data?.messages ?? []);
  return new Map(pages.map((m) => [m.id, m]));
}

/** Leads to the lines a comment is about, as the code tab understands it. */
export const partOfThread = (x: PullThreadView): string | undefined => {
  if (!x.on) return undefined;
  const s = x.on.side === "before" ? "L" : "R";
  const { from, to } = x.now ?? x.on;
  return `${x.on.path}:${s}${from}-${s}${to}`;
};

/** The address of a comment in its pull request. That of a reply is the same with its own id behind it. */
const partOf = (thread: string): string => `comment-${thread}`;

function Words(p: { m: MessageShown | undefined }) {
  if (!p.m) return <p className="muted">{t("What was said is not available.")}</p>;
  if (p.m.deleted_by) return <p className="muted">{t("This was deleted.")}</p>;
  return <Said text={p.m.text} lines />;
}

function Replies(p: { pull: number; thread: string }) {
  const read = useRead("chat.read", { conversation: `thread:${p.thread}` });
  return (
    <>
      {read.data?.messages.map((m) => (
        <Anchored key={m.id} subject={`pull:${p.pull}`} part={`${partOf(p.thread)}.${m.id}`} label={t("reply")}>
          <div className="reply">
            <p className="pulls-byline">
              <By of={{ member: m.by, ...(m.client ? { client: m.client } : {}), ...(m.run ? { run: m.run } : {}) }} /> <Time at={m.at} />
            </p>
            <Words m={m} />
          </div>
        </Anchored>
      ))}
    </>
  );
}

/** What someone thinks should be there instead, against what is there. */
function Suggested(p: { pull: PullRequest; thread: PullThreadView }) {
  const { pull, thread: x } = p;
  if (x.suggestion == null) return null;
  return (
    <div className="suggestion">
      <p className="small muted">{x.suggestion === "" ? t("Suggests taking these lines out") : t("Suggests this instead")}</p>
      {x.suggestion !== "" && <CodeSnippet text={x.suggestion} language={x.on?.path ?? ""} />}
      {x.applied ? (
        <StatusMark mark="done" tone="good">
          {t("Applied")}
        </StatusMark>
      ) : (
        !isFinished(pull) &&
        (x.now ? (
          <Act op="pulls.apply_suggestions" input={{ pull: pull.id, head: pull.head, threads: [x.id] }} />
        ) : (
          <p className="muted small">{t("These lines changed since, so it no longer fits.")}</p>
        ))
      )}
    </div>
  );
}

/** One comment with its replies. Settled ones are folded. */
export function ThreadBox(p: { pull: PullRequest; thread: PullThreadView; comments: Comments; away?: boolean; children?: ReactNode }) {
  const { pull, thread: x } = p;
  const m = p.comments.message(x.id);
  const asked = decodeURIComponent(useLocation().hash.slice(1)).split(".")[0] === partOf(x.id);
  const [open, setOpen] = useState(!x.resolved || asked);
  const [replying, setReplying] = useState(false);
  const which = { pull: pull.id, thread: x.id };
  if (!open)
    return (
      <button type="button" className="settled" onClick={() => setOpen(true)}>
        <StatusMark mark="done">{t("Settled")}</StatusMark>
        <By of={x.by} />
        <span className="one-line" dir="auto">{m?.text.split("\n")[0]}</span>
      </button>
    );
  return (
    <Anchored subject={`pull:${pull.id}`} part={partOf(x.id)} label={t("comment")}>
      <article className="thread" data-program={!x.by_person} aria-label={t("Comment")}>
        <p className="pulls-byline">
          <NamesLead value>
            <By of={x.by} />
          </NamesLead>
          <Time at={x.at} />
          {x.resolved && <StatusMark mark="done">{t("Settled")}</StatusMark>}
          {p.away && <Tag>{x.now ? t("On lines that are not shown") : t("On lines that changed since")}</Tag>}
          {x.promoted && (
            <span className="muted small">
              {t("Shown to everyone by")} <By of={x.promoted} />
            </span>
          )}
        </p>
        {p.children}
        <Words m={m} />
        <Suggested pull={pull} thread={x} />
        <Replies pull={pull.id} thread={x.id} />
        {replying ? (
          <Form
            op="chat.post"
            submit={t("Reply")}
            input={(form) => ({ conversation: `thread:${x.id}`, text: String(form.get("text")) })}
            onCancel={() => setReplying(false)}
            onDone={() => setReplying(false)}
          >
            <TextField name="text" label={t("Your reply")} required autoFocus rows={3} />
          </Form>
        ) : (
          <div className="actions">
            <button type="button" className="button" onClick={() => setReplying(true)}>
              {t("Reply")}
            </button>
            {x.resolved ? <Act op="pulls.reopen_thread" input={which} /> : <Act op="pulls.resolve_thread" input={which} onDone={() => setOpen(false)} />}
            {!x.resolved && !isFinished(pull) && <HandOver pull={pull.id} about={{ comment: x.id }} />}
          </div>
        )}
      </article>
    </Anchored>
  );
}

/** What someone says about lines goes out with their review while they still have to give it, and at once otherwise. */
const saying = (forReview: boolean) =>
  forReview ? { op: "pulls.keep_comment" as const, submit: t("Add to your review") } : { op: "pulls.comment" as const, submit: t("Comment") };

/** Written under the lines it is about. `instead`: it takes the place of one that was not sent. */
export function StartComment(p: { pull: PullRequest; path: string; range: ChangedRange; text: string; forReview: boolean; instead?: KeptComment; onDone: () => void }) {
  const { from, to, side } = p.range;
  const [suggesting, setSuggesting] = useState(p.instead?.suggestion != null);
  // There is no Shift on a phone.
  const finger = matchMedia("(pointer: coarse)").matches;
  return (
    <Form
      {...saying(p.forReview)}
      input={(form) => ({
        pull: p.pull.id,
        text: String(form.get("text")),
        on: p.instead?.on ?? { path: p.path, side, from, to, head: p.pull.head },
        ...(p.instead ? { instead_of: p.instead.id } : {}),
        ...(suggesting ? { suggestion: ended(String(form.get("suggestion"))) } : {}),
      })}
      onCancel={p.onDone}
      onDone={p.onDone}
    >
      <p className="muted small">{from !== to ? t("About lines {from} to {to}.", { from, to }) : finger ? t("About line {n}. For more lines, use Comment on lines.", { n: from }) : t("About line {n}. Press another number with Shift for more lines.", { n: from })}</p>
      <TextField name="text" label={t("Comment")} autoFocus rows={3} required={!suggesting} defaultValue={p.instead?.text ?? ""} />
      {suggesting ? (
        <TextField name="suggestion" label={t("What should be there instead")} mono rows={Math.min(12, to - from + 2)} defaultValue={p.text} />
      ) : (
        side === "after" && (
          <button type="button" className="button" onClick={() => setSuggesting(true)}>
            {t("Suggest a change")}
          </button>
        )
      )}
    </Form>
  );
}
/** Lines end with a line break, also the last one, unless there are none. */
const ended = (s: string): string => s.replace(/\r\n/g, "\n");

/** The same from the keyboard: the lines are given as numbers. */
export function CommentOnLines(p: { pull: PullRequest; path: string; deleted: boolean; forReview: boolean }) {
  return (
    <FormButton
      {...saying(p.forReview)}
      label={t("Comment on lines")}
      icon={<MessageSquarePlus aria-hidden="true" />}
      input={(form) => {
        const from = Number(form.get("from"));
        const suggestion = String(form.get("suggestion"));
        return {
          pull: p.pull.id,
          text: String(form.get("text")),
          on: { path: p.path, side: form.get("side") === "before" ? "before" : "after", from, to: Number(form.get("to")) || from, head: p.pull.head },
          ...(suggestion ? { suggestion: ended(suggestion) } : {}),
        };
      }}
    >
      <p className="muted">{t("Pressing a line number beside the code does the same.")}</p>
      <SelectField name="side" label={t("Lines")} options={[...(p.deleted ? [] : [{ value: "after", name: t("As they are now") }]), { value: "before", name: t("As they were") }]} />
      <TextField name="from" label={t("First line")} type="number" required autoFocus />
      <TextField name="to" label={t("Last line")} type="number" />
      <TextField name="text" label={t("Comment")} rows={3} />
      <TextField name="suggestion" label={t("What should be there instead")} mono rows={3} />
    </FormButton>
  );
}

/** Takes several suggestions in one commit. */
export function Suggestions(p: { pull: PullRequest; comments: Comments }) {
  const open = p.comments.all.filter((x) => x.suggestion != null && x.now && !x.applied && !x.resolved);
  const act = useAct("pulls.apply_suggestions");
  if (open.length < 2 || isFinished(p.pull)) return null;
  return (
    <div className="all-suggestions">
      <span>{plural(open.length, { one: "{n} suggested change is open.", other: "{n} suggested changes are open." })}</span>
      <button type="button" className="button" aria-busy={act.isPending} onClick={() => !act.isPending && act.mutate({ pull: p.pull.id, head: p.pull.head, threads: open.map((x) => x.id) })}>
        {t("Apply all in one commit")}
      </button>
      <RefusalText error={act.error} />
    </div>
  );
}
