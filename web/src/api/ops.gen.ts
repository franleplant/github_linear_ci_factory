// Written by `cargo xtask generate` from the operation registry. Do not edit.

export type ActionName = "view" | "comment" | "view_transcript" | "edit" | "approve" | "start_workflow" | "answer_decision" | "accept_untrusted" | "change_workflow" | "manage_secrets" | "control_runs" | "change_policy" | "accept_rule_change";
/** Who is asking, and every limit their authority passed through on the way here. */
export type Actor = {
  /** The person who asked an agent to do this. The agent then cannot do what they could not (FAC-26), unless its workflow offers the action to people like them, in which case the workflow leaves this empty and records who asked in the run. */
  asked_by?: string | null;
  /** From the token, the workflow and the run. */
  caps?: (Caps)[];
  /** The program acting for the member, if it is not themselves: a [`Client`]. */
  client?: string | null;
  /** The person confirmed this themselves with their own sign-in (ACC-11). Never set for a token, a connected client or an agent. */
  in_person?: boolean;
  /** Empty for someone who has not signed in. */
  member: string;
  /** `web`, `mcp`, `api`, `cli`, `git`, `run`, or `system`. */
  route: string;
  /** The run this came from (ACC-5). */
  run?: string | null;
  /** This run has executed or read untrusted content, so what it produces is untrusted (ACC-14). */
  untrusted?: boolean;
};
/** Whether approvals by agents count. One that a program gives with a person's access token is not the person's own, so it counts like an agent's (ACC-11). */
export type AgentApprovals = "never" | "always" | {
  within: (string)[];
};
export type ApprovalGiven = {
  /** They asked for the work or sponsor it, which is allowed but worth knowing. */
  asked_for_it?: boolean;
  by: Author;
  review: number;
};
/** One command, with what it did. */
export type AuditEntry = {
  /** Milliseconds since 1970. */
  at: number;
  by: Author;
  events: (Event)[];
  /** Covers this record and, through `previous`, all before it. */
  hash: string;
  /** Other events of the same command are in places you cannot see. */
  hidden: number;
  operation: string;
  previous: string;
  /** `web`, `mcp`, `api`, `cli`, `git`, `run`, or `system`. */
  route: string;
  /** Its position in the organization's log. */
  seq: number;
};
/** Who did something, to keep on what they made and show beside it. */
export type Author = {
  /** The program that did it for them. It is then shown as done by that program, and never as written by the person (ACC-11). */
  client?: string | null;
  member: string;
  /** The run it came from (ACC-5). */
  run?: string | null;
};
/** Someone asked for it to merge as soon as it is ready (PR-15). */
export type Auto = {
  at: number;
  /** With all their limits, because it is still them who merges. */
  by: Actor;
};
export type Branch = {
  commit: Oid;
  /** It is where people start, and where pull requests go if nobody says otherwise. */
  default: boolean;
  /** Milliseconds since 1970. */
  moved_at: number;
  moved_by: string;
  name: string;
  /** Rules decide what can go into it. */
  protected: boolean;
};
/** What a rule asks of the branches it covers. Several rules can cover one branch, and then all of them hold. */
export type BranchRule = {
  allow_delete?: boolean;
  /** Let a push take commits off the branch. */
  allow_rewrite?: boolean;
  /** How many approvals a pull request needs. */
  approvals?: number;
  /** Who may merge without the approvals or evidence, or ahead of others in the queue, giving a reason. Nobody can merge without the checks. */
  bypass?: (Subject)[];
  /** Checks that have to pass on exactly the contents the branch would have. */
  checks?: (string)[];
  evidence?: (EvidenceDemand)[];
  /** No merge commits. */
  linear?: boolean;
  /** Left out: squash where merge commits are not allowed, and a merge commit elsewhere. Where several rules say, the one set last counts. */
  method?: Method | null;
  /** The branches it covers: a name, or a pattern such as `release/*`. */
  pattern: string;
  push?: MayPush;
  /** The merge queue is the only way in. */
  queue?: boolean;
  /** Say what it would have refused, and refuse nothing. */
  report_only?: boolean;
  review?: ReviewRules;
};
/** A ticket without its texts, for lists. */
export type Brief = {
  assignee?: string | null;
  category: Category;
  closed_at?: number | null;
  created_at: number;
  /** How many acceptance criteria it has, and how many are supported by evidence. */
  criteria: number;
  cycle?: string | null;
  due?: string | null;
  estimate?: number | null;
  fields: Record<string, never>;
  holder?: string | null;
  id: string;
  labels: (string)[];
  milestone?: string | null;
  parent?: string | null;
  priority: number;
  project?: string | null;
  /** Not to be started before this time, set on it or on a parent. */
  put_off?: number | null;
  /** It can be started now. */
  ready: boolean;
  rolled_over: number;
  start?: string | null;
  status: string;
  supported: number;
  team: string;
  title: string;
  type: string;
  updated_at: number;
  /** It waits on something unfinished. */
  waiting: boolean;
};
/** Someone whom the rules name let it through without approvals or evidence. */
export type Bypass = {
  by: string;
  reason: string;
};
export type CancelIn = {
  /** Needed when you hold it. */
  epoch?: number | null;
  reason: string;
  ticket: string;
};
/** A limit on what a token or a run may do, whoever is behind it. */
export type Caps = {
  /** The limit for places not listed in `places`. */
  elsewhere: LevelName;
  /** The only operations allowed: names such as `tickets.claim`, or `tickets.*` for a whole area. Every operation, if left out. */
  operations?: (string)[] | null;
  places: Record<string, LevelName>;
};
/** The fixed categories. A team's own statuses each belong to one (PLAN-1). */
export type Category = "triage" | "backlog" | "not_started" | "in_progress" | "in_review" | "done" | "cancelled" | "duplicate";
/** One change to tickets. Wherever a ticket is named, `$name` means one created earlier in the same list. */
export type Change = {
  create: NewTicket;
} | {
  update: UpdateIn;
} | {
  link: LinkIn;
} | {
  unlink: LinkIn;
} | {
  put_off: PutOffIn;
} | {
  set_status: SetStatusIn;
} | {
  cancel: CancelIn;
} | {
  reopen: Which;
};
export type CommitView = {
  /** Milliseconds since 1970, as the commit says. */
  at: number;
  /** As the commit says. Nobody checks this. */
  author: string;
  id: Oid;
  message: string;
  /** The member who pushed it, if known. */
  pushed_by?: Contributor | null;
  title: string;
};
/** An edit that could not be combined with what others did meanwhile. Neither is lost. */
export type Conflict = {
  at: number;
  /** Who made it. */
  by: string;
  /** The field, or `link` for a link that would close a circle. */
  field: string;
  id: string;
  origin: Origin;
  team: string;
  /** What the edit made offline says. */
  theirs: unknown;
  ticket: string;
  /** Why it was held back. */
  why: string;
};
/** Someone who made commits of a change, and the run they made them in. */
export type Contributor = {
  /** Who asked them to. */
  asked_by?: string | null;
  member: string;
  run?: string | null;
};
export type Copied = {
  blocked_by: (string)[];
  /** Links that hold nothing up: the kind, and the other ticket. */
  relations: ((unknown)[])[];
  ticket: Ticket;
};
/** An approval, and whether it counts. */
export type Counted = {
  /** They asked for the work or sponsor it. */
  asked_for_it: boolean;
  by: Author;
  /** Why it does not count for at least one rule. Absent if it counts for all. */
  not?: Discounted | null;
  review: number;
};
/** What can be set on a ticket, whether new or not. What is left out stays as it is. */
export type CreateIn = {
  /** A member's identifier. Someone who only assigns a ticket does not hold it. */
  assignee?: string | null;
  /** Accepted but not wanted yet, so not ready. */
  backlog?: boolean;
  /** Tickets that have to finish before this one can start. */
  blocked_by?: (string)[];
  /** All of its acceptance criteria, one sentence each. Those whose words do not change keep their evidence. */
  criteria?: (string)[] | null;
  cycle?: string | null;
  description?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  estimate?: number | null;
  /** The team's own fields. `null` clears one. */
  fields?: Record<string, never> | null;
  /** The ticket someone was working on when they found this. Worked out from what you hold if left out. */
  found_while?: string | null;
  /** All of its labels. */
  labels?: (string)[] | null;
  milestone?: string | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs?: (string)[] | null;
  /** The ticket this is a part of. */
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority?: number | null;
  project?: string | null;
  /** What the ticket asks of its criteria before it is done. */
  proof?: Proof | null;
  /** Repositories the work is in. */
  repositories?: (string)[] | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  team: string;
  /** Yours alone for this many hours, then removed, leaving a line on the parent, which it needs. For an agent's own steps. */
  temporary_hours?: number | null;
  title: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type?: string | null;
  /** It has nothing to do with the ticket you hold. */
  unrelated?: boolean;
};
/** One thing that has to be true for the ticket to be done. It becomes a claim on the pull request that addresses it (TKT-3). */
export type Criterion = {
  /** An independent reviewer accepted that the evidence matches it (EV-26). */
  accepted?: boolean;
  id: string;
  /** Current evidence supports it (EV-4). */
  supported?: boolean;
  text: string;
};
/** Repeating cycles (PLAN-5). */
export type CyclePlan = {
  /** How much fits, in estimates, or in tickets where they have none. */
  capacity?: number | null;
  /** The first day of a cycle. Those after follow without a gap. */
  first_day: string;
  /** 1 to 8. */
  weeks: number;
};
/** Why an approval does not count. */
export type Discounted = "no_write" | "contributed" | "took_part" | "agent" | "same_sponsor" | "asked" | "outdated";
/** What a fact said before it was corrected. */
export type Earlier = {
  at: number;
  by: string;
  text: string;
};
/** Something done to a ticket without a connection. */
export type Edit = {
  create: {
  new: CreateIn;
  ticket: string;
};
} | {
  update: {
  change: UpdateIn;
};
} | {
  link: {
  link: LinkIn;
};
} | {
  unlink: {
  link: LinkIn;
};
};
/** Something that happened. Workflows can start from any of these (WF-2), the screen and MCP clients follow them (MCP-11), and history is made of them (G13). */
export type Event = {
  /** It belongs in the audit log (ACC-8). */
  audited?: boolean;
  /** References and small fields only, never text people wrote. */
  data: unknown;
  /** Such as `ticket.claimed`. */
  kind: string;
  /** Who can see it: anyone who can read this place. */
  scope: Scope;
  /** The object it happened to, such as `ticket:k3f9`. */
  subject: string;
  /** Its cause is not to be relied on: someone who cannot write there, an outside service, or a run that had executed or read untrusted content (ACC-14). */
  untrusted?: boolean;
};
/** Evidence a change has to come with (EV-21). */
export type EvidenceDemand = {
  /** At least one claim supported at this level or a stronger one. */
  at_least: Strength;
  /** Changes to paths these patterns cover, such as `billing/**`. All changes, if empty. */
  paths?: (string)[];
};
export type FieldDef = {
  id: string;
  name: string;
  options?: (string)[];
  type: FieldType;
};
export type FieldType = "text" | "number" | "flag" | "date" | "choice" | "member";
export type File = {
  at: number;
  by: string;
  /** SHA-256 of the contents. */
  hash: string;
  id: string;
  /** Such as `image/png`. Worked out from the contents, never taken from whoever uploaded it. */
  media: string;
  name: string;
  /** Whoever can read this place can read the file. Its uploader's own until it is used. */
  place: Scope;
  size: number;
};
/** What to leave out of a list. Everything given has to match. */
export type Filter = {
  assignee?: string | null;
  /** Only these categories. */
  categories?: (Category)[];
  cycle?: string | null;
  /** All of these labels. */
  labels?: (string)[];
  parent?: string | null;
  /** At least this urgent. 0 is urgent, 4 is lowest. */
  priority?: number | null;
  project?: string | null;
  /** Only what can be started now. */
  ready?: boolean;
  repository?: string | null;
  /** Only these of the team's statuses. */
  statuses?: (string)[];
  /** Words that are all in the title or description. */
  text?: string;
  /** Only these types. */
  types?: (string)[];
  /** Only tickets nobody is assigned to. */
  unassigned?: boolean;
  /** Only what waits on something. */
  waiting?: boolean;
};
export type Found = {
  at: number;
  by: string;
  /** When someone last said that it still holds, or corrected it. */
  confirmed_at: number;
  /** What it said before, latest first. */
  earlier: (Earlier)[];
  id: string;
  origin: Origin;
  /** The team or repository it is about. */
  place: Scope;
  retired?: Retired | null;
  /** Where it was learned, such as `ticket:k3f9` or `run:12`. */
  source?: string | null;
  text: string;
  /** It came from outside and nobody has accepted it. */
  untrusted: boolean;
};
/** Access given to a member or a team. */
export type Grant = {
  level: LevelName;
  scope: Scope;
  subject: Subject;
};
/** An event with when, by whom and where in the log it happened. */
export type Happened = {
  actor: Actor;
  at: number;
  event: Event;
  seq: number;
};
/** A time-limited hold on a ticket. */
export type Hold = {
  /** Quote this to act as the holder. It goes up each time the ticket is claimed. */
  epoch: number;
  holder: string;
  /** How long it lasts without a sign of life, in milliseconds. Absent if it does not run out. */
  length?: number | null;
  /** Milliseconds since 1970. Absent while the clock is stopped, or if the hold does not run out. */
  until?: number | null;
};
/** Whether people outside the organization can file tickets (PLAN-15). */
export type Intake = {
  /** Email to this address becomes a ticket. Absent to accept none. */
  email?: string | null;
  /** The public form is open. */
  form: boolean;
  /** Shown above the form. */
  introduction: string;
};
/** An open invitation to join. It works for whoever has its secret, or has shown that the email address is theirs. */
export type Invitation = {
  by: string;
  email?: string | null;
  /** Milliseconds since 1970. */
  expires: number;
  /** SHA-256 of the secret in its link. */
  hash?: string | null;
  id: string;
  level: LevelName;
  /** What they can also do once they join. */
  place?: Scope | null;
  role: RoleName;
};
/** How a pull request merged, kept for good (PR-17). */
export type Landed = {
  /** Milliseconds since 1970. */
  at: number;
  /** It merged by itself once it was ready. */
  automatic: boolean;
  /** Where the branch was. Reverting goes back over exactly this. */
  before: Oid;
  /** Who merged it, or asked for it to merge by itself. */
  by: Author;
  bypass?: Bypass | null;
  /** What the branch moved to. */
  commit: Oid;
  met: (MergeConditionMet)[];
  method: Method;
  /** The branch rules in force, each at its version. */
  rules: (RuleUsed)[];
};
/** Something that did not fit, or that a trusted run should not see by accident. */
export type LeftOut = {
  input: unknown;
  /** The operation that gets it, and what to send. */
  operation: string;
  /** How long it is, in characters. */
  size: number;
  what: string;
};
export type LevelName = "none" | "read" | "write" | "manage";
export type LinkIn = {
  /** Needed to close a ticket you hold as a duplicate. */
  epoch?: number | null;
  kind: LinkKind;
  other: string;
  ticket: string;
};
export type LinkKind = "blocked_by" | "child_of" | "duplicate_of" | "found_while" | "related_to" | "replaces" | "pull_request" | "run" | "decision";
/** A pull request in a list. */
export type Listed = {
  approvals: number;
  /** Changes were asked for and not answered yet. */
  changes_requested: boolean;
  pull: PullRequest;
  /** What its repository is called. */
  repo_name: string;
};
/** Who may push to a branch directly. Merging a pull request is not a push. */
export type MayPush = "managers" | "writers" | {
  only: (Subject)[];
} | "nobody";
export type Member = {
  /** The person's account, which is how they sign in. Agents have none. */
  account?: string | null;
  /** False once they left or were removed. They stay on record, because what they did does. */
  active: boolean;
  /** The agent or person that created this agent. An agent cannot raise one it created (ACC-12). */
  created_by?: string | null;
  id: string;
  kind: MemberKind;
  name: string;
  role: RoleName;
  /** The person or team accountable for an agent. While there is none, or they have left, the agent can do nothing (ACC-5). */
  sponsor?: Subject | null;
};
export type MemberCan = {
  change_role: boolean;
  edit: boolean;
  remove: boolean;
  sponsor: boolean;
};
export type MemberKind = "person" | "agent";
export type MergeCondition = {
  checks: {
  passed: (Passed)[];
  tree: Oid;
};
} | {
  approvals: {
  asked: number;
  given: (ApprovalGiven)[];
};
} | {
  evidence: {
  shown: (string)[];
};
} | {
  rules_accepted: {
  by: string;
};
} | {
  content_accepted: {
  by: string;
};
} | "queue";
/** How a condition for merging was met (PR-17). */
export type MergeConditionMet = {
  /** The branch rule that asked for it. Absent if it always applies. */
  rule?: string | null;
  /** Someone waived it instead. */
  waived?: boolean;
  what: MergeCondition;
};
/** What a merge would come to, as it was last worked out. It says nothing once either side moved. */
export type MergeTrial = {
  /** Where the two parted. */
  base?: Oid | null;
  /** A commit with those files, for checks to run on. */
  commit?: Oid | null;
  /** Files that both sides changed in ways that do not go together. */
  conflicts: (string)[];
  head: Oid;
  /** Where the target branch was. */
  onto: Oid;
  /** All the files as they would be. Absent if the two do not go together. */
  tree?: Oid | null;
};
/** How a pull request's commits are put on a branch (MQ-11). */
export type Method = "merge" | "squash" | "rebase";
/** One move, as asked for. */
export type Move = {
  /** Where it is now, as far as you know. Absent if it does not exist. The move is refused if it has moved since. */
  from?: Oid | null;
  /** In full, such as `refs/heads/main` or `refs/tags/v1`. */
  name: string;
  /** Where it should be. Absent to delete it. */
  to?: Oid | null;
};
export type Moved = {
  name: string;
  /** Why it was not moved, and what to do. Absent if it was. */
  refused?: Refusal | null;
};
/** One thing that is still needed. */
export type Needed = {
  /** Files, checks, or objects it is about. */
  about?: (string)[];
  resolve?: NeededAction | null;
  /** The branch rule that asks for it, if one does. */
  rule?: string | null;
  /** What is needed, in plain words. */
  text: string;
  waits: NeededFrom;
  what: NeededWhat;
  /** Whom it waits on, where that is known. */
  who?: (Subject)[];
};
/** The operation that settles it, and what to give it. */
export type NeededAction = {
  input: unknown;
  op: string;
};
/** Whose move it is. */
export type NeededFrom = "author" | "reviewers" | "checks" | "writer" | "manager" | "others";
export type NeededWhat = "draft" | "branch_gone" | "conflicts" | "changes_requested" | "check_failed" | "check_waiting" | "approvals" | "evidence" | "rules" | "untrusted" | "before" | "nothing_to_merge" | "commits" | "queue";
/** A ticket to create as part of something larger. */
export type NewTicket = {
  /** A member's identifier. Someone who only assigns a ticket does not hold it. */
  assignee?: string | null;
  backlog?: boolean;
  blocked_by?: (string)[];
  /** All of its acceptance criteria, one sentence each. Those whose words do not change keep their evidence. */
  criteria?: (string)[] | null;
  cycle?: string | null;
  description?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  estimate?: number | null;
  /** The team's own fields. `null` clears one. */
  fields?: Record<string, never> | null;
  /** All of its labels. */
  labels?: (string)[] | null;
  milestone?: string | null;
  /** What to call it in the changes after this one, as `$name`. */
  name?: string | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs?: (string)[] | null;
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority?: number | null;
  project?: string | null;
  /** What the ticket asks of its criteria before it is done. */
  proof?: Proof | null;
  /** Repositories the work is in. */
  repositories?: (string)[] | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** The team of the request, if left out. */
  team?: string | null;
  title: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type?: string | null;
};
/** What the holder leaves for whoever comes next (TKT-13). */
export type Note = {
  at: number;
  author: string;
  /** What was learned, including what did not work. */
  findings: string;
  /** What to do next. */
  next: string;
  origin: Origin;
  /** What has been done. */
  progress: string;
  seq: number;
  team: string;
  ticket: string;
};
/** A Git object identifier: 40 hexadecimal digits. */
export type Oid = string;
/** Where one piece of content came from. Made by [`crate::Tx::origin`], and kept beside the content. */
export type Origin = {
  /** Identifies the exact content, which is what someone accepts. */
  hash: string;
  /** Absent when it was trusted from the start. */
  untrusted?: Untrusted | null;
};
/** Something to fill in when the template is used. Texts have it as `{{name}}`. */
export type Parameter = {
  about?: string;
  /** Used when nothing is given. Without one, it has to be given. */
  default?: string | null;
  name: string;
};
export type Passed = {
  check: string;
  run: string;
};
/** A place and its visibility. */
export type Place = {
  name: string;
  scope: Scope;
  visibility: VisibilityName;
};
/** What a ticket asks of its acceptance criteria before it is done. */
export type Proof = "none" | "supported" | "accepted";
export type Proposal = {
  asked_at: number;
  asked_by: string;
  changes: (Change)[];
  goal: string;
  id: string;
  origin: Origin;
  /** What to know when judging it, such as what was left out and why. */
  remarks: string;
  state: ProposalState;
  team: string;
  /** The ticket to break up. What is created becomes part of it. */
  ticket?: string | null;
  /** The tickets it became. */
  tickets: (string)[];
  /** Who should write it. Anyone can, if left out. */
  writer?: string | null;
  written_at?: number | null;
  /** Who wrote or edited it last. */
  written_by?: string | null;
};
export type ProposalState = "created" | "dropped" | "asked" | "written";
/** What tickets need to know about a pull request, reported by its area like [`Outside`]. */
export type Pull = {
  /** Pull requests it comes after, including those below it in a stack. */
  after: (string)[];
  branch: string;
  /** Tickets it closes. */
  closes: (string)[];
  /** Someone with write access opened it, or accepted its links. Until then they count for nothing. */
  counts: boolean;
  id: string;
  /** The log position at which it merged. Kept here too. */
  merged?: number | null;
  /** Something in PR-4 waits on its author (TKT-24). */
  needs_work: boolean;
  /** The place of its repository. */
  scope: Scope;
  state: PullState;
  title: string;
  /** Since when it has waited only on others. Kept here, whatever is reported. */
  waiting_since?: number | null;
};
/** A branch, which can be in a fork. */
export type PullBranch = {
  branch: string;
  repo: string;
};
/** A proposed change to a branch. */
export type PullRequest = {
  /** Pull requests that have to merge first. */
  after: (number)[];
  /** Who asked the author for it. */
  asked_by?: string | null;
  author: Author;
  auto?: Auto | null;
  closed_at?: number | null;
  /** Tickets it closes when it merges. */
  closes: (string)[];
  /** Whether the commits can be relied on (ACC-14). */
  content: Origin;
  /** Everyone whose commits it has or had. */
  contributors: (Contributor)[];
  /** Milliseconds since 1970. */
  created_at: number;
  /** The last commit when the description was written or confirmed. */
  described: Oid;
  /** What was asked and what this changes, in plain words. */
  description: string;
  from: PullBranch;
  /** The last commit of the change. */
  head: Oid;
  /** Counts up through the organization. */
  id: number;
  /** The branch it goes into. */
  into: string;
  landed?: Landed | null;
  /** Someone with write access stands behind those links. */
  links_count: boolean;
  /** Something it still needs waits on its author (TKT-24), as of the last look. */
  needs_work: boolean;
  origin: Origin;
  /** The repository it goes into. */
  repo: string;
  /** The merged pull request that this one takes back. */
  reverts?: number | null;
  reviewers: (ReviewAsked)[];
  rules_accepted?: RulesAccepted | null;
  state: PullRequestState;
  title: string;
  trial?: MergeTrial | null;
  updated_at: number;
  /** How many versions there have been. */
  versions: number;
};
export type PullRequestState = "draft" | "open" | "merged" | "closed" | "queued";
export type PullState = "draft" | "open" | "queued" | "merged" | "closed";
/** The commits of a pull request at one time (PR-5). */
export type PullVersion = {
  /** Milliseconds since 1970. */
  at: number;
  /** Where it left the target branch, as that was then. */
  base?: Oid | null;
  by: Author;
  head: Oid;
  /** Counts from 1. */
  number: number;
  pull: number;
  repo: string;
  why: VersionWhy;
};
export type PutOffIn = {
  ticket: string;
  /** Milliseconds since 1970. Leave it out to take the date away. */
  until?: number | null;
};
/** Why someone has the level they have, one step for each thing that decided it (ACC-7). */
export type Reason = "role" | "visibility" | "given" | "team" | "own" | "not_member" | "nothing" | "sponsor" | "paused" | "asked_by" | "limit";
/** Why something was not done, in words the person or agent asking can act on (MCP-8). */
export type Refusal = {
  code: RefusalCode;
  /** Facts behind the message, such as who holds the ticket. */
  detail?: unknown;
  /** What is wrong and what to do instead. */
  message: string;
};
export type RefusalCode = "forbidden" | "invalid" | "not_found" | "conflict" | "stale" | "key_reused" | "sign_in" | "needs_person";
export type Related = {
  kind: RelationKind;
  /** The link is from this ticket to the other. Otherwise it is the other way round. */
  outgoing: boolean;
  ticket: Brief;
};
/** A link that carries information and holds nothing up. */
export type RelationKind = "related_to" | "found_while" | "replaces" | "duplicates";
export type RepoState = "active" | "archived" | "deleted";
/** A repository, and what you can do in it. */
export type RepoView = {
  /** Your own level: `read`, `write` or `manage`. */
  access: LevelName;
  /** Milliseconds since 1970. */
  created_at: number;
  created_by: string;
  default_branch: string;
  description: string;
  /** Whether anything has been pushed yet. */
  empty: boolean;
  /** Never changes, unlike the name. */
  id: string;
  name: string;
  state: RepoState;
  visibility: VisibilityName;
};
export type Retired = {
  at: number;
  by: string;
  /** Why it no longer holds. */
  reason: string;
};
/** What a reviewer said, about which version, having seen which evidence. */
export type Review = {
  /** The author asked for another look since. */
  answered: boolean;
  /** Milliseconds since 1970. */
  at: number;
  by: Author;
  /** The evidence that was on the pull request. */
  evidence: (string)[];
  head: Oid;
  /** The log position it was given at. */
  id: number;
  /** The person confirmed it with their own sign-in. */
  in_person: boolean;
  origin: Origin;
  pull: number;
  repo: string;
  set_aside?: SetAside | null;
  text: string;
  verdict: Verdict;
  version: number;
};
/** Someone who was asked to review. */
export type ReviewAsked = {
  /** Milliseconds since 1970. */
  at: number;
  by: string;
  who: Subject;
};
/** Which approvals count, and what else has to be settled in review (PR-5, PR-6, PR-11). */
export type ReviewRules = {
  agents?: AgentApprovals;
  /** A pull request that merges by itself may contain what nobody with write access accepted. It will then run with this branch's secrets (ACC-14). */
  allow_untrusted?: boolean;
  /** An approval goes on counting after new commits. */
  keep?: boolean;
  /** Approvals by those who asked for the work or sponsor it do not count. */
  not_by_askers?: boolean;
  /** Agents with the same sponsor count as independent of each other and of their sponsor. */
  same_sponsor?: boolean;
  /** Threads begun by people have to be resolved. */
  threads?: boolean;
};
export type RoleName = "owner" | "admin" | "member" | "guest" | "outsider";
/** A rule as it is kept. Every version stays, so that a merge can always show what it was judged by (PR-17). */
export type Rule = {
  allow_delete?: boolean;
  /** Let a push take commits off the branch. */
  allow_rewrite?: boolean;
  /** How many approvals a pull request needs. */
  approvals?: number;
  /** Who may merge without the approvals or evidence, or ahead of others in the queue, giving a reason. Nobody can merge without the checks. */
  bypass?: (Subject)[];
  /** Checks that have to pass on exactly the contents the branch would have. */
  checks?: (string)[];
  evidence?: (EvidenceDemand)[];
  id: string;
  /** No merge commits. */
  linear?: boolean;
  /** Left out: squash where merge commits are not allowed, and a merge commit elsewhere. Where several rules say, the one set last counts. */
  method?: Method | null;
  /** The branches it covers: a name, or a pattern such as `release/*`. */
  pattern: string;
  push?: MayPush;
  /** The merge queue is the only way in. */
  queue?: boolean;
  /** This version ended the rule. */
  removed?: boolean;
  repo: string;
  /** Say what it would have refused, and refuse nothing. */
  report_only?: boolean;
  review?: ReviewRules;
  /** Milliseconds since 1970. */
  set_at: number;
  set_by: string;
  /** Goes up by one with each change. */
  version: number;
};
export type RuleUsed = {
  id: string;
  version: number;
};
/** A person who manages the repository accepted what this change does to how changes are judged. */
export type RulesAccepted = {
  at: number;
  by: string;
  head: Oid;
};
/** A place with its own access: `org`, `team:…`, `repo:…`, `channel:…`, `member:…`. Everything stored is in exactly one, and access is never set on anything smaller. */
export type Scope = string;
export type Section = {
  /** Where it comes from, such as `ticket:k3f9`. */
  from: string;
  text: string;
  title: string;
};
/** It no longer holds anything up, and no longer counts. */
export type SetAside = {
  at: number;
  by: string;
  reason: string;
};
export type SetStatusIn = {
  /** Needed when you hold it. */
  epoch?: number | null;
  /** Needed to set it to done while something is missing. */
  reason?: string | null;
  status: string;
  ticket: string;
};
/** A wait, as shown to someone. */
export type Shown = {
  id: string;
  /** `ticket`, `pull_request`, `run`, or `decision`. */
  kind: string;
  /** The parent that the wait comes from, if it is not the ticket's own. */
  through?: string | null;
  title: string;
};
export type StatusDef = {
  category: Category;
  /** Lower case, such as `ready_for_design`. Permanent, unlike the name. */
  id: string;
  name: string;
};
export type Step = {
  level: LevelName;
  reason: Reason;
  /** The team, sponsor or person it comes through. */
  through?: Subject | null;
};
/** What is left of a temporary ticket on its parent once it is removed. */
export type StepDone = {
  category: Category;
  /** What was learned or done, from its last note. */
  outcome: string;
  parent: string;
  removed_at: number;
  team: string;
  ticket: string;
  title: string;
};
/** How strong evidence has to be, strongest first (EV-4). */
export type Strength = "proved" | "checked_within_limits" | "tested" | "demonstrated" | "reviewed" | "asserted";
export type Subject = {
  member: string;
} | {
  team: string;
};
export type TagView = {
  /** Milliseconds since 1970. */
  moved_at: number;
  moved_by: string;
  name: string;
  /** A commit, or a tag object that says more about one. */
  target: Oid;
};
/** How soon some tickets must be answered or resolved (PLAN-12). */
export type Target = {
  /** Someone has to take it within this many hours. */
  answer_hours?: number | null;
  /** Only tickets of this type. */
  kind?: string | null;
  /** Only tickets with this label. */
  label?: string | null;
  name: string;
  /** Applies to tickets at least this urgent. 0 is urgent, 4 is lowest. */
  priority?: number;
  /** It has to be closed within this many hours. */
  resolve_hours?: number | null;
};
export type Template = {
  about: string;
  changed_at: number;
  changed_by: string;
  changes: (Change)[];
  id: string;
  name: string;
  origin: Origin;
  parameters: (Parameter)[];
  team: string;
};
export type Ticket = {
  assignee?: string | null;
  category: Category;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
  /** How many times it has been claimed. */
  claims: number;
  closed_at?: number | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  created_at: number;
  created_by: string;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  criteria: (Criterion)[];
  cycle?: string | null;
  description: string;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  duplicate_of?: string | null;
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** The team's own fields. */
  fields: Record<string, never>;
  hold?: Hold | null;
  /** The status to go back to when a hold ends. */
  home?: string;
  id: string;
  labels: (string)[];
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  milestone?: string | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  project?: string | null;
  proof: Proof;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** One of the team's statuses, within the category. */
  status: string;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  team: string;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  title: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  updated_at: number;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
};
/** What is shown of a token. Its secret is never kept. */
export type TokenInfo = {
  caps: (Caps)[];
  /** Names the token, here and beside everything done with it. */
  client: string;
  created: number;
  /** Milliseconds since 1970, as are the others. */
  expires?: number | null;
  /** To within five minutes. */
  last_used?: number | null;
  /** Whom it signs in as. */
  member: string;
  name: string;
};
export type TypeDef = {
  id: string;
  name: string;
};
/** Why content is untrusted. */
export type Untrusted = "author" | "run" | "outside";
/** What can be set on a ticket, whether new or not. What is left out stays as it is. */
export type UpdateIn = {
  /** A member's identifier. Someone who only assigns a ticket does not hold it. */
  assignee?: string | null;
  /** Fields to empty: `assignee`, `estimate`, `start`, `due`, `project`, `milestone`, or `cycle`. */
  clear?: (string)[];
  /** All of its acceptance criteria, one sentence each. Those whose words do not change keep their evidence. */
  criteria?: (string)[] | null;
  cycle?: string | null;
  description?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  estimate?: number | null;
  /** The team's own fields. `null` clears one. */
  fields?: Record<string, never> | null;
  /** All of its labels. */
  labels?: (string)[] | null;
  milestone?: string | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs?: (string)[] | null;
  /** 0 is urgent, 4 is lowest. */
  priority?: number | null;
  project?: string | null;
  /** What the ticket asks of its criteria before it is done. */
  proof?: Proof | null;
  /** Repositories the work is in. */
  repositories?: (string)[] | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  ticket: string;
  title?: string | null;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type?: string | null;
};
export type Verdict = "approve" | "request_changes" | "comment";
export type VersionWhy = "opened" | "pushed" | "rewritten" | "reopened";
export type VisibilityName = "public" | "organization" | "private" | "sealed";
export type Which = {
  ticket: string;
};

