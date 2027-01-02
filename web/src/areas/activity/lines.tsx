// What happened, with what the change carries: which branch, whom, how it ended (MCP-5).
import { Children, type ReactNode } from "react";
import { Link } from "react-router";
import type { ActivityChange as Change, LevelName, RunState, StepState } from "../../api/ops.gen";
import { events } from "../../api/ops.gen";
import { fill, rich, t } from "../../text";
import { By, Commit, Reference, Who, short } from "../../ui";
import { said } from "./said";

type Data = Record<string, string | number | boolean | null | undefined>;

/** What the claims that were made in these changes are about, such as a pull request. */
export const claimed = (changes: Change[]): Map<string, string> =>
  new Map(changes.flatMap((c) => {
    const d = c.data as Data;
    return c.kind === "claim.added" && d.on ? [[String(d.claim), String(d.on)]] : [];
  }));

/** The agents among the members in these changes, known by what only happens to agents. */
export const agentsIn = (changes: Change[]): Set<string> =>
  new Set(changes.flatMap((c) => (c.kind.startsWith("agent.") && (c.data as Data).agent ? [String((c.data as Data).agent)] : [])));

/** The thing people know it by. A message is part of a conversation, and a push is part of a repository. */
export function about(c: Change, claims: Map<string, string>, agents: Set<string>): string {
  const d = c.data as Data;
  if (c.subject.startsWith("member:") && agents.has(c.subject.slice("member:".length))) return c.subject.replace("member:", "agent:");
  if (c.kind.startsWith("claim.")) return claims.get(String(d.claim)) ?? c.subject;
  if (c.kind.startsWith("message.") && d.conversation) return String(d.conversation).replace(/^thread:/, "message:");
  if (/^(branch|tag)\./.test(c.kind)) return `repo:${d.repo}`;
  // What a run found out is about that run, so that one failure is one line and not three.
  if (/^(check\.finished|workflow\.broke)$/.test(c.kind) && d.run) return `run:${d.run}`;
  if (/^check\./.test(c.kind) && d.commit) return `checks:${d.repo}/${d.commit}`;
  if (c.kind === "evidence.arrived") return `commit:${d.repo}/${d.commit}`;
  if (/^agent\.(saved|compared|judged|memory_changed|sponsor_changed)$/.test(c.kind)) return `agent:${d.agent}`;
  if (c.kind === "rule.questioned") return `rule:${d.rule}`;
  return c.subject;
}

const access: Record<LevelName, string> = {
  none: t("{who} took access from {other}"),
  read: t("{who} let {other} read it"),
  write: t("{who} let {other} change it"),
  manage: t("{who} let {other} manage it"),
};
const runs: Partial<Record<RunState, string>> = {
  running: t("It started"),
  waiting: t("It waits"),
  paused: t("It was paused"),
  succeeded: t("It ended well"),
  failed: t("It failed"),
  cancelled: t("It was cancelled"),
};
const steps: Partial<Record<StepState, string>> = {
  failed: t("Its step {step} failed"),
  waiting: t("Its step {step} waits"),
};
const deployments: Record<string, string> = {
  in_progress: t("It is on its way"),
  approval: t("It waits for approval"),
  waiting: t("It waits for its turn"),
  paused: t("It was paused"),
  live: t("It is live"),
  rolling_back: t("It is being rolled back"),
  rolled_back: t("It was rolled back"),
  failed: t("It failed"),
  replaced: t("A later one took its place"),
  rejected: t("It was not approved"),
  withdrawn: t("It was withdrawn"),
};

/** The text, and what goes into it. `undefined` if there is nothing to say. */
type Line = (d: Data, c: Change) => string | undefined | [string, Record<string, ReactNode>];
const person = (id: unknown) => <Who id={String(id)} />;
const word = (x: unknown) => <span className="mono">{String(x)}</span>;

const lines: Record<string, Line> = {
  "access.given": (d) => {
    const to = d.to as unknown as { member?: string } | undefined;
    // What a whole team or everyone may do is not about one person.
    return to?.member ? [access[d.level as LevelName], { other: person(to.member) }] : t("{who} changed who may do what in it");
  },
  "agent.saved": (d) => (d.version === 1 ? t("{who} described what it does") : [t("{who} changed it, which made version {n}"), { n: d.version }]),
  "branch.moved": (d) => {
    const values = { branch: word(d.branch), commit: <Commit repo={String(d.repo)} id={String(d.to)} /> };
    if (!d.from) return [t("{who} created {branch} at {commit}"), values];
    return [d.rewritten ? t("{who} rewrote {branch}, which is now at {commit}") : t("{who} moved {branch} to {commit}"), values];
  },
  "branch.deleted": (d) => [t("{who} deleted {branch}"), { branch: word(d.branch) }],
  "tag.moved": (d) => [t("{who} set the tag {tag}"), { tag: word(d.tag) }],
  "tag.deleted": (d) => [t("{who} deleted the tag {tag}"), { tag: word(d.tag) }],
  "channel.archived": (d) => (d.archived ? t("{who} archived it") : t("{who} opened it again")),
  "channel.joined": (d) => [t("{other} joined"), { other: person(d.member) }],
  "channel.left": (d) => [t("{other} left"), { other: person(d.member) }],
  "check.finished": (d) => [d.passed ? t("{check} passed") : t("{check} failed"), { check: word(d.name) }],
  "check.received": (d) => (d.passed == null ? undefined : [d.passed ? t("{check} passed, says {who}") : t("{check} failed, says {who}"), { check: word(d.name) }]),
  "claim.disputed": (d) => (d.disputed ? t("{who} disputes it") : t("{who} no longer disputes it")),
  "claim.reviewed": (d) => (d.holds ? t("{who} examined it, and it holds") : t("{who} examined it, and it does not hold")),
  "claim.standing_changed": (d) => {
    const [before, after] = [d.before, d.after] as unknown as { supported?: boolean; failing?: boolean }[];
    if (after?.failing && !before?.failing) return t("Evidence speaks against a claim now");
    if (after?.supported !== before?.supported) return after?.supported ? t("Evidence supports a claim now") : t("Evidence no longer supports a claim");
    return undefined;
  },
  "connection.used": (d) => [t("{other} used {tool}"), { other: person(d.member), tool: word(d.tool) }],
  "cycle.ended": (d) => [t("It ended, and {n} unfinished tickets went on to the next"), { n: d.rolled_over }],
  "deployment.moved": (d) => deployments[String(d.state)],
  "deployment.went_on": () => undefined,
  "document.archived": (d) => (d.archived ? t("{who} put it away") : t("{who} brought it back")),
  "document.comment_resolved": (d) => (d.resolved ? t("{who} settled a comment") : t("{who} opened a comment again")),
  "evidence.arrived": (d) => [Number(d.failed) > 0 ? t("{tool} ran, and {n} failed") : t("{tool} ran, and nothing failed"), { tool: word(d.tool), n: d.failed }],
  "invitation.accepted": (d) => [t("{other} accepted an invitation"), { other: person(d.member) }],
  "invitation.sent": () => t("{who} invited someone"),
  "member.added": (d, c) => [c.route === "system" || c.by === d.member ? t("{other} joined") : t("{who} added {other}"), { other: person(d.member) }],
  "member.removed": (d) => [t("{other} left or was removed"), { other: person(d.member) }],
  "member.role_changed": (d) => [t("{who} gave {other} another role"), { other: person(d.member) }],
  // A comment on a pull request has a change of its own.
  "message.posted": (d) => (String(d.conversation).startsWith("pull:") ? undefined : t("{who} wrote")),
  "message.became": () => t("{who} made something from a message"),
  "moderation.hidden": (d) => (d.hidden ? t("{who} hid it") : t("{who} showed it again")),
  "moderation.limited": (d) => (d.until ? t("{who} limited for a while who can take part") : t("Everyone can take part again")),
  "moderation.locked": (d) => (d.locked ? t("{who} locked it") : t("{who} opened it for everyone again")),
  "preview.changed": (d) => (d.state === "open" ? t("It is open") : d.state === "stopping" ? t("It is stopping") : d.state === "closed" ? t("It was closed") : undefined),
  "project.ended": (d) => (d.state === "cancelled" ? t("{who} cancelled it") : t("{who} finished it")),
  "proposal.created": () => t("{who} created its tickets"),
  "publishing.changed": (d) => (d.allowed ? t("{who} let a workflow publish what it reads here") : t("{who} stopped a workflow from publishing what it reads here")),
  "queue.tested": (d) => (d.passed ? undefined : [t("A combined version failed at {commit}"), { commit: <span className="mono">{short(String(d.commit))}</span> }]),
  "queue.unreliable_check": (d) => [t("{check} failed and then passed on the same contents"), { check: word(d.check) }],
  "repository.arrived": (d) => (d.arrived ? t("It is here") : t("It could not be taken over")),
  "repository.transfer_offered": (d) => (d.open ? t("{who} offered it to another organization") : t("{who} took back that offer")),
  "rule.changed": (d) => (d.ended ? t("{who} ended it") : d.version === 1 ? t("{who} set it") : t("{who} changed or confirmed it")),
  "rule.proposal_closed": (d) => (d.agreed ? t("{who} agreed to it") : t("{who} declined it or took it back")),
  "rule.questioned": (d) => (d.answered ? t("{who} answered a question about it") : t("{who} asked about it")),
  "run.changed": (d) => runs[d.state as RunState],
  "run.finished": (d) => runs[d.state as RunState],
  "step.changed": (d) => {
    const text = steps[d.state as StepState];
    return text && [text, { step: word(d.step) }];
  },
  "team.joined": (d) => [t("{other} joined"), { other: person(d.member) }],
  "team.left": (d) => [t("{other} left"), { other: person(d.member) }],
  "team.placed": (d) => [t("{who} put it inside {team}"), { team: <Reference subject={`team:${d.inside}`} /> }],
  "team.taken_out": (d) => [t("{who} took it out of {team}"), { team: <Reference subject={`team:${d.out_of}`} /> }],
  "test.set_aside": (d) => [t("{who} set failures of {step} aside for a while"), { step: word(d.step) }],
  "test.taken_back": (d) => [t("{who} made failures of {step} count again"), { step: word(d.step) }],
  "test.unreliable": (d) => [t("{step} passed and failed on the same contents"), { step: word(d.step) }],
  "workflow.accepted": (d) => [t("{who} accepted version {n}"), { n: d.version }],
  "workflow.broke": (d) => [t("Its step {step} began to fail"), { step: word(d.step) }],
  "workflow.declined": (d) => [t("{who} declined version {n}"), { n: d.version }],
  "workflow.saved": (d) => (d.version === 1 ? t("{who} created it") : [t("{who} saved version {n}"), { n: d.version }]),
  "workflow.taken_over": (d) => [t("{other} answers for it now"), { other: person(d.owner) }],
  "workflow.works_again": (d) => [t("Its step {step} works again"), { step: word(d.step) }],
};