export interface Ops {
  /** Creates an agent with a sponsor, or adds a person who will sign in later. To invite a person, use access.invite. */
  "access.add_member": { input: {
  /** What the agent is for. */
  about?: string;
  kind: MemberKind;
  name: string;
  /** `member` if left out. Only an owner can appoint owners and administrators. */
  role?: RoleName | null;
  /** The person or team accountable for an agent. You, if left out. */
  sponsor?: Subject | null;
}; output: {
  /** The person's account, which is how they sign in. Agents have none. */
  account?: string | null;
  /** False once they left or were removed. They stay on record, because what they did does. */
  active: boolean;
  /** The agent or person that created this agent. An agent cannot raise one it created (ACC-12). */
  created_by?: string | null;
  id: string;
  kind: MemberKind;
  name: string;
  role: RoleName;
  /** The person or team accountable for an agent. While there is none, or they have left, the agent can do nothing (ACC-5). */
  sponsor?: Subject | null;
} };
  /** Puts a member in a team, with everything the team can reach. */
  "access.add_to_team": { input: {
  member: string;
  team: string;
}; output: {
  member: string;
  team: string;
} };
  /** Creates a token for signing in from a program, limited to what you choose. It never does more than the member can, and what it does is shown as done by it. */
  "access.add_token": { input: {
  /** What it is limited to. Everything the member can do, if left out. */
  caps?: Caps | null;
  /** Milliseconds since 1970. */
  expires?: number | null;
  /** SHA-256, in lower-case hexadecimal, of a random secret of at least 32 bytes. Whoever makes the token keeps the secret. Plumbline never sees it. */
  hash: string;
  /** The member it signs in as: you, or an agent you answer for. You, if left out. */
  member?: string | null;
  name: string;
}; output: {
  caps: (Caps)[];
  /** Names the token, here and beside everything done with it. */
  client: string;
  created: number;
  /** Milliseconds since 1970, as are the others. */
  expires?: number | null;
  /** To within five minutes. */
  last_used?: number | null;
  /** Whom it signs in as. */
  member: string;
  name: string;
} };
  /** Who changed access, policy, secrets and members, when and through which route, newest first. For administrators. Follow `next` to export all of it. */
  "access.audit": { input: {
  /** The `next` value of the page before. */
  before?: number | null;
  /** The start of the event's name, such as `access.` or `token.revoked`. */
  event?: string | null;
  /** Include ordinary work as well, where you can see it. */
  everything?: boolean;
  /** 100 if left out, 1,000 at most. */
  limit?: number | null;
  /** A person or agent who did it, or for whom it was done. */
  member?: string | null;
  /** What it was done to, such as `team:core` or `member:k3f9`. */
  object?: string | null;
  /** Milliseconds since 1970. From this time on. */
  since?: number | null;
  /** Milliseconds since 1970. Before this time. */
  until?: number | null;
}; output: {
  /** Newest first. */
  entries: (AuditEntry)[];
  /** Every record read for this page is unaltered and follows the one before it. */
  intact: boolean;
  /** Pass as `before` to continue. There can be more even when this page has few or none. */
  next?: number | null;
} };
  /** Changes the organization's name, or whether content by any member is trusted. */
  "access.change_organization": { input: {
  name?: string | null;
  /** Trust what any member writes, even where they cannot write to the repository or team. */
  trusts_members?: boolean | null;
}; output: {
  name: string;
  /** Content by any member counts as trusted, and not only by those who can write where it is (ACC-14). */
  trusts_members?: boolean;
} };
  /** Renames a team or changes who can read it without being invited. */
  "access.change_team": { input: {
  name?: string | null;
  team: string;
  visibility?: VisibilityName | null;
}; output: {
  name: string;
  scope: Scope;
  visibility: VisibilityName;
} };
  /** Creates a team, with you in it and managing it. Everyone in a team can write to it. */
  "access.create_team": { input: {
  /** Short lower-case name used in addresses, such as `core`. Cannot be changed. */
  handle: string;
  name: string;
  /** Who can read it without being invited. `organization` if left out. */
  visibility?: VisibilityName | null;
}; output: {
  name: string;
  scope: Scope;
  visibility: VisibilityName;
} };
  /** Says whether a member can do something to an object, and which rule decides it. For yourself, or for anyone where you have manage access. */
  "access.explain": { input: {
  /** What they would do there. `view` if left out. */
  action?: ActionName | null;
  member: string;
  /** A place such as `repo:web`, or an object in one such as `ticket:k3f9`. */
  object: string;
}; output: {
  allowed: boolean;
  /** The answer in one sentence, with the rule that decided it. */
  because: string;
  level: LevelName;
  place: Scope;
  /** What gives them access, and then everything that limits it. */
  steps: (Step)[];
} };
  /** Sets what a member or team can do in a team, repository or channel. */
  "access.give": { input: {
  /** `none` takes access away. */
  level: LevelName;
  place: Scope;
  to: Subject;
}; output: {
  level: LevelName;
  scope: Scope;
  subject: Subject;
} };
  /** Open invitations you can withdraw. */
  "access.invitations": { input: {
  /** The `next` value of the page before. */
  after?: string | null;
}; output: {
  items: (Invitation)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Invites a person to the organization by email, by a link, or both. Whoever manages a place can invite guests to it. */
  "access.invite": { input: {
  /** How long it stays open. 7 if left out, 30 at most. */
  days?: number | null;
  /** Only someone who has shown that this address is theirs can accept. */
  email?: string | null;
  /** To make a link that works for whoever has it: the SHA-256, in lower-case hexadecimal, of a random secret of at least 32 bytes that goes in the link. */
  hash?: string | null;
  /** What they can do there. `read` if left out. */
  level?: LevelName | null;
  /** A team, repository or channel they can use once they join. */
  place?: Scope | null;
  /** `member` if left out. A guest sees only what they are invited to. */
  role?: RoleName | null;
}; output: {
  by: string;
  email?: string | null;
  /** Milliseconds since 1970. */
  expires: number;
  /** SHA-256 of the secret in its link. */
  hash?: string | null;
  id: string;
  level: LevelName;
  /** What they can also do once they join. */
  place?: Scope | null;
  role: RoleName;
} };
  /** The member you are signed in as. */
  "access.me": { input: Record<string, never>; output: {
  /** The person's account, which is how they sign in. Agents have none. */
  account?: string | null;
  /** False once they left or were removed. They stay on record, because what they did does. */
  active: boolean;
  /** The agent or person that created this agent. An agent cannot raise one it created (ACC-12). */
  created_by?: string | null;
  id: string;
  kind: MemberKind;
  name: string;
  role: RoleName;
  /** The person or team accountable for an agent. While there is none, or they have left, the agent can do nothing (ACC-5). */
  sponsor?: Subject | null;
} };
  /** One member: their profile, teams, access, and the agents they answer for. */
  "access.member": { input: {
  member: string;
}; output: {
  about: string;
  /** What they were given, where you can see it. */
  access: (Grant)[];
  /** What you can do here. */
  can: MemberCan;
  member: Member;
  /** The agent can do nothing until someone becomes its sponsor. */
  paused: boolean;
  /** The agents they answer for. */
  sponsors: (Member)[];
  /** The teams they are in that you can see. */
  teams: (string)[];
} };
  /** Everyone in the organization, people and agents. A guest sees those they share a place with. */
  "access.members": { input: {
  /** The `next` value of the page before. */
  after?: string | null;
  /** Those who left as well. */
  left?: boolean;
}; output: {
  items: (Member)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** The organization's name and settings. */
  "access.organization": { input: Record<string, never>; output: {
  name: string;
  /** Content by any member counts as trusted, and not only by those who can write where it is (ACC-14). */
  trusts_members?: boolean;
} };
  /** A member's picture. */
  "access.picture": { input: {
  member: string;
}; output: {
  /** A `data:` address, if they have a picture. */
  picture?: string | null;
} };
  /** Who was given access to a team, repository or channel, and who can read it without that. Owners and administrators manage every place except private channels. */
  "access.place": { input: {
  /** Such as `team:core` or `repo:web`. */
  place: Scope;
}; output: {
  can_manage: boolean;
  given: (Grant)[];
  place: Place;
} };
  /** Takes a member out of a team, or lets you leave it. What they were given directly stays. */
  "access.remove_from_team": { input: {
  member: string;
  team: string;
}; output: Record<string, never> };
  /** Takes someone out of the organization, or lets you leave it. Their access and tokens end at once, their agents pause, and what they made stays. */
  "access.remove_member": { input: {
  member: string;
}; output: {
  /** The agents they answered for, which can do nothing until someone takes them over. */
  paused: (Member)[];
} };
  /** Stops an access token, and any made with it, from working at once. Administrators can revoke anyone's. */
  "access.revoke_token": { input: {
  client: string;
}; output: Record<string, never> };
  /** Changes the name, description or picture of you, or of an agent you answer for. */
  "access.set_profile": { input: {
  about?: string | null;
  member: string;
  name?: string | null;
  /** A PNG, JPEG or WebP image of up to 100 KB as a `data:` address. Empty to remove it. */
  picture?: string | null;
}; output: {
  /** The person's account, which is how they sign in. Agents have none. */
  account?: string | null;
  /** False once they left or were removed. They stay on record, because what they did does. */
  active: boolean;
  /** The agent or person that created this agent. An agent cannot raise one it created (ACC-12). */
  created_by?: string | null;
  id: string;
  kind: MemberKind;
  name: string;
  role: RoleName;
  /** The person or team accountable for an agent. While there is none, or they have left, the agent can do nothing (ACC-5). */
  sponsor?: Subject | null;
} };
  /** Changes a member's role in the organization. Only an owner can appoint or change owners and administrators. */
  "access.set_role": { input: {
  member: string;
  role: RoleName;
}; output: {
  /** The person's account, which is how they sign in. Agents have none. */
  account?: string | null;
  /** False once they left or were removed. They stay on record, because what they did does. */
  active: boolean;
  /** The agent or person that created this agent. An agent cannot raise one it created (ACC-12). */
  created_by?: string | null;
  id: string;
  kind: MemberKind;
  name: string;
  role: RoleName;
  /** The person or team accountable for an agent. While there is none, or they have left, the agent can do nothing (ACC-5). */
  sponsor?: Subject | null;
} };
  /** Makes you, another person or a team accountable for an agent. A paused agent continues with whatever its new sponsor can do. */
  "access.set_sponsor": { input: {
  agent: string;
  /** You, if left out. */
  sponsor?: Subject | null;
}; output: {
  /** The person's account, which is how they sign in. Agents have none. */
  account?: string | null;
  /** False once they left or were removed. They stay on record, because what they did does. */
  active: boolean;
  /** The agent or person that created this agent. An agent cannot raise one it created (ACC-12). */
  created_by?: string | null;
  id: string;
  kind: MemberKind;
  name: string;
  role: RoleName;
  /** The person or team accountable for an agent. While there is none, or they have left, the agent can do nothing (ACC-5). */
  sponsor?: Subject | null;
} };
  /** One team: who is in it and what it can reach. */
  "access.team": { input: {
  /** Its handle, such as `core`. */
  team: string;
}; output: {
  /** What the team was given elsewhere, where you can see it. */
  access: (Grant)[];
  can_manage: boolean;
  /** Who is in it, by member identifier. */
  members: (string)[];
  place: Place;
} };
  /** The teams you can see. */
  "access.teams": { input: {
  /** The `next` value of the page before. */
  after?: string | null;
}; output: {
  items: (Place)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Access tokens of you or an agent you answer for: what each is limited to and when it was last used. */
  "access.tokens": { input: {
  /** You, if left out, or an agent you answer for. */
  member?: string | null;
}; output: (TokenInfo)[] };
  /** The names to show beside something: the member, their sponsor if it is an agent, and the program that acted for them. */
  "access.who": { input: {
  /** The program that did it for them. It is then shown as done by that program, and never as written by the person (ACC-11). */
  client?: string | null;
  member: string;
  /** The run it came from (ACC-5). */
  run?: string | null;
}; output: {
  active: boolean;
  /** The program that acted for them. */
  client?: string | null;
  has_picture: boolean;
  kind: MemberKind;
  name: string;
  /** Who answers for the agent. */
  sponsor?: string | null;
} };
  /** Stops an invitation from being accepted. */
  "access.withdraw_invitation": { input: {
  invitation: string;
}; output: Record<string, never> };
  /** A repository's branches, by name, with the commit each is at. */
  "code.branches": { input: {
  after?: string | null;
  repo: string;
  /** Only names that start with this. */
  starting?: string;
}; output: {
  items: (Branch)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Creates an empty repository, with you managing it. Push to it with Git, or add files here. */
  "code.create": { input: {
  /** `main` if left out. */
  default_branch?: string | null;
  description?: string;
  /** Such as `payments`. Used in its address. */
  name: string;
  /** Who can read it without being invited. `organization` if left out. */
  visibility?: VisibilityName | null;
}; output: {
  /** Your own level: `read`, `write` or `manage`. */
  access: LevelName;
  /** Milliseconds since 1970. */
  created_at: number;
  created_by: string;
  default_branch: string;
  description: string;
  /** Whether anything has been pushed yet. */
  empty: boolean;
  /** Never changes, unlike the name. */
  id: string;
  name: string;
  state: RepoState;
  visibility: VisibilityName;
} };
  /** Creates, moves or deletes branches and tags, to commits that are already in the repository. The rules for each branch apply, as with git push. */
  "code.push": { input: {
  /** Make all of the moves or none. Otherwise each one is made or refused by itself. */
  all_or_nothing?: boolean;
  /** At most 1,000. */
  moves: (Move)[];
  /** New commits that a `git push` just brought. Leave it out. */
  received?: string | null;
  repo: string;
}; output: {
  moves: (Moved)[];
} };
  /** Ends a rule. The branches it covered can then change without it. What it said stays on record. */
  "code.remove_rule": { input: {
  id: string;
  repo: string;
}; output: Record<string, never> };
  /** The repositories you can read, by name. */
  "code.repositories": { input: {
  after?: string | null;
}; output: {
  items: (RepoView)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** One repository: its settings, who can see it, and what you can do in it. */
  "code.repository": { input: {
  /** Its name or identifier. */
  repo: string;
}; output: {
  /** Your own level: `read`, `write` or `manage`. */
  access: LevelName;
  /** Milliseconds since 1970. */
  created_at: number;
  created_by: string;
  default_branch: string;
  description: string;
  /** Whether anything has been pushed yet. */
  empty: boolean;
  /** Never changes, unlike the name. */
  id: string;
  name: string;
  state: RepoState;
  visibility: VisibilityName;
} };
  /** Every version of a branch rule, oldest first, with who set it and when. */
  "code.rule_history": { input: {
  id: string;
  repo: string;
}; output: {
  rules: (Rule)[];
} };
  /** What has to be true before branches change: who can push, checks, approvals, evidence, and the merge queue. */
  "code.rules": { input: {
  /** Only the rules that cover this branch. */
  branch?: string | null;
  repo: string;
}; output: {
  rules: (Rule)[];
} };
  /** Adds a rule for branches, or changes one. All rules that cover a branch apply together. Every change is recorded. */
  "code.set_rule": { input: {
  /** The rule to change. A new one, if left out. */
  id?: string | null;
  repo: string;
  rule: BranchRule;
}; output: {
  allow_delete?: boolean;
  /** Let a push take commits off the branch. */
  allow_rewrite?: boolean;
  /** How many approvals a pull request needs. */
  approvals?: number;
  /** Who may merge without the approvals or evidence, or ahead of others in the queue, giving a reason. Nobody can merge without the checks. */
  bypass?: (Subject)[];
  /** Checks that have to pass on exactly the contents the branch would have. */
  checks?: (string)[];
  evidence?: (EvidenceDemand)[];
  id: string;
  /** No merge commits. */
  linear?: boolean;
  /** Left out: squash where merge commits are not allowed, and a merge commit elsewhere. Where several rules say, the one set last counts. */
  method?: Method | null;
  /** The branches it covers: a name, or a pattern such as `release/*`. */
  pattern: string;
  push?: MayPush;
  /** The merge queue is the only way in. */
  queue?: boolean;
  /** This version ended the rule. */
  removed?: boolean;
  repo: string;
  /** Say what it would have refused, and refuse nothing. */
  report_only?: boolean;
  review?: ReviewRules;
  /** Milliseconds since 1970. */
  set_at: number;
  set_by: string;
  /** Goes up by one with each change. */
  version: number;
} };
  /** A repository's tags, by name. */
  "code.tags": { input: {
  after?: string | null;
  repo: string;
  /** Only names that start with this. */
  starting?: string;
}; output: {
  items: (TagView)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Removes a file you uploaded and have not used anywhere. */
  "files.discard": { input: {
  file: string;
}; output: Record<string, never> };
  /** What a file is, and its contents if it is small. Larger files have an address to download from. */
  "files.get": { input: {
  file: string;
}; output: {
  /** The contents, in base64, up to 2 MB. Get a larger file from `GET /files/{organization}/{file}`. */
  base64?: string | null;
  file: File;
} };
  /** Uploads a small file that only you can see, to then use in a message, comment or release. Larger files go to the upload address. */
  "files.put": { input: {
  /** The contents, in base64. At most 2 MB; send a larger file to `POST /files/{organization}?name=…`. */
  base64: string;
  /** Such as `before.png`. */
  name: string;
}; output: {
  at: number;
  by: string;
  /** SHA-256 of the contents. */
  hash: string;
  id: string;
  /** Such as `image/png`. Worked out from the contents, never taken from whoever uploaded it. */
  media: string;
  name: string;
  /** Whoever can read this place can read the file. Its uploader's own until it is used. */
  place: Scope;
  size: number;
} };
  /** Says that a fact that came from outside can be relied on. Until a person does this, trusted runs do not get it. */
  "memory.accept": { input: {
  fact: string;
}; output: Record<string, never> };
  /** Says that a saved fact still holds, which makes it current again. */
  "memory.confirm": { input: {
  fact: string;
}; output: {
  at: number;
  by: string;
  /** When someone last said that it still holds, or corrected it. */
  confirmed_at: number;
  /** What it said before, latest first. */
  earlier: (Earlier)[];
  id: string;
  origin: Origin;
  /** The team or repository it is about. */
  place: Scope;
  retired?: Retired | null;
  /** Where it was learned, such as `ticket:k3f9` or `run:12`. */
  source?: string | null;
  text: string;
} };
  /** Changes what a saved fact says. What it said before is kept with it. */
  "memory.correct": { input: {
  fact: string;
  source?: string | null;
  text: string;
}; output: {
  at: number;
  by: string;
  /** When someone last said that it still holds, or corrected it. */
  confirmed_at: number;
  /** What it said before, latest first. */
  earlier: (Earlier)[];
  id: string;
  origin: Origin;
  /** The team or repository it is about. */
  place: Scope;
  retired?: Retired | null;
  /** Where it was learned, such as `ticket:k3f9` or `run:12`. */
  source?: string | null;
  text: string;
} };
  /** Takes back that a fact was retired. */
  "memory.restore": { input: {
  fact: string;
}; output: {
  at: number;
  by: string;
  /** When someone last said that it still holds, or corrected it. */
  confirmed_at: number;
  /** What it said before, latest first. */
  earlier: (Earlier)[];
  id: string;
  origin: Origin;
  /** The team or repository it is about. */
  place: Scope;
  retired?: Retired | null;
  /** Where it was learned, such as `ticket:k3f9` or `run:12`. */
  source?: string | null;
  text: string;
} };
  /** Says that a saved fact no longer holds. It is kept, and left out of searches and of what agents start with. */
  "memory.retire": { input: {
  fact: string;
  reason: string;
}; output: {
  at: number;
  by: string;
  /** When someone last said that it still holds, or corrected it. */
  confirmed_at: number;
  /** What it said before, latest first. */
  earlier: (Earlier)[];
  id: string;
  origin: Origin;
  /** The team or repository it is about. */
  place: Scope;
  retired?: Retired | null;
  /** Where it was learned, such as `ticket:k3f9` or `run:12`. */
  source?: string | null;
  text: string;
} };
  /** Saves a lasting fact about a team's or repository's work, such as "the test database must be reset by hand". Search first, and correct what is there instead of saving it twice. */
  "memory.save": { input: {
  /** `team:…` or `repo:…`. */
  place: Scope;
  /** Where you learned it, such as `ticket:k3f9`. The run is noted by itself. */
  source?: string | null;
  text: string;
}; output: {
  at: number;
  by: string;
  /** When someone last said that it still holds, or corrected it. */
  confirmed_at: number;
  /** What it said before, latest first. */
  earlier: (Earlier)[];
  id: string;
  origin: Origin;
  /** The team or repository it is about. */
  place: Scope;
  retired?: Retired | null;
  /** Where it was learned, such as `ticket:k3f9` or `run:12`. */
  source?: string | null;
  text: string;
} };
  /** Searches the facts saved about a team or repository. Without words, the most recently confirmed ones. */
  "memory.search": { input: {
  /** 20 if left out, 200 at most. */
  limit?: number | null;
  places: (Scope)[];
  /** Facts that no longer hold, instead. */
  retired?: boolean;
  text?: string;
  /** Also those from outside that nobody accepted. A run that reads them becomes untrusted. */
  untrusted?: boolean;
}; output: {
  /** The best match first, or the most recently confirmed first if no words were given. */
  facts: (Found)[];
  /** Matches left out because they came from outside and nobody has accepted them. Reading them would make this run untrusted. Ask for them with `untrusted`. */
  held_back: number;
} };
  /** Asks for a goal to be broken into linked tickets. An agent proposes them, and nothing is created until someone accepts the proposal. */
  "proposals.ask": { input: {
  /** What should be true when all of it is done. */
  goal: string;
  /** The team the tickets are for. Taken from `ticket` if left out. */
  team?: string | null;
  /** A ticket to break up. */
  ticket?: string | null;
  /** The agent or person who should write it. */
  writer?: string | null;
}; output: {
  asked_at: number;
  asked_by: string;
  changes: (Change)[];
  goal: string;
  id: string;
  origin: Origin;
  /** What to know when judging it, such as what was left out and why. */
  remarks: string;
  state: ProposalState;
  team: string;
  /** The ticket to break up. What is created becomes part of it. */
  ticket?: string | null;
  /** The tickets it became. */
  tickets: (string)[];
  /** Who should write it. Anyone can, if left out. */
  writer?: string | null;
  written_at?: number | null;
  /** Who wrote or edited it last. */
  written_by?: string | null;
} };
  /** Creates everything in a proposal in one step. If it was made for a ticket, what is created becomes part of that ticket. */
  "proposals.create": { input: {
  proposal: string;
}; output: {
  /** The identifiers of the tickets that were given a name. */
  names: Record<string, string>;
  /** Every ticket that was created or changed, as it is now, in the order of the changes. */
  tickets: (Brief)[];
} };
  /** Puts a proposal aside without creating anything. It can still be read. */
  "proposals.drop": { input: {
  proposal: string;
}; output: Record<string, never> };
  /** What was proposed for a goal, and what became of it. */
  "proposals.get": { input: {
  proposal: string;
}; output: {
  asked_at: number;
  asked_by: string;
  changes: (Change)[];
  goal: string;
  id: string;
  origin: Origin;
  /** What to know when judging it, such as what was left out and why. */
  remarks: string;
  state: ProposalState;
  team: string;
  /** The ticket to break up. What is created becomes part of it. */
  ticket?: string | null;
  /** The tickets it became. */
  tickets: (string)[];
  /** Who should write it. Anyone can, if left out. */
  writer?: string | null;
  written_at?: number | null;
  /** Who wrote or edited it last. */
  written_by?: string | null;
} };
  /** Goals that were asked to be broken into tickets, latest first. Those still open, unless you ask for the others. */
  "proposals.list": { input: {
  after?: string | null;
  /** Those that were created or dropped, instead. */
  over?: boolean;
  team: string;
}; output: {
  items: (Proposal)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Proposes the tickets and links for a goal, or replaces what was proposed. Nothing is created yet. Give each ticket a name to link others to it, as $name. */
  "proposals.write": { input: {
  changes: (Change)[];
  proposal: string;
  /** What to know when judging it, such as what you left out and why. */
  remarks?: string | null;
}; output: {
  asked_at: number;
  asked_by: string;
  changes: (Change)[];
  goal: string;
  id: string;
  origin: Origin;
  /** What to know when judging it, such as what was left out and why. */
  remarks: string;
  state: ProposalState;
  team: string;
  /** The ticket to break up. What is created becomes part of it. */
  ticket?: string | null;
  /** The tickets it became. */
  tickets: (string)[];
  /** Who should write it. Anyone can, if left out. */
  writer?: string | null;
  written_at?: number | null;
  /** Who wrote or edited it last. */
  written_by?: string | null;
} };
  /** Says that you read these exact commits and that they can be relied on. Checks and agents may then use them with the repository's secrets. */
  "pulls.accept_content": { input: {
  /** The last commit you looked at. Only exactly this is accepted. */
  head: Oid;
  pull: number;
}; output: {
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** How its commits will be put on the branch. */
  method: Method;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** It merges through the queue. */
  needs_queue: boolean;
  pull: PullRequest;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Accepts what these exact commits do to code owners, critical paths, or the definitions of checks. For those who manage the repository. */
  "pulls.accept_rules": { input: {
  /** The last commit you looked at. Only exactly this is accepted. */
  head: Oid;
  pull: number;
}; output: {
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** How its commits will be put on the branch. */
  method: Method;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** It merges through the queue. */
  needs_queue: boolean;
  pull: PullRequest;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Says that a version of a pull request should merge. It counts if you have write access and did not work on it yourself, unless the branch's rules say otherwise. */
  "pulls.approve": { input: {
  /** The last commit you looked at. What you say is about that version, whatever was pushed since. */
  head: Oid;
  pull: number;
  text?: string;
}; output: {
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** How its commits will be put on the branch. */
  method: Method;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** It merges through the queue. */
  needs_queue: boolean;
  pull: PullRequest;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Asks members or teams to review a pull request, or to look again after changes. Can also take a request back. */
  "pulls.ask_review": { input: {
  pull: number;
  /** Take the request back instead. */
  take_back?: boolean;
  who: (Subject)[];
}; output: {
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** How its commits will be put on the branch. */
  method: Method;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** It merges through the queue. */
  needs_queue: boolean;
  pull: PullRequest;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Merges a pull request, or adds it to the merge queue, as soon as nothing is missing any more. New commits do not stop it. */
  "pulls.auto_merge": { input: {
  /** `false` to take it back. */
  on: boolean;
  pull: number;
}; output: {
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** How its commits will be put on the branch. */
  method: Method;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** It merges through the queue. */
  needs_queue: boolean;
  pull: PullRequest;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Closes a pull request without merging it. It can be reopened while its branch exists. */
  "pulls.close": { input: {
  pull: number;
}; output: {
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** How its commits will be put on the branch. */
  method: Method;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** It merges through the queue. */
  needs_queue: boolean;
  pull: PullRequest;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** The commits of a pull request that its target branch does not have, oldest first. */
  "pulls.commits": { input: {
  pull: number;
}; output: {
  /** Oldest first, 500 at most. */
  commits: (CommitView)[];
} };
  /** Proposes the commits of a branch for another branch. Say what was asked and what changes, or link the ticket. */
  "pulls.create": { input: {
  /** Pull requests that have to merge first. */
  after?: (number)[];
  /** The branch with the change. */
  branch: string;
  /** Tickets that are done when this merges. */
  closes?: (string)[];
  description?: string;
  /** Not ready for review yet. */
  draft?: boolean;
  /** The repository that branch is in, if it is a fork. */
  from_repo?: string | null;
  /** The branch it goes into. The default branch if left out. */
  into?: string | null;
  /** The repository the change goes into, by name or identifier. */
  repo: string;
  title: string;
}; output: {
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** How its commits will be put on the branch. */
  method: Method;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** It merges through the queue. */
  needs_queue: boolean;
  pull: PullRequest;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Changes what a pull request says, the branch it goes into, the tickets it closes, or what it waits for. Leave out what stays. Sending the description again confirms that it fits the latest commits. */
  "pulls.edit": { input: {
  /** Pull requests that have to merge first. */
  after?: (number)[] | null;
  closes?: (string)[] | null;
  description?: string | null;
  into?: string | null;
  pull: number;
  title?: string | null;
}; output: {
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** How its commits will be put on the branch. */
  method: Method;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** It merges through the queue. */
  needs_queue: boolean;
  pull: PullRequest;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** One pull request: what it is for, its reviews, and everything it still needs before it can merge. */
  "pulls.get": { input: {
  pull: number;
}; output: {
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** How its commits will be put on the branch. */
  method: Method;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** It merges through the queue. */
  needs_queue: boolean;
  pull: PullRequest;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Pull requests you can see, newest first: open ones, or finished ones. Narrow them by repository, author or reviewer. */
  "pulls.list": { input: {
  after?: string | null;
  /** Only by this member. */
  author?: string | null;
  /** Merged and closed ones instead of open ones. */
  finished?: boolean;
  /** Only this repository. */
  repo?: string | null;
  /** Only those this member or team was asked to review. */
  reviewer?: Subject | null;
}; output: {
  items: (Listed)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Merges a pull request into its branch, if nothing is missing any more. Where the branch has a merge queue, add it to that instead. */
  "pulls.merge": { input: {
  /** Merge without the approvals or evidence that are missing, for this reason. Only people whom the branch's rules name can do this. Checks cannot be skipped. */
  bypass?: string | null;
  /** The last commit you looked at. Refused if there are newer ones. */
  head: Oid;
  pull: number;
}; output: {
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** How its commits will be put on the branch. */
  method: Method;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** It merges through the queue. */
  needs_queue: boolean;
  pull: PullRequest;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Says that a draft is ready for review. */
  "pulls.ready": { input: {
  pull: number;
}; output: {
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** How its commits will be put on the branch. */
  method: Method;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** It merges through the queue. */
  needs_queue: boolean;
  pull: PullRequest;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Says what you think of a version without approving it or asking for changes. */
  "pulls.remark": { input: {
  /** The last commit you looked at. What you say is about that version, whatever was pushed since. */
  head: Oid;
  pull: number;
  text?: string;
}; output: {
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** How its commits will be put on the branch. */
  method: Method;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** It merges through the queue. */
  needs_queue: boolean;
  pull: PullRequest;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Opens a closed pull request again, with whatever its branch has now. */
  "pulls.reopen": { input: {
  pull: number;
}; output: {
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** How its commits will be put on the branch. */
  method: Method;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** It merges through the queue. */
  needs_queue: boolean;
  pull: PullRequest;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Says what has to change first. If you have write access, this holds up the merge until you approve or someone who manages the repository sets it aside. */
  "pulls.request_changes": { input: {
  /** The last commit you looked at. What you say is about that version, whatever was pushed since. */
  head: Oid;
  pull: number;
  text?: string;
}; output: {
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** How its commits will be put on the branch. */
  method: Method;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** It merges through the queue. */
  needs_queue: boolean;
  pull: PullRequest;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Makes a review stop counting, with a reason. Reviewers can do this with their own, and those who manage the repository with any. */
  "pulls.set_aside_review": { input: {
  pull: number;
  reason: string;
  review: number;
}; output: {
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** How its commits will be put on the branch. */
  method: Method;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** It merges through the queue. */
  needs_queue: boolean;
  pull: PullRequest;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Puts the pull request together with its target branch as that is now, so that checks run on exactly what would land. */
  "pulls.try_merge": { input: {
  pull: number;
}; output: {
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** How its commits will be put on the branch. */
  method: Method;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** It merges through the queue. */
  needs_queue: boolean;
  pull: PullRequest;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Says that a pull request is not ready after all. It leaves the merge queue if it is in it. */
  "pulls.unready": { input: {
  pull: number;
}; output: {
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** How its commits will be put on the branch. */
  method: Method;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** It merges through the queue. */
  needs_queue: boolean;
  pull: PullRequest;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Every version of a pull request's commits, with who pushed it and when. */
  "pulls.versions": { input: {
  pull: number;
}; output: {
  /** Oldest first. */
  versions: (PullVersion)[];
} };
  /** Replaces how a team works. Read it first, change what you want, and send all of it back. */
  "teams.set_workflow": { input: {
  /** How long an agent's hold lasts without a sign of life. */
  agent_minutes?: number;
  /** Summarize tickets closed this many days ago (TKT-17). Absent to keep them as they are. */
  compact_days?: number | null;
  /** A ticket completes by itself once its pull requests merged and nothing is missing. */
  complete_on_merge?: boolean;
  cycles?: CyclePlan | null;
  fields?: (FieldDef)[];
  intake?: Intake | null;
  /** The same for people. Absent, as it is at first, if theirs do not run out (TKT-12). */
  person_minutes?: number | null;
  /** What new tickets ask of their acceptance criteria. */
  proof?: Proof;
  /** Reverting a change reopens the tickets it closed. */
  reopen_on_revert?: boolean;
  /** Flag a ticket whose pull request waited on others for longer than this. */
  review_hours?: number | null;
  /** Opening a pull request that closes a ticket puts it in review. */
  review_on_open?: boolean;
  /** In the order they are shown. Each category has at least one, and Plumbline uses the first. */
  statuses?: (StatusDef)[];
  targets?: (Target)[];
  team?: string;
  types?: (TypeDef)[];
}; output: {
  /** How long an agent's hold lasts without a sign of life. */
  agent_minutes?: number;
  /** Summarize tickets closed this many days ago (TKT-17). Absent to keep them as they are. */
  compact_days?: number | null;
  /** A ticket completes by itself once its pull requests merged and nothing is missing. */
  complete_on_merge?: boolean;
  cycles?: CyclePlan | null;
  fields?: (FieldDef)[];
  intake?: Intake | null;
  /** The same for people. Absent, as it is at first, if theirs do not run out (TKT-12). */
  person_minutes?: number | null;
  /** What new tickets ask of their acceptance criteria. */
  proof?: Proof;
  /** Reverting a change reopens the tickets it closed. */
  reopen_on_revert?: boolean;
  /** Flag a ticket whose pull request waited on others for longer than this. */
  review_hours?: number | null;
  /** Opening a pull request that closes a ticket puts it in review. */
  review_on_open?: boolean;
  /** In the order they are shown. Each category has at least one, and Plumbline uses the first. */
  statuses?: (StatusDef)[];
  targets?: (Target)[];
  team?: string;
  types?: (TypeDef)[];
} };
  /** How a team works: its statuses, types and fields, how long holds last, and what happens by itself. */
  "teams.workflow": { input: {
  team: string;
}; output: {
  /** How long an agent's hold lasts without a sign of life. */
  agent_minutes?: number;
  /** Summarize tickets closed this many days ago (TKT-17). Absent to keep them as they are. */
  compact_days?: number | null;
  /** A ticket completes by itself once its pull requests merged and nothing is missing. */
  complete_on_merge?: boolean;
  cycles?: CyclePlan | null;
  fields?: (FieldDef)[];
  intake?: Intake | null;
  /** The same for people. Absent, as it is at first, if theirs do not run out (TKT-12). */
  person_minutes?: number | null;
  /** What new tickets ask of their acceptance criteria. */
  proof?: Proof;
  /** Reverting a change reopens the tickets it closed. */
  reopen_on_revert?: boolean;
  /** Flag a ticket whose pull request waited on others for longer than this. */
  review_hours?: number | null;
  /** Opening a pull request that closes a ticket puts it in review. */
  review_on_open?: boolean;
  /** In the order they are shown. Each category has at least one, and Plumbline uses the first. */
  statuses?: (StatusDef)[];
  targets?: (Target)[];
  team?: string;
  types?: (TypeDef)[];
} };
  /** A ticket template: what it asks for and what it creates. */
  "templates.get": { input: {
  template: string;
}; output: {
  about: string;
  changed_at: number;
  changed_by: string;
  changes: (Change)[];
  id: string;
  name: string;
  origin: Origin;
  parameters: (Parameter)[];
  team: string;
} };
  /** The ticket templates of a team, by name. */
  "templates.list": { input: {
  after?: string | null;
  team: string;
}; output: {
  items: (Template)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Removes a template. Tickets created from it stay. */
  "templates.remove": { input: {
  template: string;
}; output: Record<string, never> };
  /** Saves a group of linked tickets to create again later. Write {{name}} in a text for what differs each time, and list it as a parameter. */
  "templates.save": { input: {
  about?: string;
  /** Only new tickets and links between them. */
  changes: (Change)[];
  name: string;
  parameters?: (Parameter)[];
  team: string;
  /** Changes this one. Leave it out for a new template. */
  template?: string | null;
}; output: {
  about: string;
  changed_at: number;
  changed_by: string;
  changes: (Change)[];
  id: string;
  name: string;
  origin: Origin;
  parameters: (Parameter)[];
  team: string;
} };
  /** Saves a ticket, all its parts, and the links among them as a template. Edit it afterwards to say what differs each time. */
  "templates.save_ticket": { input: {
  about?: string;
  name: string;
  ticket: string;
}; output: {
  about: string;
  changed_at: number;
  changed_by: string;
  changes: (Change)[];
  id: string;
  name: string;
  origin: Origin;
  parameters: (Parameter)[];
  team: string;
} };
  /** Creates every ticket and link of a template in one step. */
  "templates.use": { input: {
  /** Makes everything in it part of this ticket. */
  parent?: string | null;
  template: string;
  /** What to fill in, by the name of the parameter. */
  values?: Record<string, string>;
}; output: {
  /** The identifiers of the tickets that were given a name. */
  names: Record<string, string>;
  /** Every ticket that was created or changed, as it is now, in the order of the changes. */
  tickets: (Brief)[];
} };
  /** Says that a ticket's text, exactly as it is now, can be relied on, although it came from outside. Runs that read it may then use secrets. Takes a person with write access. */
  "tickets.accept": { input: {
  ticket: string;
}; output: {
  assignee?: string | null;
  category: Category;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
  /** How many times it has been claimed. */
  claims: number;
  closed_at?: number | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  created_at: number;
  created_by: string;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  criteria: (Criterion)[];
  cycle?: string | null;
  description: string;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  duplicate_of?: string | null;
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** The team's own fields. */
  fields: Record<string, never>;
  hold?: Hold | null;
  /** The status to go back to when a hold ends. */
  home?: string;
  id: string;
  labels: (string)[];
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  milestone?: string | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  project?: string | null;
  proof: Proof;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** One of the team's statuses, within the category. */
  status: string;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  team: string;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  title: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  updated_at: number;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
} };
  /** Creates, edits and links up to 500 tickets in one request. Either all of it happens or none of it. Give a new ticket a name to link others to it, as $name. */
  "tickets.apply": { input: {
  /** In order. A change can name tickets that those before it create. */
  changes: (Change)[];
  /** Where new tickets go that do not say otherwise. */
  team?: string | null;
}; output: {
  /** The identifiers of the tickets that were given a name. */
  names: Record<string, string>;
  /** Every ticket that was created or changed, as it is now, in the order of the changes. */
  tickets: (Brief)[];
} };
  /** Closes a ticket without doing it. Whoever waits on it is told. */
  "tickets.cancel": { input: {
  /** Needed when you hold it. */
  epoch?: number | null;
  reason: string;
  ticket: string;
}; output: {
  assignee?: string | null;
  category: Category;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
  /** How many times it has been claimed. */
  claims: number;
  closed_at?: number | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  created_at: number;
  created_by: string;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  criteria: (Criterion)[];
  cycle?: string | null;
  description: string;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  duplicate_of?: string | null;
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** The team's own fields. */
  fields: Record<string, never>;
  hold?: Hold | null;
  /** The status to go back to when a hold ends. */
  home?: string;
  id: string;
  labels: (string)[];
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  milestone?: string | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  project?: string | null;
  proof: Proof;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** One of the team's statuses, within the category. */
  status: string;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  team: string;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  title: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  updated_at: number;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
} };
  /** Takes a ticket that is ready and assigns it to you, so that nobody else works on it. The answer has the epoch to quote when changing its status. */
  "tickets.claim": { input: {
  /** How long to hold it without a sign of life. Left out, it is what the team set: at first 30 for agents, and no limit for people. */
  minutes?: number | null;
  ticket: string;
}; output: {
  assignee?: string | null;
  category: Category;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
  /** How many times it has been claimed. */
  claims: number;
  closed_at?: number | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  created_at: number;
  created_by: string;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  criteria: (Criterion)[];
  cycle?: string | null;
  description: string;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  duplicate_of?: string | null;
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** The team's own fields. */
  fields: Record<string, never>;
  hold?: Hold | null;
  /** The status to go back to when a hold ends. */
  home?: string;
  id: string;
  labels: (string)[];
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  milestone?: string | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  project?: string | null;
  proof: Proof;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** One of the team's statuses, within the category. */
  status: string;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  team: string;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  title: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  updated_at: number;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
} };
  /** Claims the first ready ticket of a team in one step. No ticket in the answer means nothing is ready for you. */
  "tickets.claim_next": { input: {
  /** What you can do, such as `rust`. Work that needs anything else is left out. If this is left out, so is no work. */
  abilities?: (string)[] | null;
  /** All of these labels. */
  labels?: (string)[];
  /** How long to hold it without a sign of life. */
  minutes?: number | null;
  /** Only work in this repository. */
  repository?: string | null;
  team: string;
}; output: {
  ticket?: Ticket | null;
} };
  /** Edits made offline that could not be combined with what others did, oldest first. Nothing of them is lost. */
  "tickets.conflicts": { input: {
  after?: string | null;
  team?: string | null;
  ticket?: string | null;
}; output: {
  items: (Conflict)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** What you need to begin on a ticket: what it asks for, where the work stands, what it waits on and is part of, decisions, guidance of its repositories, and what is remembered about them. You set how long it may be, and are told what was left out and how to get it. */
  "tickets.context": { input: {
  /** The most characters of text to return, from 1,000 to 400,000. 24,000 if left out. A model token is about four characters. */
  limit?: number | null;
  ticket: string;
}; output: {
  left_out: (LeftOut)[];
  limit: number;
  /** The most important first. */
  sections: (Section)[];
  /** How many characters of text the sections have. */
  size: number;
} };
  /** Creates a ticket in a team, ready to start unless you put it in the backlog. From someone without write access it waits in triage. While you hold another ticket, the new one is linked to it as found along the way. */
  "tickets.create": { input: {
  /** A member's identifier. Someone who only assigns a ticket does not hold it. */
  assignee?: string | null;
  /** Accepted but not wanted yet, so not ready. */
  backlog?: boolean;
  /** Tickets that have to finish before this one can start. */
  blocked_by?: (string)[];
  /** All of its acceptance criteria, one sentence each. Those whose words do not change keep their evidence. */
  criteria?: (string)[] | null;
  cycle?: string | null;
  description?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  estimate?: number | null;
  /** The team's own fields. `null` clears one. */
  fields?: Record<string, never> | null;
  /** The ticket someone was working on when they found this. Worked out from what you hold if left out. */
  found_while?: string | null;
  /** All of its labels. */
  labels?: (string)[] | null;
  milestone?: string | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs?: (string)[] | null;
  /** The ticket this is a part of. */
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority?: number | null;
  project?: string | null;
  /** What the ticket asks of its criteria before it is done. */
  proof?: Proof | null;
  /** Repositories the work is in. */
  repositories?: (string)[] | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  team: string;
  /** Yours alone for this many hours, then removed, leaving a line on the parent, which it needs. For an agent's own steps. */
  temporary_hours?: number | null;
  title: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type?: string | null;
  /** It has nothing to do with the ticket you hold. */
  unrelated?: boolean;
}; output: {
  assignee?: string | null;
  category: Category;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
  /** How many times it has been claimed. */
  claims: number;
  closed_at?: number | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  created_at: number;
  created_by: string;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  criteria: (Criterion)[];
  cycle?: string | null;
  description: string;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  duplicate_of?: string | null;
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** The team's own fields. */
  fields: Record<string, never>;
  hold?: Hold | null;
  /** The status to go back to when a hold ends. */
  home?: string;
  id: string;
  labels: (string)[];
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  milestone?: string | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  project?: string | null;
  proof: Proof;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** One of the team's statuses, within the category. */
  status: string;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  team: string;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  title: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  updated_at: number;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
} };
  /** Marks a ticket you hold as done. Refused while something is missing, unless you manage the team and say why it is done anyway. */
  "tickets.finish": { input: {
  /** Why it is done although something is missing. Stays visible. Needs manage access. */
  anyway?: string | null;
  /** From when you claimed it. Not needed to complete it anyway. */
  epoch?: number | null;
  ticket: string;
}; output: {
  assignee?: string | null;
  category: Category;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
  /** How many times it has been claimed. */
  claims: number;
  closed_at?: number | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  created_at: number;
  created_by: string;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  criteria: (Criterion)[];
  cycle?: string | null;
  description: string;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  duplicate_of?: string | null;
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** The team's own fields. */
  fields: Record<string, never>;
  hold?: Hold | null;
  /** The status to go back to when a hold ends. */
  home?: string;
  id: string;
  labels: (string)[];
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  milestone?: string | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  project?: string | null;
  proof: Proof;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** One of the team's statuses, within the category. */
  status: string;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  team: string;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  title: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  updated_at: number;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
} };
  /** One ticket with what it waits on, what waits on it, its parts, its pull requests, and where the work stands. */
  "tickets.get": { input: {
  /** The original text of a ticket that was summarized, which is left out otherwise. */
  full?: boolean;
  ticket: string;
}; output: {
  blocked_by: (Brief)[];
  blocks: (Brief)[];
  children: (Brief)[];
  /** It was closed long ago, and only its summary is here. Ask with `full` for the original. */
  compact: boolean;
  /** Done, although not all of its criteria are supported by evidence (PLAN-8). */
  done_without_support: boolean;
  /** The latest note for whoever works on it next. */
  note?: Note | null;
  parent?: Brief | null;
  /** Pull requests that close it. */
  pulls: (Pull)[];
  /** It can be started now. */
  ready: boolean;
  /** Links that carry information and hold nothing up, from this ticket and to it. */
  relations: (Related)[];
  /** What is left of temporary tickets that were removed. */
  steps: (StepDone)[];
  ticket: Ticket;
  /** Its text is from outside the team, or from a run that read such text, and nobody here has accepted it (ACC-14). */
  untrusted: boolean;
  /** Pass as `expect` when changing the ticket, to be refused if it changed in between. */
  version: number;
  /** Pull requests, runs, and decisions it was told to wait on. */
  waits_on: (Shown)[];
} };
  /** What a repository tells whoever works in it, in full. */
  "tickets.guidance": { input: {
  path: string;
  repository: string;
}; output: {
  origin: Origin;
  path: string;
  /** The repository. */
  place: Scope;
  text: string;
} };
  /** Says that the open pull request for a ticket you hold is ready to be looked at again. */
  "tickets.hand_back": { input: {
  /** From when you claimed it. */
  epoch: number;
  ticket: string;
}; output: {
  assignee?: string | null;
  category: Category;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
  /** How many times it has been claimed. */
  claims: number;
  closed_at?: number | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  created_at: number;
  created_by: string;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  criteria: (Criterion)[];
  cycle?: string | null;
  description: string;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  duplicate_of?: string | null;
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** The team's own fields. */
  fields: Record<string, never>;
  hold?: Hold | null;
  /** The status to go back to when a hold ends. */
  home?: string;
  id: string;
  labels: (string)[];
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  milestone?: string | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  project?: string | null;
  proof: Proof;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** One of the team's statuses, within the category. */
  status: string;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  team: string;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  title: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  updated_at: number;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
} };
  /** Everything that happened to a ticket, latest first, with who did it, for whom, and through which route. */
  "tickets.history": { input: {
  /** Continue after this log position, from the last one you saw. */
  before?: number | null;
  ticket: string;
}; output: (Happened)[] };
  /** Links a ticket to another, or makes it wait on a pull request, a run, or a decision. Refused if work would then wait on itself in a circle. */
  "tickets.link": { input: {
  /** Needed to close a ticket you hold as a duplicate. */
  epoch?: number | null;
  kind: LinkKind;
  other: string;
  ticket: string;
}; output: Record<string, never> };
  /** Tickets without their texts: open ones most urgent first and then oldest first, or closed ones latest first. Name a team, a project, a cycle, a parent, or an assignee to look in. */
  "tickets.list": { input: {
  after?: string | null;
  /** Closed tickets instead of open ones. */
  closed?: boolean;
  filter?: Filter;
  /** About how many to return. 100 if left out, 500 at most. */
  limit?: number | null;
  /** Look in this team. It can be left out if `filter` names a project, cycle, parent, or assignee. */
  team?: string | null;
  /** Temporary tickets, which agents make for their own steps, instead of the others. */
  temporary?: boolean;
}; output: {
  items: (Brief)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Moves a ticket to another team. Its identifier, links and history stay. Fields the new team does not have are dropped. */
  "tickets.move": { input: {
  /** Needed when you hold it. */
  epoch?: number | null;
  team: string;
  ticket: string;
}; output: {
  assignee?: string | null;
  category: Category;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
  /** How many times it has been claimed. */
  claims: number;
  closed_at?: number | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  created_at: number;
  created_by: string;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  criteria: (Criterion)[];
  cycle?: string | null;
  description: string;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  duplicate_of?: string | null;
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** The team's own fields. */
  fields: Record<string, never>;
  hold?: Hold | null;
  /** The status to go back to when a hold ends. */
  home?: string;
  id: string;
  labels: (string)[];
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  milestone?: string | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  project?: string | null;
  proof: Proof;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** One of the team's statuses, within the category. */
  status: string;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  team: string;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  title: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  updated_at: number;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
} };
  /** Records where the work on a ticket stands, for whoever continues it: progress, findings, and what to do next. Only the holder can, and it keeps the hold. */
  "tickets.note": { input: {
  epoch: number;
  /** What was learned, including what did not work. */
  findings?: string;
  /** What to do next. */
  next?: string;
  /** What has been done. */
  progress?: string;
  ticket: string;
}; output: {
  at: number;
  author: string;
  /** What was learned, including what did not work. */
  findings: string;
  /** What to do next. */
  next: string;
  origin: Origin;
  /** What has been done. */
  progress: string;
  seq: number;
  team: string;
  ticket: string;
} };
  /** The notes on a ticket, latest first. The first says where the work stands now. */
  "tickets.notes": { input: {
  after?: string | null;
  ticket: string;
}; output: {
  items: (Note)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Every ticket of a team with its links, or only what changed since you last asked. Keep `position` and send it next time, and with edits made in between. */
  "tickets.pull": { input: {
  /** From the last answer, if it said that there is more. */
  after?: string | null;
  /** Only tickets for this repository. */
  repository?: string | null;
  /** From the last answer. Leave it out to get everything. */
  since?: number | null;
  team: string;
}; output: {
  /** Tickets to forget: removed, moved to another team, or no longer yours to see. */
  gone: (string)[];
  /** There is more. Ask again with this as `after`, or if it is `now`, with `position` as `since`. */
  next?: string | null;
  /** Send this as `since` next time. When fetching in pages, keep the one from the first page. */
  position: number;
  tickets: (Copied)[];
} };
  /** Keeps a ticket and its parts from being ready until a time. Anyone who holds it keeps it. */
  "tickets.put_off": { input: {
  ticket: string;
  /** Milliseconds since 1970. Leave it out to take the date away. */
  until?: number | null;
}; output: {
  assignee?: string | null;
  category: Category;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
  /** How many times it has been claimed. */
  claims: number;
  closed_at?: number | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  created_at: number;
  created_by: string;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  criteria: (Criterion)[];
  cycle?: string | null;
  description: string;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  duplicate_of?: string | null;
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** The team's own fields. */
  fields: Record<string, never>;
  hold?: Hold | null;
  /** The status to go back to when a hold ends. */
  home?: string;
  id: string;
  labels: (string)[];
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  milestone?: string | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  project?: string | null;
  proof: Proof;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** One of the team's statuses, within the category. */
  status: string;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  team: string;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  title: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  updated_at: number;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
} };
  /** Tickets that you can start now: not started, not held, not put off, and waiting on nothing. Most urgent first, then oldest. */
  "tickets.ready": { input: {
  /** What you can do, such as `rust`. Work that needs anything else is left out. If this is left out, so is no work. */
  abilities?: (string)[] | null;
  /** All of these labels. */
  labels?: (string)[];
  /** 20 if left out, 100 at most. */
  limit?: number | null;
  /** Show what is ready for this member. You, if left out. */
  member?: string | null;
  /** Only work in this repository. */
  repository?: string | null;
  team: string;
}; output: {
  /** How they are ordered, and what is left out. */
  order: string;
  tickets: (Brief)[];
} };
  /** Gives a ticket you hold back, so that someone else can take it. Leave a note first about where it stands. */
  "tickets.release": { input: {
  /** From when you claimed it. */
  epoch: number;
  ticket: string;
}; output: {
  assignee?: string | null;
  category: Category;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
  /** How many times it has been claimed. */
  claims: number;
  closed_at?: number | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  created_at: number;
  created_by: string;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  criteria: (Criterion)[];
  cycle?: string | null;
  description: string;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  duplicate_of?: string | null;
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** The team's own fields. */
  fields: Record<string, never>;
  hold?: Hold | null;
  /** The status to go back to when a hold ends. */
  home?: string;
  id: string;
  labels: (string)[];
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  milestone?: string | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  project?: string | null;
  proof: Proof;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** One of the team's statuses, within the category. */
  status: string;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  team: string;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  title: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  updated_at: number;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
} };
  /** Keeps your hold on a ticket for longer. Editing the ticket and writing notes do so too. */
  "tickets.renew": { input: {
  epoch: number;
  minutes?: number | null;
  ticket: string;
}; output: {
  assignee?: string | null;
  category: Category;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
  /** How many times it has been claimed. */
  claims: number;
  closed_at?: number | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  created_at: number;
  created_by: string;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  criteria: (Criterion)[];
  cycle?: string | null;
  description: string;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  duplicate_of?: string | null;
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** The team's own fields. */
  fields: Record<string, never>;
  hold?: Hold | null;
  /** The status to go back to when a hold ends. */
  home?: string;
  id: string;
  labels: (string)[];
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  milestone?: string | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  project?: string | null;
  proof: Proof;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** One of the team's statuses, within the category. */
  status: string;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  team: string;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  title: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  updated_at: number;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
} };
  /** Opens a closed ticket again. What waited on it waits again. */
  "tickets.reopen": { input: {
  ticket: string;
}; output: {
  assignee?: string | null;
  category: Category;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
  /** How many times it has been claimed. */
  claims: number;
  closed_at?: number | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  created_at: number;
  created_by: string;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  criteria: (Criterion)[];
  cycle?: string | null;
  description: string;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  duplicate_of?: string | null;
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** The team's own fields. */
  fields: Record<string, never>;
  hold?: Hold | null;
  /** The status to go back to when a hold ends. */
  home?: string;
  id: string;
  labels: (string)[];
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  milestone?: string | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  project?: string | null;
  proof: Proof;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** One of the team's statuses, within the category. */
  status: string;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  team: string;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  title: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  updated_at: number;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
} };
  /** Moves a ticket to one of the team's statuses. With write access you can plan it, put it in the backlog, or move it within its category. Any other move needs manage access, and stands until the next event. */
  "tickets.set_status": { input: {
  /** Needed when you hold it. */
  epoch?: number | null;
  /** Needed to set it to done while something is missing. */
  reason?: string | null;
  status: string;
  ticket: string;
}; output: {
  assignee?: string | null;
  category: Category;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
  /** How many times it has been claimed. */
  claims: number;
  closed_at?: number | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  created_at: number;
  created_by: string;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  criteria: (Criterion)[];
  cycle?: string | null;
  description: string;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  duplicate_of?: string | null;
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** The team's own fields. */
  fields: Record<string, never>;
  hold?: Hold | null;
  /** The status to go back to when a hold ends. */
  home?: string;
  id: string;
  labels: (string)[];
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  milestone?: string | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  project?: string | null;
  proof: Proof;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** One of the team's statuses, within the category. */
  status: string;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  team: string;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  title: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  updated_at: number;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
} };
  /** Decides an edit made offline: take it, or keep what the ticket says now. */
  "tickets.settle_conflict": { input: {
  conflict: string;
  /** Take the edit. Otherwise the ticket stays as it is. */
  take: boolean;
}; output: Record<string, never> };
  /** Writes a better summary of a closed ticket than the one made by itself. Readers get it instead of the full text, which stays available. */
  "tickets.summarize": { input: {
  summary: string;
  ticket: string;
}; output: {
  assignee?: string | null;
  category: Category;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
  /** How many times it has been claimed. */
  claims: number;
  closed_at?: number | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  created_at: number;
  created_by: string;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  criteria: (Criterion)[];
  cycle?: string | null;
  description: string;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  duplicate_of?: string | null;
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** The team's own fields. */
  fields: Record<string, never>;
  hold?: Hold | null;
  /** The status to go back to when a hold ends. */
  home?: string;
  id: string;
  labels: (string)[];
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  milestone?: string | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  project?: string | null;
  proof: Proof;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** One of the team's statuses, within the category. */
  status: string;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  team: string;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  title: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  updated_at: number;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
} };
  /** Brings in what was done to tickets without a connection. Edits to different fields combine. An edit to a field that someone else changed meanwhile, or a link that would close a circle, is kept as a conflict to settle. */
  "tickets.sync": { input: {
  /** In the order they were made. 500 at most. */
  edits: (Edit)[];
  /** The log position the copy was up to when the edits were made. */
  position: number;
}; output: {
  conflicts: (Conflict)[];
  /** Edits that were refused for another reason, such as a ticket that is gone. The number of the edit, from 1, and why. */
  refused: ((unknown)[])[];
  /** How many edits were taken in full. */
  taken: number;
} };
  /** Ends someone's hold on a ticket and gives it to you or to someone you name. Needs manage access and a reason. */
  "tickets.take_over": { input: {
  minutes?: number | null;
  reason: string;
  ticket: string;
  /** Who gets it. You, if left out. */
  to?: string | null;
}; output: {
  assignee?: string | null;
  category: Category;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
  /** How many times it has been claimed. */
  claims: number;
  closed_at?: number | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  created_at: number;
  created_by: string;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  criteria: (Criterion)[];
  cycle?: string | null;
  description: string;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  duplicate_of?: string | null;
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** The team's own fields. */
  fields: Record<string, never>;
  hold?: Hold | null;
  /** The status to go back to when a hold ends. */
  home?: string;
  id: string;
  labels: (string)[];
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  milestone?: string | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  project?: string | null;
  proof: Proof;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** One of the team's statuses, within the category. */
  status: string;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  team: string;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  title: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  updated_at: number;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
} };
  /** Removes a link of a ticket. A ticket closed as a duplicate is reopened instead. */
  "tickets.unlink": { input: {
  /** Needed to close a ticket you hold as a duplicate. */
  epoch?: number | null;
  kind: LinkKind;
  other: string;
  ticket: string;
}; output: Record<string, never> };
  /** Changes what a ticket says. Only what you send changes, and anyone with write access can do it while someone else holds the ticket. */
  "tickets.update": { input: {
  /** A member's identifier. Someone who only assigns a ticket does not hold it. */
  assignee?: string | null;
  /** Fields to empty: `assignee`, `estimate`, `start`, `due`, `project`, `milestone`, or `cycle`. */
  clear?: (string)[];
  /** All of its acceptance criteria, one sentence each. Those whose words do not change keep their evidence. */
  criteria?: (string)[] | null;
  cycle?: string | null;
  description?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  estimate?: number | null;
  /** The team's own fields. `null` clears one. */
  fields?: Record<string, never> | null;
  /** All of its labels. */
  labels?: (string)[] | null;
  milestone?: string | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs?: (string)[] | null;
  /** 0 is urgent, 4 is lowest. */
  priority?: number | null;
  project?: string | null;
  /** What the ticket asks of its criteria before it is done. */
  proof?: Proof | null;
  /** Repositories the work is in. */
  repositories?: (string)[] | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  ticket: string;
  title?: string | null;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type?: string | null;
}; output: {
  assignee?: string | null;
  category: Category;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
  /** How many times it has been claimed. */
  claims: number;
  closed_at?: number | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  created_at: number;
  created_by: string;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  criteria: (Criterion)[];
  cycle?: string | null;
  description: string;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  duplicate_of?: string | null;
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** The team's own fields. */
  fields: Record<string, never>;
  hold?: Hold | null;
  /** The status to go back to when a hold ends. */
  home?: string;
  id: string;
  labels: (string)[];
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  milestone?: string | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  project?: string | null;
  proof: Proof;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** One of the team's statuses, within the category. */
  status: string;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  team: string;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  title: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  updated_at: number;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
} };
  /** What keeps a ticket from being started: what it waits on directly, and what is at the bottom of that. */
  "tickets.why": { input: {
  ticket: string;
}; output: {
  /** How many of either are in places you cannot see. */
  hidden: number;
  /** It can be started now. */
  ready: boolean;
  /** Each reason, in words. */
  reasons: (string)[];
  /** The work at the bottom of it all, which waits on nothing itself. Start here. */
  roots: (Shown)[];
  /** What it waits on directly. */
  waits_on: (Shown)[];
} };
}
export type OpName = keyof Ops;

export const ops: Record<OpName, { title: string; about: string; query: boolean; destructive: boolean }> = {
  "access.add_member": { title: "Add member", about: "Creates an agent with a sponsor, or adds a person who will sign in later. To invite a person, use access.invite.", query: false, destructive: false },
  "access.add_to_team": { title: "Add to team", about: "Puts a member in a team, with everything the team can reach.", query: false, destructive: true },
  "access.add_token": { title: "Create access token", about: "Creates a token for signing in from a program, limited to what you choose. It never does more than the member can, and what it does is shown as done by it.", query: false, destructive: false },
  "access.audit": { title: "Audit log", about: "Who changed access, policy, secrets and members, when and through which route, newest first. For administrators. Follow `next` to export all of it.", query: true, destructive: false },
  "access.change_organization": { title: "Change organization", about: "Changes the organization's name, or whether content by any member is trusted.", query: false, destructive: true },
  "access.change_team": { title: "Change team", about: "Renames a team or changes who can read it without being invited.", query: false, destructive: true },
  "access.create_team": { title: "New team", about: "Creates a team, with you in it and managing it. Everyone in a team can write to it.", query: false, destructive: false },
  "access.explain": { title: "Why can they do this?", about: "Says whether a member can do something to an object, and which rule decides it. For yourself, or for anyone where you have manage access.", query: true, destructive: false },
  "access.give": { title: "Give access", about: "Sets what a member or team can do in a team, repository or channel.", query: false, destructive: true },
  "access.invitations": { title: "Invitations", about: "Open invitations you can withdraw.", query: true, destructive: false },
  "access.invite": { title: "Invite", about: "Invites a person to the organization by email, by a link, or both. Whoever manages a place can invite guests to it.", query: false, destructive: false },
  "access.me": { title: "Who am I", about: "The member you are signed in as.", query: true, destructive: false },
  "access.member": { title: "Member", about: "One member: their profile, teams, access, and the agents they answer for.", query: true, destructive: false },
  "access.members": { title: "Members", about: "Everyone in the organization, people and agents. A guest sees those they share a place with.", query: true, destructive: false },
  "access.organization": { title: "Organization", about: "The organization's name and settings.", query: true, destructive: false },
  "access.picture": { title: "Picture", about: "A member's picture.", query: true, destructive: false },
  "access.place": { title: "Who has access", about: "Who was given access to a team, repository or channel, and who can read it without that. Owners and administrators manage every place except private channels.", query: true, destructive: false },
  "access.remove_from_team": { title: "Remove from team", about: "Takes a member out of a team, or lets you leave it. What they were given directly stays.", query: false, destructive: true },
  "access.remove_member": { title: "Remove from organization", about: "Takes someone out of the organization, or lets you leave it. Their access and tokens end at once, their agents pause, and what they made stays.", query: false, destructive: true },
  "access.revoke_token": { title: "Revoke access token", about: "Stops an access token, and any made with it, from working at once. Administrators can revoke anyone's.", query: false, destructive: true },
  "access.set_profile": { title: "Edit profile", about: "Changes the name, description or picture of you, or of an agent you answer for.", query: false, destructive: false },
  "access.set_role": { title: "Change role", about: "Changes a member's role in the organization. Only an owner can appoint or change owners and administrators.", query: false, destructive: true },
  "access.set_sponsor": { title: "Become sponsor", about: "Makes you, another person or a team accountable for an agent. A paused agent continues with whatever its new sponsor can do.", query: false, destructive: true },
  "access.team": { title: "Team", about: "One team: who is in it and what it can reach.", query: true, destructive: false },
  "access.teams": { title: "Teams", about: "The teams you can see.", query: true, destructive: false },
  "access.tokens": { title: "Access tokens", about: "Access tokens of you or an agent you answer for: what each is limited to and when it was last used.", query: true, destructive: false },
  "access.who": { title: "Who did this", about: "The names to show beside something: the member, their sponsor if it is an agent, and the program that acted for them.", query: true, destructive: false },
  "access.withdraw_invitation": { title: "Withdraw invitation", about: "Stops an invitation from being accepted.", query: false, destructive: true },
  "code.branches": { title: "Branches", about: "A repository's branches, by name, with the commit each is at.", query: true, destructive: false },
  "code.create": { title: "New repository", about: "Creates an empty repository, with you managing it. Push to it with Git, or add files here.", query: false, destructive: false },
  "code.push": { title: "Move branches", about: "Creates, moves or deletes branches and tags, to commits that are already in the repository. The rules for each branch apply, as with git push.", query: false, destructive: true },
  "code.remove_rule": { title: "Remove branch rule", about: "Ends a rule. The branches it covered can then change without it. What it said stays on record.", query: false, destructive: true },
  "code.repositories": { title: "Repositories", about: "The repositories you can read, by name.", query: true, destructive: false },
  "code.repository": { title: "Repository", about: "One repository: its settings, who can see it, and what you can do in it.", query: true, destructive: false },
  "code.rule_history": { title: "Rule history", about: "Every version of a branch rule, oldest first, with who set it and when.", query: true, destructive: false },
  "code.rules": { title: "Branch rules", about: "What has to be true before branches change: who can push, checks, approvals, evidence, and the merge queue.", query: true, destructive: false },
  "code.set_rule": { title: "Set branch rule", about: "Adds a rule for branches, or changes one. All rules that cover a branch apply together. Every change is recorded.", query: false, destructive: true },
  "code.tags": { title: "Tags", about: "A repository's tags, by name.", query: true, destructive: false },
  "files.discard": { title: "Discard upload", about: "Removes a file you uploaded and have not used anywhere.", query: false, destructive: false },
  "files.get": { title: "File", about: "What a file is, and its contents if it is small. Larger files have an address to download from.", query: true, destructive: false },
  "files.put": { title: "Upload file", about: "Uploads a small file that only you can see, to then use in a message, comment or release. Larger files go to the upload address.", query: false, destructive: false },
  "memory.accept": { title: "Accept fact", about: "Says that a fact that came from outside can be relied on. Until a person does this, trusted runs do not get it.", query: false, destructive: false },
  "memory.confirm": { title: "Still holds", about: "Says that a saved fact still holds, which makes it current again.", query: false, destructive: false },
  "memory.correct": { title: "Correct fact", about: "Changes what a saved fact says. What it said before is kept with it.", query: false, destructive: false },
  "memory.restore": { title: "Restore fact", about: "Takes back that a fact was retired.", query: false, destructive: false },
  "memory.retire": { title: "Retire fact", about: "Says that a saved fact no longer holds. It is kept, and left out of searches and of what agents start with.", query: false, destructive: false },
  "memory.save": { title: "Remember", about: "Saves a lasting fact about a team's or repository's work, such as \"the test database must be reset by hand\". Search first, and correct what is there instead of saving it twice.", query: false, destructive: false },
  "memory.search": { title: "Memory", about: "Searches the facts saved about a team or repository. Without words, the most recently confirmed ones.", query: true, destructive: false },
  "proposals.ask": { title: "Break down a goal", about: "Asks for a goal to be broken into linked tickets. An agent proposes them, and nothing is created until someone accepts the proposal.", query: false, destructive: false },
  "proposals.create": { title: "New tickets from proposal", about: "Creates everything in a proposal in one step. If it was made for a ticket, what is created becomes part of that ticket.", query: false, destructive: false },
  "proposals.drop": { title: "Drop proposal", about: "Puts a proposal aside without creating anything. It can still be read.", query: false, destructive: false },
  "proposals.get": { title: "Proposal", about: "What was proposed for a goal, and what became of it.", query: true, destructive: false },
  "proposals.list": { title: "Proposals", about: "Goals that were asked to be broken into tickets, latest first. Those still open, unless you ask for the others.", query: true, destructive: false },
  "proposals.write": { title: "Write proposal", about: "Proposes the tickets and links for a goal, or replaces what was proposed. Nothing is created yet. Give each ticket a name to link others to it, as $name.", query: false, destructive: false },
  "pulls.accept_content": { title: "Accept commits from outside", about: "Says that you read these exact commits and that they can be relied on. Checks and agents may then use them with the repository's secrets.", query: false, destructive: true },
  "pulls.accept_rules": { title: "Accept change to rules", about: "Accepts what these exact commits do to code owners, critical paths, or the definitions of checks. For those who manage the repository.", query: false, destructive: true },
  "pulls.approve": { title: "Approve", about: "Says that a version of a pull request should merge. It counts if you have write access and did not work on it yourself, unless the branch's rules say otherwise.", query: false, destructive: false },
  "pulls.ask_review": { title: "Ask for review", about: "Asks members or teams to review a pull request, or to look again after changes. Can also take a request back.", query: false, destructive: false },
  "pulls.auto_merge": { title: "Merge when ready", about: "Merges a pull request, or adds it to the merge queue, as soon as nothing is missing any more. New commits do not stop it.", query: false, destructive: false },
  "pulls.close": { title: "Close", about: "Closes a pull request without merging it. It can be reopened while its branch exists.", query: false, destructive: false },
  "pulls.commits": { title: "Commits", about: "The commits of a pull request that its target branch does not have, oldest first.", query: true, destructive: false },
  "pulls.create": { title: "New pull request", about: "Proposes the commits of a branch for another branch. Say what was asked and what changes, or link the ticket.", query: false, destructive: false },
  "pulls.edit": { title: "Edit pull request", about: "Changes what a pull request says, the branch it goes into, the tickets it closes, or what it waits for. Leave out what stays. Sending the description again confirms that it fits the latest commits.", query: false, destructive: false },
  "pulls.get": { title: "Pull request", about: "One pull request: what it is for, its reviews, and everything it still needs before it can merge.", query: true, destructive: false },
  "pulls.list": { title: "Pull requests", about: "Pull requests you can see, newest first: open ones, or finished ones. Narrow them by repository, author or reviewer.", query: true, destructive: false },
  "pulls.merge": { title: "Merge", about: "Merges a pull request into its branch, if nothing is missing any more. Where the branch has a merge queue, add it to that instead.", query: false, destructive: true },
  "pulls.ready": { title: "Mark ready", about: "Says that a draft is ready for review.", query: false, destructive: false },
  "pulls.remark": { title: "Review without a verdict", about: "Says what you think of a version without approving it or asking for changes.", query: false, destructive: false },
  "pulls.reopen": { title: "Reopen", about: "Opens a closed pull request again, with whatever its branch has now.", query: false, destructive: false },
  "pulls.request_changes": { title: "Request changes", about: "Says what has to change first. If you have write access, this holds up the merge until you approve or someone who manages the repository sets it aside.", query: false, destructive: false },
  "pulls.set_aside_review": { title: "Set review aside", about: "Makes a review stop counting, with a reason. Reviewers can do this with their own, and those who manage the repository with any.", query: false, destructive: false },
  "pulls.try_merge": { title: "Test with the latest version", about: "Puts the pull request together with its target branch as that is now, so that checks run on exactly what would land.", query: false, destructive: false },
  "pulls.unready": { title: "Mark as draft", about: "Says that a pull request is not ready after all. It leaves the merge queue if it is in it.", query: false, destructive: false },
  "pulls.versions": { title: "Versions", about: "Every version of a pull request's commits, with who pushed it and when.", query: true, destructive: false },
  "teams.set_workflow": { title: "Change team workflow", about: "Replaces how a team works. Read it first, change what you want, and send all of it back.", query: false, destructive: false },
  "teams.workflow": { title: "Team workflow", about: "How a team works: its statuses, types and fields, how long holds last, and what happens by itself.", query: true, destructive: false },
  "templates.get": { title: "Template", about: "A ticket template: what it asks for and what it creates.", query: true, destructive: false },
  "templates.list": { title: "Templates", about: "The ticket templates of a team, by name.", query: true, destructive: false },
  "templates.remove": { title: "Remove template", about: "Removes a template. Tickets created from it stay.", query: false, destructive: true },
  "templates.save": { title: "Save template", about: "Saves a group of linked tickets to create again later. Write {{name}} in a text for what differs each time, and list it as a parameter.", query: false, destructive: false },
  "templates.save_ticket": { title: "Save as template", about: "Saves a ticket, all its parts, and the links among them as a template. Edit it afterwards to say what differs each time.", query: false, destructive: false },
  "templates.use": { title: "Create from template", about: "Creates every ticket and link of a template in one step.", query: false, destructive: false },
  "tickets.accept": { title: "Accept text", about: "Says that a ticket's text, exactly as it is now, can be relied on, although it came from outside. Runs that read it may then use secrets. Takes a person with write access.", query: false, destructive: false },
  "tickets.apply": { title: "Change many tickets", about: "Creates, edits and links up to 500 tickets in one request. Either all of it happens or none of it. Give a new ticket a name to link others to it, as $name.", query: false, destructive: false },
  "tickets.cancel": { title: "Cancel ticket", about: "Closes a ticket without doing it. Whoever waits on it is told.", query: false, destructive: false },
  "tickets.claim": { title: "Claim", about: "Takes a ticket that is ready and assigns it to you, so that nobody else works on it. The answer has the epoch to quote when changing its status.", query: false, destructive: false },
  "tickets.claim_next": { title: "Claim next", about: "Claims the first ready ticket of a team in one step. No ticket in the answer means nothing is ready for you.", query: false, destructive: false },
  "tickets.conflicts": { title: "Conflicts", about: "Edits made offline that could not be combined with what others did, oldest first. Nothing of them is lost.", query: true, destructive: false },
  "tickets.context": { title: "Starting context", about: "What you need to begin on a ticket: what it asks for, where the work stands, what it waits on and is part of, decisions, guidance of its repositories, and what is remembered about them. You set how long it may be, and are told what was left out and how to get it.", query: true, destructive: false },
  "tickets.create": { title: "New ticket", about: "Creates a ticket in a team, ready to start unless you put it in the backlog. From someone without write access it waits in triage. While you hold another ticket, the new one is linked to it as found along the way.", query: false, destructive: false },
  "tickets.finish": { title: "Finish", about: "Marks a ticket you hold as done. Refused while something is missing, unless you manage the team and say why it is done anyway.", query: false, destructive: false },
  "tickets.get": { title: "Ticket", about: "One ticket with what it waits on, what waits on it, its parts, its pull requests, and where the work stands.", query: true, destructive: false },
  "tickets.guidance": { title: "Repository guidance", about: "What a repository tells whoever works in it, in full.", query: true, destructive: false },
  "tickets.hand_back": { title: "Hand back for review", about: "Says that the open pull request for a ticket you hold is ready to be looked at again.", query: false, destructive: false },
  "tickets.history": { title: "Ticket history", about: "Everything that happened to a ticket, latest first, with who did it, for whom, and through which route.", query: true, destructive: false },
  "tickets.link": { title: "Link tickets", about: "Links a ticket to another, or makes it wait on a pull request, a run, or a decision. Refused if work would then wait on itself in a circle.", query: false, destructive: false },
  "tickets.list": { title: "Tickets", about: "Tickets without their texts: open ones most urgent first and then oldest first, or closed ones latest first. Name a team, a project, a cycle, a parent, or an assignee to look in.", query: true, destructive: false },
  "tickets.move": { title: "Move to another team", about: "Moves a ticket to another team. Its identifier, links and history stay. Fields the new team does not have are dropped.", query: false, destructive: false },
  "tickets.note": { title: "Write note", about: "Records where the work on a ticket stands, for whoever continues it: progress, findings, and what to do next. Only the holder can, and it keeps the hold.", query: false, destructive: false },
  "tickets.notes": { title: "Notes", about: "The notes on a ticket, latest first. The first says where the work stands now.", query: true, destructive: false },
  "tickets.pull": { title: "Get tickets for offline use", about: "Every ticket of a team with its links, or only what changed since you last asked. Keep `position` and send it next time, and with edits made in between.", query: true, destructive: false },
  "tickets.put_off": { title: "Put off", about: "Keeps a ticket and its parts from being ready until a time. Anyone who holds it keeps it.", query: false, destructive: false },
  "tickets.ready": { title: "Ready work", about: "Tickets that you can start now: not started, not held, not put off, and waiting on nothing. Most urgent first, then oldest.", query: true, destructive: false },
  "tickets.release": { title: "Release", about: "Gives a ticket you hold back, so that someone else can take it. Leave a note first about where it stands.", query: false, destructive: false },
  "tickets.renew": { title: "Renew hold", about: "Keeps your hold on a ticket for longer. Editing the ticket and writing notes do so too.", query: false, destructive: false },
  "tickets.reopen": { title: "Reopen", about: "Opens a closed ticket again. What waited on it waits again.", query: false, destructive: false },
  "tickets.set_status": { title: "Change status", about: "Moves a ticket to one of the team's statuses. With write access you can plan it, put it in the backlog, or move it within its category. Any other move needs manage access, and stands until the next event.", query: false, destructive: false },
  "tickets.settle_conflict": { title: "Settle conflict", about: "Decides an edit made offline: take it, or keep what the ticket says now.", query: false, destructive: false },
  "tickets.summarize": { title: "Summarize ticket", about: "Writes a better summary of a closed ticket than the one made by itself. Readers get it instead of the full text, which stays available.", query: false, destructive: false },
  "tickets.sync": { title: "Send offline edits", about: "Brings in what was done to tickets without a connection. Edits to different fields combine. An edit to a field that someone else changed meanwhile, or a link that would close a circle, is kept as a conflict to settle.", query: false, destructive: false },
  "tickets.take_over": { title: "Take over", about: "Ends someone's hold on a ticket and gives it to you or to someone you name. Needs manage access and a reason.", query: false, destructive: false },
  "tickets.unlink": { title: "Remove link", about: "Removes a link of a ticket. A ticket closed as a duplicate is reopened instead.", query: false, destructive: false },
  "tickets.update": { title: "Edit ticket", about: "Changes what a ticket says. Only what you send changes, and anyone with write access can do it while someone else holds the ticket.", query: false, destructive: false },
  "tickets.why": { title: "Why not ready", about: "What keeps a ticket from being started: what it waits on directly, and what is at the bottom of that.", query: true, destructive: false },
};

/** What each kind of event says happened. */
export const events: Record<string, string> = {
  "access.given": "A member or team was given a new access level to a place, higher or lower.",
  "agent.sponsor_changed": "Someone else became accountable for an agent.",
  "branch.deleted": "A branch was deleted.",
  "branch.moved": "Commits were pushed or merged to a branch, or a branch was created.",
  "branch_rule.changed": "A rule for branches was added, changed or removed.",
  "branch_rule.would_refuse": "A rule that only reports would have refused a change to a branch.",
  "check.reported": "A check passed or failed on an exact version of the code.",
  "invitation.accepted": "Someone accepted an invitation.",
  "invitation.sent": "Someone was invited to the organization.",
  "invitation.withdrawn": "An invitation was withdrawn.",
  "member.added": "Someone joined the organization, or an agent was created.",
  "member.changed": "A member's name, description or picture changed.",
  "member.removed": "Someone left the organization or was removed from it.",
  "member.role_changed": "A member was given another role in the organization.",
  "memory.accepted": "A person said that a fact from outside can be relied on.",
  "memory.confirmed": "Someone said that a saved fact still holds.",
  "memory.corrected": "A saved fact was corrected.",
  "memory.restored": "A retired fact holds again.",
  "memory.retired": "A saved fact no longer holds.",
  "memory.saved": "A lasting fact was saved.",
  "organization.changed": "A setting of the whole organization changed.",
  "proposal.asked": "Someone asked for a goal to be broken into tickets. A workflow can start an agent on this.",
  "proposal.created": "The tickets of a proposal were created.",
  "proposal.dropped": "A proposal for tickets was dropped.",
  "proposal.written": "Tickets were proposed for a goal, or the proposal was edited.",
  "pull.accepted": "A person accepted content from outside, or a change to the rules for judging changes.",
  "pull.auto_merge": "Someone asked for a pull request to merge once it is ready, or took that back.",
  "pull.created": "A pull request was opened, perhaps as a draft.",
  "pull.edited": "A pull request's title, description, links or target branch changed.",
  "pull.merged": "A pull request was merged.",
  "pull.moved": "A pull request was marked ready or not ready, queued, taken out of the queue, closed, or reopened.",
  "pull.needs_work": "Something a pull request still needs waits on its author, or nothing does any more.",
  "pull.reverted": "A merged pull request was taken back by another one.",
  "pull.review_asked": "Someone was asked to review a pull request.",
  "pull.review_set_aside": "A review no longer counts.",
  "pull.reviewed": "Someone approved a pull request, asked for changes, or commented on it.",
  "pull.tried": "The files a pull request would leave on its target branch are ready for checks to run on.",
  "pull.updated": "A pull request has new commits.",
  "repository.changed": "A repository was renamed, or its settings changed.",
  "repository.created": "A repository was created.",
  "tag.deleted": "A tag was deleted.",
  "tag.moved": "A tag was created or moved.",
  "team.changed": "A team's name or visibility changed.",
  "team.created": "A team was created.",
  "team.joined": "A member was added to a team.",
  "team.left": "A member left a team or was taken out of it.",
  "team.workflow_changed": "Someone changed how a team works.",
  "template.removed": "A ticket template was removed.",
  "template.saved": "A ticket template was saved.",
  "template.used": "Tickets were created from a template.",
  "ticket.accepted": "A person said that a ticket's text can be relied on, although it came from outside.",
  "ticket.assigned": "A ticket was assigned to someone, or to no one.",
  "ticket.blocker_cancelled": "Something a ticket waited on was cancelled and will not be done.",
  "ticket.changed": "Someone edited a ticket.",
  "ticket.claimed": "Someone claimed a ticket and holds it.",
  "ticket.closed": "A ticket was finished, cancelled, or closed as a duplicate.",
  "ticket.conflict": "An edit made offline could not be combined with what others did.",
  "ticket.conflict_settled": "Someone decided what to do with an edit made offline.",
  "ticket.created": "A ticket was created.",
  "ticket.hold_expired": "A hold on a ticket ran out, so others can take it.",
  "ticket.linked": "A ticket was linked to another, or to something it waits on.",
  "ticket.moved": "A ticket changed status.",
  "ticket.moved_team": "A ticket moved from one team to another.",
  "ticket.must_wait": "A ticket that someone holds waits on something again.",
  "ticket.noted": "The holder wrote down where the work stands.",
  "ticket.ready": "What a ticket waited on has finished, so it can be started.",
  "ticket.released": "The holder gave a ticket back.",
  "ticket.reopened": "A closed ticket was opened again.",
  "ticket.step_removed": "A temporary ticket was removed, leaving a line on its parent.",
  "ticket.summarized": "A closed ticket was summarized, so that it costs less to read.",
  "ticket.support_changed": "The evidence for an acceptance criterion changed.",
  "ticket.taken_over": "Someone with manage access took a ticket over from its holder.",
  "ticket.unlinked": "A link of a ticket was removed.",
  "token.added": "A member created an access token.",
  "token.revoked": "An access token was revoked.",
};