/** The sentence for a change that its own area says nothing about, and if it names who did it. */
export function line(c: Change): { sentence: ReactNode; named: boolean } | undefined {
  const own = lines[c.kind];
  const what = own ? own(c.data as Data, c) : c.kind in said ? said[c.kind] : t(events[c.kind] ?? c.kind);
  if (!what) return undefined;
  const [text, values] = typeof what === "string" ? [what, {}] : what;
  const who = c.route === "system" ? t("Plumbline") : <By of={{ member: c.by, client: c.client ?? null, run: null }} />;
  return { sentence: Children.toArray(fill(text, { who, ...values })), named: text.includes("{who}") };
}

/** What happened to a part of a piece of work, such as its pull request, named so that it is not taken for the work itself. */
export function ofPart(c: Change, whole: string, sentence: ReactNode | undefined): { sentence: ReactNode; named: boolean } | undefined {
  const kind = c.subject.split(":")[0];
  if (c.subject === whole || (kind !== "pull" && kind !== "decision")) return undefined;
  const d = c.data as Data;
  const who = c.route === "system" ? t("Plumbline") : <By of={{ member: c.by, client: c.client ?? null, run: null }} />;
  if (kind === "decision") {
    const question = <Reference subject={c.subject} plain whenNear />;
    const text = asked(c.kind);
    return text ? { sentence: Children.toArray(fill(text, { who, question })), named: text.includes("{who}") } : undefined;
  }
  const pull = <Link to={`/pulls/${c.subject.slice("pull:".length)}`}>{t("pull request #{n}", { n: c.subject.slice("pull:".length) })}</Link>;
  if (c.kind === "pull.created") return { sentence: rich("{who} opened {pull}", { who, pull }), named: true };
  if (c.kind === "pull.merged") return d.automatic ? { sentence: rich("Merged by itself: {pull}", { pull }), named: false } : { sentence: rich("{who} merged {pull}", { who, pull }), named: true };
  return sentence === undefined ? { sentence: undefined, named: false } : { sentence: rich("{what} ({pull})", { what: <span key="what">{sentence}</span>, pull }), named: true };
}
/** The same as on a line of its own, with what was asked. */
function asked(kind: string): string | undefined {
  switch (kind) {
    case "decision.asked":
      return t("{who} asked: {question}");
    case "decision.answered":
      return t("{who} decided: {question}");
    case "decision.heard":
      return t("{who} read the answer: {question}");
    case "decision.expired":
      return t("Nobody answered in time: {question}");
    case "decision.taken":
      return t("{who} takes care of a question: {question}");
    case "decision.handed":
      return t("A question went to someone else: {question}");
    case "decision.withdrawn":
      return t("{who} withdrew a question: {question}");
    default:
      return undefined;
  }
}

/**
 * What only keeps the books is not asked for, so that a page is full of what does say something.
 * What happens to someone's own drafts and reading is among it. Those are matched and not named,
 * because operations have the same names, and the reference would say that this page uses them.
 */
const quiet = (kind: string) => said[kind] === null || /^chat\.(read|draft)$|^deployment\.went_on$|^pull\.(tried|needs_work)$/.test(kind);
export const kinds = Object.keys(events).filter((k) => !quiet(k));
