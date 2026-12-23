// Written by `cargo xtask generate` from the operation registry. Do not edit.

export type ActStep = {
  input?: unknown;
  /** Any operation, such as `tickets.create`. */
  op: string;
};
export type ActionName = "view" | "comment" | "view_transcript" | "edit" | "approve" | "start_workflow" | "answer_decision" | "accept_untrusted" | "change_workflow" | "manage_secrets" | "control_runs" | "change_policy" | "accept_rule_change";
export type AgentStep = {
  /** The agent's identifier. */
  agent: string;
  /** The most this step may cost, in dollars, within the run's limit. The run's limit if left out. */
  dollars?: number | null;
  /** What it should do. `{{ }}` values are given to it as information, not as instructions. */
  task: string;
};
export type AskStep = {
  /** The step fails if nobody answers in time. No answer is never an approval. */
  hours?: number | null;
  /** Members who can answer. Anyone with write access if left out. */
  of?: (string)[];
  options: (string)[];
  question: string;
  /** Which option is recommended. */
  recommend?: string | null;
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
  /** The branches it covers: a name, or a pattern such as `release/*`. */
  pattern: string;
  push?: MayPush;
  /** The merge queue is the only way in. */
  queue?: boolean;
  /** Say what it would have refused, and refuse nothing. */
  report_only?: boolean;
};
/** A limit on money that runs share (G16). Amounts are in millionths of a dollar. */
export type Budget = {
  aside: number;
  /** `run:…`, `workflow:…`, `team:…`, `repo:…`, or `org`. */
  id: string;
  limit: number;
  /** `spent` starts again from nothing after this many milliseconds. Never, if absent. */
  period?: number | null;
  place: Scope;
  since: number;
  spent: number;
};
export type CallStep = {
  body?: unknown;
  headers?: Record<string, string>;
  /** Keep only the status. An answer comes from outside, so a run that keeps one is given no secrets afterwards. */
  ignore_answer?: boolean;
  /** `GET` if left out. */
  method?: string | null;
  url: string;
};
/** A limit on what a token or a run may do, whoever is behind it. */
export type Caps = {
  /** The limit for places not listed in `places`. */
  elsewhere: LevelName;
  /** The only operations allowed: names such as `tickets.claim`, or `tickets.*` for a whole area. Every operation, if left out. */
  operations?: (string)[] | null;
  places: Record<string, LevelName>;
};
/** A pass or fail result about exact contents. Every result is kept, so a check that failed and then passed on the same contents can be recognised as unreliable (MQ-5, CI-8). */
export type Check = {
  contents: RepoContents;
  name: string;
  /** The outside service that reported it (CI-19). Shown as reported, always. */
  reported_by?: string | null;
  /** In order. */
  results: (CheckResult)[];
  run?: string | null;
  state: CheckState;
  /** The workflow and version that defines it, or absent for a reported one. */
  workflow?: (unknown)[] | null;
};
export type CheckResult = {
  at: number;
  attempt: number;
  passed: boolean;
  /** The run that gave it. Absent for a result reported by another service. */
  run?: string | null;
};
export type CheckState = "running" | "passed" | "failed" | "none";
export type ConsideredEvent = {
  at: number;
  /** The event as conditions saw it. */
  event: unknown;
  id: string;
  outcome: EventOutcome;
  place: Scope;
  /** The run started from it later, on purpose. */
  replayed?: string | null;
  /** The log position of the event. */
  seq: number;
  workflow: string;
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
/** What became of an event for one workflow (G10, WF-19). */
export type EventOutcome = {
  started: {
  run: string;
};
} | {
  not: {
  reason: NotStartedReason;
  why: string;
};
};
/** Evidence a change has to come with (EV-21). */
export type EvidenceDemand = {
  /** At least one claim supported at this level or a stronger one. */
  at_least: Strength;
  /** Changes to paths these patterns cover, such as `billing/**`. All changes, if empty. */
  paths?: (string)[];
};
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
/** Access given to a member or a team. */
export type Grant = {
  level: LevelName;
  scope: Scope;
  subject: Subject;
};
/** A time-limited hold on a ticket. */
export type Hold = {
  /** Quote this to act as the holder. It goes up each time the ticket is claimed. */
  epoch: number;
  holder: string;
  /** Milliseconds since 1970. Absent when the hold does not run out. */
  until?: number | null;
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
export type LevelName = "none" | "read" | "write" | "manage";
export type LinkKind = "blocked_by" | "child_of";
export type Machine = {
  added_at: number;
  added_by: string;
  /** The group that steps can ask for with `machines`. */
  group: string;
  id: string;
  name: string;
  /** It does work only for this team or repository, or for all if this is `org`. */
  place: Scope;
  /** When it last took, reported or asked for work. */
  seen_at: number;
};
export type MachineList = {
  /** It was heard from in the last two minutes. */
  answering: boolean;
  doing: (StepRun)[];
  machine: Machine;
};
export type MachineSize = "small" | "medium" | "large";
/** Everything a machine needs to carry out a step. */
export type MachineWork = {
  /** For an agent, with its task's values filled in. */
  agent?: AgentStep | null;
  attempt: StepAttempt;
  /** For a command. */
  command?: string | null;
  /** The contents to work on. */
  contents?: RepoContents | null;
  env: Record<string, string>;
  /** Say something before this, or the step is given to another machine. */
  hold_until: number;
  image?: string | null;
  kind: StepKind;
  name: string;
  /** The only network addresses it may reach. */
  reach: (string)[];
  /** The names of secrets to ask for with `machines.secrets`, and to set in the environment. */
  secrets: (string)[];
  size: MachineSize;
  /** When it has to have ended, in milliseconds since 1970. */
  until: number;
  workflow: string;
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
export type NotStartedReason = "condition" | "overlap" | "too_many" | "loop" | "emergency" | "paused" | "access" | "broken";
/** A Git object identifier: 40 hexadecimal digits. */
export type Oid = string;
/** A place and its visibility. */
export type Place = {
  name: string;
  scope: Scope;
  visibility: VisibilityName;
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
/** An exact version of a repository's contents. */
export type RepoContents = {
  commit: string;
  repo: string;
};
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
  /** Milliseconds since 1970. */
  set_at: number;
  set_by: string;
  /** Goes up by one with each change. */
  version: number;
};
export type Run = {
  /** Runs about the same subject take turns (WF-11). */
  about: string;
  /** When it next looks at its own time limits. */
  alarm?: number | null;
  /** Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. */
  asked_by?: string | null;
  cause: RunCause;
  /** Set aside for cleanup and not used yet, in millionths of a dollar. */
  cleanup_aside: number;
  /** The contents its checks speak about. */
  contents?: RepoContents | null;
  created_at: number;
  created_seq: number;
  /** How many runs led to this one (WF-13). */
  depth: number;
  /** The budgets it draws on, its own first. */
  draws: (string)[];
  ended_at?: number | null;
  /** Has a step run by an agent, so an emergency stop covers it. */
  has_agent: boolean;
  id: string;
  inputs: Record<string, never>;
  limits: WorkflowLimits;
  name: string;
  /** In words, why it is where it is: what it waits for, or how it ended. */
  note: string;
  /** What it gives back to a run that started it. */
  output?: unknown;
  pause?: RunPause | null;
  place: Scope;
  since?: number | null;
  /** Any step was started, so stopping it cleans up. */
  started: boolean;
  started_at?: number | null;
  state: RunState;
  /** It has executed or read untrusted content (ACC-14). */
  untrusted: boolean;
  version: number;
  /** Milliseconds spent running, up to `since`. Waiting and pauses do not count. */
  worked: number;
  workflow: string;
};
/** What started a run (WF-14). */
export type RunCause = {
  by: RunStartedBy;
  /** Read as `event` in conditions and values: `kind`, `subject`, `place`, `data`, `at` and `actor`. */
  event: unknown;
  /** Who started it by hand. */
  member?: string | null;
  /** The run this one repeats (WF-15). */
  repeats?: string | null;
  /** It was started again on purpose from an event considered before (G10). */
  replays?: string | null;
  /** The run whose step or event started this one. */
  run?: string | null;
};
export type RunPause = {
  at: number;
  by?: string | null;
  cause: RunPauseCause;
  /** When it is cancelled if nobody resumes it. The clock stands still in an emergency stop. */
  until: number;
  was_cancelling: boolean;
};
export type RunPauseCause = "person" | "budget" | "emergency" | "owner" | "parent";
export type RunStartedBy = "event" | "schedule" | "request" | "hand" | "workflow" | "plumbline";
export type RunState = "running" | "paused" | "succeeded" | "failed" | "cancelled" | "queued" | "waiting" | "cancelling";
/** A place with its own access: `org`, `team:…`, `repo:…`, `channel:…`, `member:…`. Everything stored is in exactly one, and access is never set on anything smaller. */
export type Scope = string;
/** What can be seen of a secret. Its value cannot be read back by anyone. */
export type Secret = {
  /** Only runs for these branches are given it, such as `main` or `release/*`. Any, if empty. */
  branches: (string)[];
  id: string;
  name: string;
  /** For a secret of the organization: the only teams and repositories whose workflows are given it. All of them, if empty. */
  only_for: (Scope)[];
  place: Scope;
  set_at: number;
  set_by: string;
  used_at?: number | null;
};
export type Status = "backlog" | "not_started" | "in_progress" | "done" | "cancelled";
export type Step = {
  level: LevelName;
  reason: Reason;
  /** The team, sponsor or person it comes through. */
  through?: Subject | null;
};
export type StepAfter = "success" | "failure" | "any";
/** One attempt at a step, as whoever does it knows it. */
export type StepAttempt = {
  at: number;
  attempt: number;
  item: number;
  run: string;
};
/** A runner's hold on a step. */
export type StepHold = {
  runner: string;
  /** When another runner may take the step if this one says nothing. */
  until: number;
};
export type StepIfUnknown = "retry" | "fail" | "ask";
export type StepKind = "command" | "agent" | "ask" | "act" | "call" | "wait" | "workflow";
/** A step of a run, or one item of a step with `each`. */
export type StepRun = {
  /** Set aside for the current attempt, in millionths of a dollar. */
  aside: number;
  /** The step's position in the workflow, from 0. */
  at: number;
  /** How many times it was started. Whoever does it quotes this, so that a late answer from an earlier attempt is recognised and ignored. */
  attempt: number;
  /** The kind of event it waits for. */
  awaits?: string | null;
  /** The run it started. */
  child?: string | null;
  /** What all attempts cost together. */
  cost: number;
  /** The decision it asked for. */
  decision?: string | null;
  /** What `each` stands for in this item. */
  each?: unknown;
  ended_at?: number | null;
  failures: number;
  hold?: StepHold | null;
  id: string;
  /** 0 for the step itself, and from 1 for the items of `each`. */
  item: number;
  /** The number of items, once they are known. The step ends when they all have. */
  items?: number | null;
  kind: StepKind;
  /** The machines it asks for, or empty for any. */
  machines: string;
  name: string;
  /** In words, why it was skipped, failed, or is waiting. */
  note: string;
  /** The log position at which it was offered to runners. */
  offered?: number | null;
  /** What it answered, read by later steps as `steps.id.output`. */
  output?: unknown;
  place: Scope;
  /** The run whose result this is, when a repeat kept what had succeeded. */
  reused_from?: string | null;
  run: string;
  started_at?: number | null;
  state: StepState;
  /** When its attempt, its wait, or the delay before trying again is over. */
  until?: number | null;
};
export type StepState = "pending" | "running" | "waiting" | "succeeded" | "failed" | "skipped" | "cancelled" | "unknown";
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
export type Ticket = {
  /** How many times it has been claimed. */
  claims: number;
  created_at: number;
  created_by: string;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  description: string;
  hold?: Hold | null;
  id: string;
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  status: Status;
  team: string;
  title: string;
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
export type VisibilityName = "public" | "organization" | "private" | "sealed";
/** `minutes`, or `event` with an optional condition. */
export type WaitStep = {
  /** The step fails if the event has not come by then. */
  at_most_minutes?: number | null;
  event?: string | null;
  minutes?: number | null;
  /** About the event awaited, as `event`. The run's own is `cause`. */
  when?: string | null;
};
export type Workflow = {
  about: string;
  created_at: number;
  created_by: string;
  id: string;
  /** The event kinds it listens to, and where. */
  listens: ((unknown)[])[];
  /** Events that matched while it was paused. */
  missed: number;
  name: string;
  /** Accountable for what it does. It can never do more than they can (ACC-12). */
  owner: string;
  /** The team, repository or organization it belongs to. */
  place: Scope;
  status: WorkflowStatus;
  /** The version that runs. Versions count from 1. */
  version: number;
};
export type WorkflowAsStep = {
  /** The workflow's identifier. */
  id: string;
  inputs?: Record<string, never>;
};
export type WorkflowDefinition = {
  /** What it is for, in a sentence. */
  about?: string;
  /** Asked for when it is started by hand or by another workflow. Read as `inputs.name`. */
  inputs?: (WorkflowInput)[];
  limits?: WorkflowLimits;
  /** What it may do, beyond reading its own repository or team. */
  may?: WorkflowPermissions;
  name: string;
  /** What starts it. Without any, it never starts. */
  on?: (WorkflowTrigger)[];
  /** What a workflow that runs this one gets back, such as `{ link = "{{ steps.build.output }}" }`. */
  outputs?: Record<string, never>;
  steps?: (WorkflowStep)[];
  /** What runs are about, for `limits.overlap`. The event's subject if left out, such as `ticket:k3f9`. */
  subject?: string | null;
  /** Checked for every trigger, after the trigger's own `when`. */
  when?: string | null;
};
export type WorkflowInput = {
  about?: string;
  /** Without one, the input has to be given. */
  default?: unknown;
  kind?: WorkflowInputKind;
  name: string;
  /** For a choice. */
  options?: (string)[];
};
export type WorkflowInputKind = "text" | "number" | "yes_no" | "choice";
/** Limits that hold even when the author sets none (WF-10). */
export type WorkflowLimits = {
  /** Runs at the same time. 20 if left out. More wait in line. */
  at_once?: number | null;
  /** The most one run may cost, in dollars. 5 if left out. */
  dollars?: number | null;
  /** For a whole run, not counting time paused or waiting. 60 if left out. */
  minutes?: number | null;
  /** What to do when a run about the same thing has not ended. */
  overlap?: WorkflowOverlap;
  /** How long a run may stay paused before it is cancelled. 72 if left out. */
  paused_hours?: number | null;
  /** Runs started in any hour. 120 if left out. More are not started, and the reason is recorded. */
  per_hour?: number | null;
};
export type WorkflowOverlap = "cancel_older" | "skip" | "both" | "wait";
export type WorkflowPermissions = {
  /** Places it can manage, which few workflows need. */
  manage?: (Scope)[];
  /** Network addresses its commands and calls can reach, such as `registry.npmjs.org`. */
  reach?: (string)[];
  /** Places it can read, such as `repo:site`. */
  read?: (Scope)[];
  /** Secrets that its steps can name. */
  secrets?: (string)[];
  /** Places it can change. */
  write?: (Scope)[];
};
/** Something wrong with a workflow, and where (WF-6). */
export type WorkflowProblem = {
  /** The field it is about, such as `needs`. */
  field: string;
  /** The line in the text, if it could not be read at all. */
  line?: number | null;
  message: string;
  /** The step it is in, by position from 0. */
  step?: number | null;
};
export type WorkflowStatus = "on" | "draft" | "paused" | "removed";
/** Exactly one of `run`, `agent`, `ask`, `act`, `call`, `wait` and `workflow`. */
export type WorkflowStep = {
  act?: ActStep | null;
  after?: StepAfter;
  agent?: AgentStep | null;
  ask?: AskStep | null;
  call?: CallStep | null;
  /** Reports its result as a check with this name, for the version the run is about. */
  check?: string | null;
  /** Runs when everything else has ended, also after a failure or when the run is cancelled. */
  cleanup?: boolean;
  /** Runs the step once for each item: a list, or one value such as `{{ steps.find.output }}`. Read the item as `each`. */
  each?: unknown;
  /** For commands and agents. */
  env?: Record<string, string>;
  /** Short name for use in other steps, such as `test`. */
  id: string;
  /** What to do when nobody knows whether it happened. */
  if_unknown?: StepIfUnknown;
  /** The image it runs in. */
  image?: string | null;
  /** The group of machines that runs it. Any that this place may use, if left out. */
  machines?: string | null;
  /** The run goes on, and can succeed, if this step fails. */
  may_fail?: boolean;
  /** 15 if left out. A wait or a question has no limit of its own. */
  minutes?: number | null;
  name?: string;
  /** Steps that have to end first. The step before it if left out. Empty to start at once. */
  needs?: (string)[] | null;
  /** Whether doing it twice does no harm. Yes if left out, except for calls that are not `GET`. */
  repeatable?: boolean | null;
  /** How many more times to try after a failure. */
  retries?: number;
  /** The first delay before trying again, doubled each time. 10 if left out. */
  retry_seconds?: number | null;
  /** A command, run by `bash -e`. Give it values through `env`, not with `{{ }}`, so that text other people wrote is never read as a command. */
  run?: string | null;
  /** Secrets given to this step only, as environment variables of the same name. */
  secrets?: (string)[];
  size?: MachineSize;
  wait?: WaitStep | null;
  /** A condition. The step is skipped if it does not hold. */
  when?: string | null;
  workflow?: WorkflowAsStep | null;
};
/** Exactly one of `event`, `schedule`, `request`, `by_hand` and `called`. */
export type WorkflowTrigger = {
  /** Someone with write access can start it, giving its inputs. */
  by_hand?: boolean;
  /** Another workflow can run it as a step. */
  called?: boolean;
  /** Something that happened in Plumbline, such as `ticket.closed`. */
  event?: string | null;
  /** With `by_hand`: whoever starts it can do through it what they could not do themselves (FAC-26). Otherwise a run they start is limited to their own access too. */
  lends_access?: boolean;
  /** Where it happened, such as `team:core`. The workflow's own place if left out. */
  place?: Scope | null;
  /** An incoming web request to the workflow's address with this name at its end. */
  request?: string | null;
  /** Five fields: minute, hour, day of the month, month, day of the week. */
  schedule?: string | null;
  /** With `request`: the name of the secret that the sender signs its requests with. */
  signed_with?: string | null;
  /** A condition, such as `event.data.branch == 'main'`. */
  when?: string | null;
  /** The time zone of the schedule, such as `America/Argentina/Buenos_Aires`. UTC if left out. */
  zone?: string | null;
};
/** One saved text of a workflow. Never changed afterwards (WF-5). */
export type WorkflowVersion = {
  at: number;
  by: string;
  definition: WorkflowDefinition;
  number: number;
  place: Scope;
  /** As it was written, with its comments. */
  text: string;
  workflow: string;
};
export type WorkflowVersionLine = {
  at: number;
  by: string;
  number: number;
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
  /** Lets agents work again. Runs that were paused stay paused unless you choose to continue them all. */
  "agents.lift_stop": { input: {
  place: Scope;
  /** Continue every run the stop paused. */
  resume?: boolean;
}; output: {
  /** Runs that were paused by it and have not ended. */
  runs: (string)[];
} };
  /** Stops all agent activity in a place at once. Every agent run there pauses, nothing is cleaned up, and no new one starts until it is lifted. */
  "agents.stop_all": { input: {
  /** `org`, a team or a repository. */
  place: Scope;
}; output: {
  at: number;
  by: string;
  place: Scope;
} };
  /** What a team, repository, workflow, run or the organization may spend, and has spent. Amounts are in millionths of a dollar. */
  "budgets.get": { input: {
  /** `org`, `team:…`, `repo:…`, `workflow:…` or `run:…`. */
  budget: string;
}; output: {
  /** Absent when nobody set one, so there is no limit here. */
  budget?: Budget | null;
} };
  /** Limits what a team, repository, workflow, run or the organization may spend. Work that does not fit is paused, not lost. */
  "budgets.set": { input: {
  /** `org`, `team:…`, `repo:…`, `workflow:…` or `run:…`. */
  budget: string;
  /** Start again from nothing after this many days. 30 if left out. A run's budget never starts again. */
  days?: number | null;
  dollars: number;
}; output: {
  aside: number;
  /** `run:…`, `workflow:…`, `team:…`, `repo:…`, or `org`. */
  id: string;
  limit: number;
  /** `spent` starts again from nothing after this many milliseconds. Never, if absent. */
  period?: number | null;
  place: Scope;
  since: number;
  spent: number;
} };
  /** Every check on one exact version of a repository, with all of its results. */
  "checks.list": { input: {
  commit: string;
  repo: string;
}; output: {
  checks: (Check)[];
} };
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
  /** Attaches one of your own machines to run commands and agents. Then start the runner program on it with the same key. */
  "machines.add": { input: {
  /** The group that steps ask for with `machines`. Empty if left out, for steps that do not ask. */
  group?: string;
  /** SHA-256, in lower-case hexadecimal, of a random key of at least 32 bytes. Plumbline never sees the key itself. */
  hash: string;
  name: string;
  /** `org` to work for everyone, or a team or repository to work only for that. */
  place: Scope;
}; output: {
  added_at: number;
  added_by: string;
  /** The group that steps can ask for with `machines`. */
  group: string;
  id: string;
  name: string;
  /** It does work only for this team or repository, or for all if this is `org`. */
  place: Scope;
  /** When it last took, reported or asked for work. */
  seen_at: number;
} };
  /** For the runner program: says how a step went. Only the current holder's answer counts. */
  "machines.finish": { input: {
  attempt: StepAttempt;
  /** The key its hash was given for. */
  key: string;
  machine: string;
  /** Why it failed, in a sentence. */
  note?: string;
  ok: boolean;
  /** Read by later steps as `steps.id.output`. At most 64 KB. */
  output?: unknown;
}; output: {
  /** False if the step was no longer this machine's to finish. */
  counted: boolean;
} };
  /** The machines attached to a place, whether each is answering, and what it is doing. */
  "machines.list": { input: {
  after?: string | null;
  place: Scope;
}; output: {
  items: (MachineList)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Detaches a machine. What it was doing is given to another. */
  "machines.remove": { input: {
  machine: string;
}; output: Record<string, never> };
  /** For the runner program: keeps its hold on a step, and learns whether to go on. */
  "machines.renew": { input: {
  attempt: StepAttempt;
  /** The key its hash was given for. */
  key: string;
  machine: string;
}; output: {
  /** If not, stop at once. The run was stopped or paused, or the step was given to another. */
  go_on: boolean;
  hold_until: number;
} };
  /** For the runner program: the values of the secrets of a step it holds. They are never kept in an answer to a command. */
  "machines.secrets": { input: {
  attempt: StepAttempt;
  /** The key its hash was given for. */
  key: string;
  machine: string;
}; output: {
  values: Record<string, string>;
} };
  /** For the runner program: takes the next step, held for a minute at a time. */
  "machines.take": { input: {
  /** What it is already doing. A step it holds and does not list here is given to it again, because the answer that gave it was lost. */
  doing?: (StepAttempt)[];
  /** The key its hash was given for. */
  key: string;
  machine: string;
}; output: {
  work?: MachineWork | null;
} };
  /** For the runner program: whether there is work this machine could take. */
  "machines.waiting": { input: {
  /** The key its hash was given for. */
  key: string;
  machine: string;
}; output: {
  work: boolean;
} };
  /** Stops a run. Its cleanup steps still run. */
  "runs.cancel": { input: {
  run: string;
}; output: {
  /** Runs about the same subject take turns (WF-11). */
  about: string;
  /** When it next looks at its own time limits. */
  alarm?: number | null;
  /** Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. */
  asked_by?: string | null;
  cause: RunCause;
  /** Set aside for cleanup and not used yet, in millionths of a dollar. */
  cleanup_aside: number;
  /** The contents its checks speak about. */
  contents?: RepoContents | null;
  created_at: number;
  created_seq: number;
  /** How many runs led to this one (WF-13). */
  depth: number;
  /** The budgets it draws on, its own first. */
  draws: (string)[];
  ended_at?: number | null;
  /** Has a step run by an agent, so an emergency stop covers it. */
  has_agent: boolean;
  id: string;
  inputs: Record<string, never>;
  limits: WorkflowLimits;
  name: string;
  /** In words, why it is where it is: what it waits for, or how it ended. */
  note: string;
  /** What it gives back to a run that started it. */
  output?: unknown;
  pause?: RunPause | null;
  place: Scope;
  since?: number | null;
  /** Any step was started, so stopping it cleans up. */
  started: boolean;
  started_at?: number | null;
  state: RunState;
  /** It has executed or read untrusted content (ACC-14). */
  untrusted: boolean;
  version: number;
  /** Milliseconds spent running, up to `since`. Waiting and pauses do not count. */
  worked: number;
  workflow: string;
} };
  /** One run: what started it, every step with its state and output, what it cost, and the runs it led to. */
  "runs.get": { input: {
  run: string;
}; output: {
  /** Pass as `expect` when changing the run. */
  at: number;
  definition: WorkflowDefinition;
  led_to: (Run)[];
  /** What it spent and what is set aside, in millionths of a dollar. */
  money?: Budget | null;
  run: Run;
  steps: (StepRun)[];
} };
  /** Runs of a workflow or of a place, newest first. Give one of them. */
  "runs.list": { input: {
  after?: string | null;
  /** Only those that have not ended, oldest first. */
  open?: boolean;
  place?: Scope | null;
  workflow?: string | null;
}; output: {
  items: (Run)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Stops a run for now. What was being done starts again when it is resumed. */
  "runs.pause": { input: {
  run: string;
}; output: {
  /** Runs about the same subject take turns (WF-11). */
  about: string;
  /** When it next looks at its own time limits. */
  alarm?: number | null;
  /** Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. */
  asked_by?: string | null;
  cause: RunCause;
  /** Set aside for cleanup and not used yet, in millionths of a dollar. */
  cleanup_aside: number;
  /** The contents its checks speak about. */
  contents?: RepoContents | null;
  created_at: number;
  created_seq: number;
  /** How many runs led to this one (WF-13). */
  depth: number;
  /** The budgets it draws on, its own first. */
  draws: (string)[];
  ended_at?: number | null;
  /** Has a step run by an agent, so an emergency stop covers it. */
  has_agent: boolean;
  id: string;
  inputs: Record<string, never>;
  limits: WorkflowLimits;
  name: string;
  /** In words, why it is where it is: what it waits for, or how it ended. */
  note: string;
  /** What it gives back to a run that started it. */
  output?: unknown;
  pause?: RunPause | null;
  place: Scope;
  since?: number | null;
  /** Any step was started, so stopping it cleans up. */
  started: boolean;
  started_at?: number | null;
  state: RunState;
  /** It has executed or read untrusted content (ACC-14). */
  untrusted: boolean;
  version: number;
  /** Milliseconds spent running, up to `since`. Waiting and pauses do not count. */
  worked: number;
  workflow: string;
} };
  /** For a step whose result nobody knows, such as an interrupted call: records whether it was done, so the run can go on. */
  "runs.record_step": { input: {
  /** The step's position, from `runs.get`. */
  at: number;
  done: boolean;
  item?: number;
  run: string;
}; output: {
  /** Runs about the same subject take turns (WF-11). */
  about: string;
  /** When it next looks at its own time limits. */
  alarm?: number | null;
  /** Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. */
  asked_by?: string | null;
  cause: RunCause;
  /** Set aside for cleanup and not used yet, in millionths of a dollar. */
  cleanup_aside: number;
  /** The contents its checks speak about. */
  contents?: RepoContents | null;
  created_at: number;
  created_seq: number;
  /** How many runs led to this one (WF-13). */
  depth: number;
  /** The budgets it draws on, its own first. */
  draws: (string)[];
  ended_at?: number | null;
  /** Has a step run by an agent, so an emergency stop covers it. */
  has_agent: boolean;
  id: string;
  inputs: Record<string, never>;
  limits: WorkflowLimits;
  name: string;
  /** In words, why it is where it is: what it waits for, or how it ended. */
  note: string;
  /** What it gives back to a run that started it. */
  output?: unknown;
  pause?: RunPause | null;
  place: Scope;
  since?: number | null;
  /** Any step was started, so stopping it cleans up. */
  started: boolean;
  started_at?: number | null;
  state: RunState;
  /** It has executed or read untrusted content (ACC-14). */
  untrusted: boolean;
  version: number;
  /** Milliseconds spent running, up to `since`. Waiting and pauses do not count. */
  worked: number;
  workflow: string;
} };
  /** Makes a new run like a finished one, from the start or only from what did not succeed. The first run's record does not change. */
  "runs.rerun": { input: {
  /** Keep the results of the steps that succeeded. */
  from_failed?: boolean;
  run: string;
}; output: {
  /** Runs about the same subject take turns (WF-11). */
  about: string;
  /** When it next looks at its own time limits. */
  alarm?: number | null;
  /** Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. */
  asked_by?: string | null;
  cause: RunCause;
  /** Set aside for cleanup and not used yet, in millionths of a dollar. */
  cleanup_aside: number;
  /** The contents its checks speak about. */
  contents?: RepoContents | null;
  created_at: number;
  created_seq: number;
  /** How many runs led to this one (WF-13). */
  depth: number;
  /** The budgets it draws on, its own first. */
  draws: (string)[];
  ended_at?: number | null;
  /** Has a step run by an agent, so an emergency stop covers it. */
  has_agent: boolean;
  id: string;
  inputs: Record<string, never>;
  limits: WorkflowLimits;
  name: string;
  /** In words, why it is where it is: what it waits for, or how it ended. */
  note: string;
  /** What it gives back to a run that started it. */
  output?: unknown;
  pause?: RunPause | null;
  place: Scope;
  since?: number | null;
  /** Any step was started, so stopping it cleans up. */
  started: boolean;
  started_at?: number | null;
  state: RunState;
  /** It has executed or read untrusted content (ACC-14). */
  untrusted: boolean;
  version: number;
  /** Milliseconds spent running, up to `since`. Waiting and pauses do not count. */
  worked: number;
  workflow: string;
} };
  /** Lets a paused run go on from where it was. */
  "runs.resume": { input: {
  run: string;
}; output: {
  /** Runs about the same subject take turns (WF-11). */
  about: string;
  /** When it next looks at its own time limits. */
  alarm?: number | null;
  /** Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. */
  asked_by?: string | null;
  cause: RunCause;
  /** Set aside for cleanup and not used yet, in millionths of a dollar. */
  cleanup_aside: number;
  /** The contents its checks speak about. */
  contents?: RepoContents | null;
  created_at: number;
  created_seq: number;
  /** How many runs led to this one (WF-13). */
  depth: number;
  /** The budgets it draws on, its own first. */
  draws: (string)[];
  ended_at?: number | null;
  /** Has a step run by an agent, so an emergency stop covers it. */
  has_agent: boolean;
  id: string;
  inputs: Record<string, never>;
  limits: WorkflowLimits;
  name: string;
  /** In words, why it is where it is: what it waits for, or how it ended. */
  note: string;
  /** What it gives back to a run that started it. */
  output?: unknown;
  pause?: RunPause | null;
  place: Scope;
  since?: number | null;
  /** Any step was started, so stopping it cleans up. */
  started: boolean;
  started_at?: number | null;
  state: RunState;
  /** It has executed or read untrusted content (ACC-14). */
  untrusted: boolean;
  version: number;
  /** Milliseconds spent running, up to `since`. Waiting and pauses do not count. */
  worked: number;
  workflow: string;
} };
  /** The secrets of a place, with their limits and when each was last used. Never their values. */
  "secrets.list": { input: {
  after?: string | null;
  place: Scope;
}; output: {
  items: (Secret)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Removes a secret and its value. Steps that name it fail from then on. */
  "secrets.remove": { input: {
  name: string;
  place: Scope;
}; output: Record<string, never> };
  /** Adds a secret for workflows to use, or replaces its value. Nobody can read the value back. Everyone who can change the code that runs with it, including scripts that a step calls, is trusted with it. */
  "secrets.set": { input: {
  branches?: (string)[];
  /** In capitals, such as `NPM_TOKEN`. A step reads it from the environment variable of this name. */
  name: string;
  only_for?: (Scope)[];
  /** `org`, or the team or repository whose workflows use it. */
  place: Scope;
  /** At least 8 characters. Leave out to change only the limits. */
  value?: string | null;
}; output: {
  /** Only runs for these branches are given it, such as `main` or `release/*`. Any, if empty. */
  branches: (string)[];
  id: string;
  name: string;
  /** For a secret of the organization: the only teams and repositories whose workflows are given it. All of them, if empty. */
  only_for: (Scope)[];
  place: Scope;
  set_at: number;
  set_by: string;
  used_at?: number | null;
} };
  /** Closes a ticket without doing it. */
  "tickets.cancel": { input: {
  /** Needed when you hold it. */
  epoch?: number | null;
  ticket: string;
}; output: {
  /** How many times it has been claimed. */
  claims: number;
  created_at: number;
  created_by: string;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  description: string;
  hold?: Hold | null;
  id: string;
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  status: Status;
  team: string;
  title: string;
} };
  /** Takes a ticket that is ready, so that nobody else works on it. The answer has the epoch to quote when changing it. */
  "tickets.claim": { input: {
  /** How long to hold it without renewing. For agents, 30 if left out. For people, no limit. */
  minutes?: number | null;
  ticket: string;
}; output: {
  /** How many times it has been claimed. */
  claims: number;
  created_at: number;
  created_by: string;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  description: string;
  hold?: Hold | null;
  id: string;
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  status: Status;
  team: string;
  title: string;
} };
  /** Claims the first ready ticket of a team in one step. No ticket in the answer means nothing is ready. */
  "tickets.claim_next": { input: {
  minutes?: number | null;
  team: string;
}; output: {
  ticket?: Ticket | null;
} };
  /** Creates a ticket in a team, ready to start unless you put it in the backlog. */
  "tickets.create": { input: {
  backlog?: boolean;
  description?: string;
  /** 0 is urgent, 4 is lowest. 2 if left out. */
  priority?: number | null;
  team: string;
  title: string;
}; output: {
  /** How many times it has been claimed. */
  claims: number;
  created_at: number;
  created_by: string;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  description: string;
  hold?: Hold | null;
  id: string;
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  status: Status;
  team: string;
  title: string;
} };
  /** Marks a ticket you hold as done. */
  "tickets.finish": { input: {
  /** From when you claimed it. */
  epoch: number;
  ticket: string;
}; output: {
  /** How many times it has been claimed. */
  claims: number;
  created_at: number;
  created_by: string;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  description: string;
  hold?: Hold | null;
  id: string;
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  status: Status;
  team: string;
  title: string;
} };
  /** One ticket, what it waits on, and what waits on it. */
  "tickets.get": { input: {
  ticket: string;
}; output: {
  blocked_by: (Ticket)[];
  blocks: (Ticket)[];
  children: (Ticket)[];
  ticket: Ticket;
  /** Pass as `expect` when changing the ticket, to be refused if it changed in between. */
  version: number;
} };
  /** Makes a ticket wait on another, or gives it a parent. Refused if work could then never be started. */
  "tickets.link": { input: {
  kind: LinkKind;
  other: string;
  ticket: string;
}; output: Record<string, never> };
  /** A team's tickets, most urgent first and then oldest first. */
  "tickets.list": { input: {
  after?: string | null;
  /** Finished and cancelled tickets instead of open ones. */
  finished?: boolean;
  team: string;
}; output: {
  items: (Ticket)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Tickets that can be started now: not started, not held, and waiting on nothing. Most urgent first, then oldest. */
  "tickets.ready": { input: {
  /** 20 if left out, 100 at most. */
  limit?: number | null;
  team: string;
}; output: {
  tickets: (Ticket)[];
} };
  /** Gives a ticket you hold back, so that someone else can take it. */
  "tickets.release": { input: {
  /** From when you claimed it. */
  epoch: number;
  ticket: string;
}; output: {
  /** How many times it has been claimed. */
  claims: number;
  created_at: number;
  created_by: string;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  description: string;
  hold?: Hold | null;
  id: string;
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  status: Status;
  team: string;
  title: string;
} };
  /** Keeps your hold on a ticket for longer. */
  "tickets.renew": { input: {
  epoch: number;
  minutes?: number | null;
  ticket: string;
}; output: {
  /** How many times it has been claimed. */
  claims: number;
  created_at: number;
  created_by: string;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  description: string;
  hold?: Hold | null;
  id: string;
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  status: Status;
  team: string;
  title: string;
} };
  /** Opens a finished or cancelled ticket again. */
  "tickets.reopen": { input: {
  ticket: string;
}; output: {
  /** How many times it has been claimed. */
  claims: number;
  created_at: number;
  created_by: string;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  description: string;
  hold?: Hold | null;
  id: string;
  parent?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  status: Status;
  team: string;
  title: string;
} };
  /** Removes a link between two tickets. */
  "tickets.unlink": { input: {
  kind: LinkKind;
  other: string;
  ticket: string;
}; output: Record<string, never> };
  /** Finds the mistakes in a workflow's text without saving it, and says in words what it could do. */
  "workflows.check": { input: {
  place: Scope;
  /** The workflow in TOML. */
  text: string;
}; output: {
  /** What it could do if it were turned on. */
  abilities: (string)[];
  /** The same workflow as data, if the text could be read. */
  definition?: WorkflowDefinition | null;
  problems: (WorkflowProblem)[];
} };
  /** One workflow: its text, the same as data, what it may do, and what it may do in words. */
  "workflows.get": { input: {
  /** The current one if left out. */
  version?: number | null;
  workflow: string;
}; output: {
  abilities: (string)[];
  /** When its next schedule is due, if it has one and is on. */
  next_at?: number | null;
  version: WorkflowVersion;
  workflow: Workflow;
} };
  /** The events a workflow looked at, newest first, with the run each started or the reason it did not. */
  "workflows.history": { input: {
  after?: string | null;
  /** Only events missed while it was paused and not replayed yet, oldest first. */
  missed?: boolean;
  workflow: string;
}; output: {
  items: (ConsideredEvent)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** The workflows of a team, a repository or the organization, by name. */
  "workflows.list": { input: {
  after?: string | null;
  place: Scope;
}; output: {
  items: (Workflow)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Stops a workflow from starting runs. Runs already started go on. Events it misses are kept, and can be replayed. */
  "workflows.pause": { input: {
  workflow: string;
}; output: {
  about: string;
  created_at: number;
  created_by: string;
  id: string;
  /** The event kinds it listens to, and where. */
  listens: ((unknown)[])[];
  /** Events that matched while it was paused. */
  missed: number;
  name: string;
  /** Accountable for what it does. It can never do more than they can (ACC-12). */
  owner: string;
  /** The team, repository or organization it belongs to. */
  place: Scope;
  status: WorkflowStatus;
  /** The version that runs. Versions count from 1. */
  version: number;
} };
  /** For other services: starts the workflow that listens for this request. It is let in by its signature and needs no account. */
  "workflows.receive": { input: {
  /** The request's body, exactly as it was signed. At most 64 KB. */
  body: string;
  /** The name of the request in the workflow. */
  name: string;
  /** HMAC-SHA256 of the body with the shared secret, in hexadecimal, with or without `sha256=`. */
  signature: string;
  workflow: string;
}; output: {
  /** Whether a run started, or why not, is for those who can see the workflow. */
  received: boolean;
} };
  /** Removes a workflow and stops its runs. The record of its runs is kept. */
  "workflows.remove": { input: {
  workflow: string;
}; output: Record<string, never> };
  /** Starts a workflow on purpose from an event it considered before, such as one it missed while paused. */
  "workflows.replay": { input: {
  /** The identifier from the workflow's history. */
  considered: string;
}; output: {
  /** Runs about the same subject take turns (WF-11). */
  about: string;
  /** When it next looks at its own time limits. */
  alarm?: number | null;
  /** Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. */
  asked_by?: string | null;
  cause: RunCause;
  /** Set aside for cleanup and not used yet, in millionths of a dollar. */
  cleanup_aside: number;
  /** The contents its checks speak about. */
  contents?: RepoContents | null;
  created_at: number;
  created_seq: number;
  /** How many runs led to this one (WF-13). */
  depth: number;
  /** The budgets it draws on, its own first. */
  draws: (string)[];
  ended_at?: number | null;
  /** Has a step run by an agent, so an emergency stop covers it. */
  has_agent: boolean;
  id: string;
  inputs: Record<string, never>;
  limits: WorkflowLimits;
  name: string;
  /** In words, why it is where it is: what it waits for, or how it ended. */
  note: string;
  /** What it gives back to a run that started it. */
  output?: unknown;
  pause?: RunPause | null;
  place: Scope;
  since?: number | null;
  /** Any step was started, so stopping it cleans up. */
  started: boolean;
  started_at?: number | null;
  state: RunState;
  /** It has executed or read untrusted content (ACC-14). */
  untrusted: boolean;
  version: number;
  /** Milliseconds spent running, up to `since`. Waiting and pauses do not count. */
  worked: number;
  workflow: string;
} };
  /** Creates a workflow, or saves a new version of one. A new one does nothing until it is turned on. */
  "workflows.save": { input: {
  /** Where to create it, such as `team:core`. It cannot be moved later. */
  place?: Scope | null;
  /** The workflow in TOML. `workflows.check` says what is wrong with it, if anything. */
  text: string;
  /** Leave out to create one. */
  workflow?: string | null;
}; output: {
  about: string;
  created_at: number;
  created_by: string;
  id: string;
  /** The event kinds it listens to, and where. */
  listens: ((unknown)[])[];
  /** Events that matched while it was paused. */
  missed: number;
  name: string;
  /** Accountable for what it does. It can never do more than they can (ACC-12). */
  owner: string;
  /** The team, repository or organization it belongs to. */
  place: Scope;
  status: WorkflowStatus;
  /** The version that runs. Versions count from 1. */
  version: number;
} };
  /** Starts a workflow by hand with values for its inputs, if the workflow allows that. */
  "workflows.start": { input: {
  /** The exact version its checks are about, if it has any. */
  contents?: RepoContents | null;
  inputs?: Record<string, never>;
  workflow: string;
}; output: {
  /** Runs about the same subject take turns (WF-11). */
  about: string;
  /** When it next looks at its own time limits. */
  alarm?: number | null;
  /** Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. */
  asked_by?: string | null;
  cause: RunCause;
  /** Set aside for cleanup and not used yet, in millionths of a dollar. */
  cleanup_aside: number;
  /** The contents its checks speak about. */
  contents?: RepoContents | null;
  created_at: number;
  created_seq: number;
  /** How many runs led to this one (WF-13). */
  depth: number;
  /** The budgets it draws on, its own first. */
  draws: (string)[];
  ended_at?: number | null;
  /** Has a step run by an agent, so an emergency stop covers it. */
  has_agent: boolean;
  id: string;
  inputs: Record<string, never>;
  limits: WorkflowLimits;
  name: string;
  /** In words, why it is where it is: what it waits for, or how it ended. */
  note: string;
  /** What it gives back to a run that started it. */
  output?: unknown;
  pause?: RunPause | null;
  place: Scope;
  since?: number | null;
  /** Any step was started, so stopping it cleans up. */
  started: boolean;
  started_at?: number | null;
  state: RunState;
  /** It has executed or read untrusted content (ACC-14). */
  untrusted: boolean;
  version: number;
  /** Milliseconds spent running, up to `since`. Waiting and pauses do not count. */
  worked: number;
  workflow: string;
} };
  /** Makes you accountable for a workflow. From then on it can do no more than you can. */
  "workflows.take_over": { input: {
  workflow: string;
}; output: {
  about: string;
  created_at: number;
  created_by: string;
  id: string;
  /** The event kinds it listens to, and where. */
  listens: ((unknown)[])[];
  /** Events that matched while it was paused. */
  missed: number;
  name: string;
  /** Accountable for what it does. It can never do more than they can (ACC-12). */
  owner: string;
  /** The team, repository or organization it belongs to. */
  place: Scope;
  status: WorkflowStatus;
  /** The version that runs. Versions count from 1. */
  version: number;
} };
  /** Lets a workflow start runs. Whoever first turns it on becomes accountable for it. */
  "workflows.turn_on": { input: {
  workflow: string;
}; output: {
  about: string;
  created_at: number;
  created_by: string;
  id: string;
  /** The event kinds it listens to, and where. */
  listens: ((unknown)[])[];
  /** Events that matched while it was paused. */
  missed: number;
  name: string;
  /** Accountable for what it does. It can never do more than they can (ACC-12). */
  owner: string;
  /** The team, repository or organization it belongs to. */
  place: Scope;
  status: WorkflowStatus;
  /** The version that runs. Versions count from 1. */
  version: number;
} };
  /** Every saved version of a workflow, oldest first. To restore one, save its text again. */
  "workflows.versions": { input: {
  after?: string | null;
  workflow: string;
}; output: {
  items: (WorkflowVersionLine)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** For one event, given by its log position: which workflows considered it, and what stopped each that did not run. */
  "workflows.why": { input: {
  seq: number;
}; output: {
  considered: (ConsideredEvent)[];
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
  "agents.lift_stop": { title: "Lift emergency stop", about: "Lets agents work again. Runs that were paused stay paused unless you choose to continue them all.", query: false, destructive: false },
  "agents.stop_all": { title: "Stop all agents", about: "Stops all agent activity in a place at once. Every agent run there pauses, nothing is cleaned up, and no new one starts until it is lifted.", query: false, destructive: true },
  "budgets.get": { title: "Budget", about: "What a team, repository, workflow, run or the organization may spend, and has spent. Amounts are in millionths of a dollar.", query: true, destructive: false },
  "budgets.set": { title: "Set budget", about: "Limits what a team, repository, workflow, run or the organization may spend. Work that does not fit is paused, not lost.", query: false, destructive: false },
  "checks.list": { title: "Checks", about: "Every check on one exact version of a repository, with all of its results.", query: true, destructive: false },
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
  "machines.add": { title: "Attach machine", about: "Attaches one of your own machines to run commands and agents. Then start the runner program on it with the same key.", query: false, destructive: false },
  "machines.finish": { title: "Finish step", about: "For the runner program: says how a step went. Only the current holder's answer counts.", query: false, destructive: false },
  "machines.list": { title: "Machines", about: "The machines attached to a place, whether each is answering, and what it is doing.", query: true, destructive: false },
  "machines.remove": { title: "Detach machine", about: "Detaches a machine. What it was doing is given to another.", query: false, destructive: false },
  "machines.renew": { title: "Still working", about: "For the runner program: keeps its hold on a step, and learns whether to go on.", query: false, destructive: false },
  "machines.secrets": { title: "Secrets for a step", about: "For the runner program: the values of the secrets of a step it holds. They are never kept in an answer to a command.", query: true, destructive: false },
  "machines.take": { title: "Take work", about: "For the runner program: takes the next step, held for a minute at a time.", query: false, destructive: false },
  "machines.waiting": { title: "Is there work", about: "For the runner program: whether there is work this machine could take.", query: true, destructive: false },
  "runs.cancel": { title: "Cancel run", about: "Stops a run. Its cleanup steps still run.", query: false, destructive: false },
  "runs.get": { title: "Run", about: "One run: what started it, every step with its state and output, what it cost, and the runs it led to.", query: true, destructive: false },
  "runs.list": { title: "Runs", about: "Runs of a workflow or of a place, newest first. Give one of them.", query: true, destructive: false },
  "runs.pause": { title: "Pause run", about: "Stops a run for now. What was being done starts again when it is resumed.", query: false, destructive: false },
  "runs.record_step": { title: "Say what happened", about: "For a step whose result nobody knows, such as an interrupted call: records whether it was done, so the run can go on.", query: false, destructive: false },
  "runs.rerun": { title: "Run again", about: "Makes a new run like a finished one, from the start or only from what did not succeed. The first run's record does not change.", query: false, destructive: false },
  "runs.resume": { title: "Resume run", about: "Lets a paused run go on from where it was.", query: false, destructive: false },
  "secrets.list": { title: "Secrets", about: "The secrets of a place, with their limits and when each was last used. Never their values.", query: true, destructive: false },
  "secrets.remove": { title: "Remove secret", about: "Removes a secret and its value. Steps that name it fail from then on.", query: false, destructive: true },
  "secrets.set": { title: "Save secret", about: "Adds a secret for workflows to use, or replaces its value. Nobody can read the value back. Everyone who can change the code that runs with it, including scripts that a step calls, is trusted with it.", query: false, destructive: false },
  "tickets.cancel": { title: "Cancel ticket", about: "Closes a ticket without doing it.", query: false, destructive: false },
  "tickets.claim": { title: "Claim", about: "Takes a ticket that is ready, so that nobody else works on it. The answer has the epoch to quote when changing it.", query: false, destructive: false },
  "tickets.claim_next": { title: "Claim next", about: "Claims the first ready ticket of a team in one step. No ticket in the answer means nothing is ready.", query: false, destructive: false },
  "tickets.create": { title: "New ticket", about: "Creates a ticket in a team, ready to start unless you put it in the backlog.", query: false, destructive: false },
  "tickets.finish": { title: "Finish", about: "Marks a ticket you hold as done.", query: false, destructive: false },
  "tickets.get": { title: "Ticket", about: "One ticket, what it waits on, and what waits on it.", query: true, destructive: false },
  "tickets.link": { title: "Link tickets", about: "Makes a ticket wait on another, or gives it a parent. Refused if work could then never be started.", query: false, destructive: false },
  "tickets.list": { title: "Tickets", about: "A team's tickets, most urgent first and then oldest first.", query: true, destructive: false },
  "tickets.ready": { title: "Ready work", about: "Tickets that can be started now: not started, not held, and waiting on nothing. Most urgent first, then oldest.", query: true, destructive: false },
  "tickets.release": { title: "Release", about: "Gives a ticket you hold back, so that someone else can take it.", query: false, destructive: false },
  "tickets.renew": { title: "Renew hold", about: "Keeps your hold on a ticket for longer.", query: false, destructive: false },
  "tickets.reopen": { title: "Reopen", about: "Opens a finished or cancelled ticket again.", query: false, destructive: false },
  "tickets.unlink": { title: "Remove link", about: "Removes a link between two tickets.", query: false, destructive: false },
  "workflows.check": { title: "Check a workflow", about: "Finds the mistakes in a workflow's text without saving it, and says in words what it could do.", query: true, destructive: false },
  "workflows.get": { title: "Workflow", about: "One workflow: its text, the same as data, what it may do, and what it may do in words.", query: true, destructive: false },
  "workflows.history": { title: "What it considered", about: "The events a workflow looked at, newest first, with the run each started or the reason it did not.", query: true, destructive: false },
  "workflows.list": { title: "Workflows", about: "The workflows of a team, a repository or the organization, by name.", query: true, destructive: false },
  "workflows.pause": { title: "Pause workflow", about: "Stops a workflow from starting runs. Runs already started go on. Events it misses are kept, and can be replayed.", query: false, destructive: false },
  "workflows.receive": { title: "Receive a web request", about: "For other services: starts the workflow that listens for this request. It is let in by its signature and needs no account.", query: false, destructive: false },
  "workflows.remove": { title: "Remove workflow", about: "Removes a workflow and stops its runs. The record of its runs is kept.", query: false, destructive: true },
  "workflows.replay": { title: "Replay event", about: "Starts a workflow on purpose from an event it considered before, such as one it missed while paused.", query: false, destructive: false },
  "workflows.save": { title: "Save workflow", about: "Creates a workflow, or saves a new version of one. A new one does nothing until it is turned on.", query: false, destructive: false },
  "workflows.start": { title: "Start", about: "Starts a workflow by hand with values for its inputs, if the workflow allows that.", query: false, destructive: false },
  "workflows.take_over": { title: "Take over", about: "Makes you accountable for a workflow. From then on it can do no more than you can.", query: false, destructive: false },
  "workflows.turn_on": { title: "Turn on", about: "Lets a workflow start runs. Whoever first turns it on becomes accountable for it.", query: false, destructive: false },
  "workflows.versions": { title: "Versions", about: "Every saved version of a workflow, oldest first. To restore one, save its text again.", query: true, destructive: false },
  "workflows.why": { title: "Why it did or did not start", about: "For one event, given by its log position: which workflows considered it, and what stopped each that did not run.", query: true, destructive: false },
};

/** What each kind of event says happened. */
export const events: Record<string, string> = {
  "access.given": "A member or team was given a new access level to a place, higher or lower.",
  "agent.sponsor_changed": "Someone else became accountable for an agent.",
  "branch.deleted": "A branch was deleted.",
  "branch.moved": "Commits were pushed or merged to a branch, or a branch was created.",
  "branch_rule.changed": "A rule for branches was added, changed or removed.",
  "branch_rule.would_refuse": "A rule that only reports would have refused a change to a branch.",
  "budget.set": "Someone changed how much may be spent.",
  "check.finished": "A check gave a result about an exact version.",
  "check.reported": "A check passed or failed on an exact version of the code.",
  "emergency.lifted": "An emergency stop was lifted. Runs it paused can be continued.",
  "emergency.stopped": "All agent activity in a place was stopped at once.",
  "invitation.accepted": "Someone accepted an invitation.",
  "invitation.sent": "Someone was invited to the organization.",
  "invitation.withdrawn": "An invitation was withdrawn.",
  "machine.added": "A machine was attached to run work.",
  "machine.removed": "A machine was detached and gets no more work.",
  "member.added": "Someone joined the organization, or an agent was created.",
  "member.changed": "A member's name, description or picture changed.",
  "member.removed": "Someone left the organization or was removed from it.",
  "member.role_changed": "A member was given another role in the organization.",
  "organization.changed": "A setting of the whole organization changed.",
  "repository.changed": "A repository was renamed, or its settings changed.",
  "repository.created": "A repository was created.",
  "run.changed": "A run was queued, started, or is waiting, paused or stopping.",
  "run.finished": "A run succeeded, failed, or was cancelled.",
  "secret.removed": "A secret was removed.",
  "secret.set": "A secret was added, or its value or limits were changed.",
  "secret.used": "A step of a run was given a secret.",
  "step.asks": "A run asked for a decision and waits for it.",
  "step.changed": "A step of a run started, ended, or is waiting.",
  "tag.deleted": "A tag was deleted.",
  "tag.moved": "A tag was created or moved.",
  "team.changed": "A team's name or visibility changed.",
  "team.created": "A team was created.",
  "team.joined": "A member was added to a team.",
  "team.left": "A member left a team or was taken out of it.",
  "ticket.claimed": "Someone claimed a ticket and holds it.",
  "ticket.closed": "A ticket was finished or cancelled.",
  "ticket.created": "A ticket was created.",
  "ticket.linked": "A ticket was made to wait on another, or was given a parent.",
  "ticket.released": "The holder gave a ticket back.",
  "ticket.reopened": "A finished or cancelled ticket was opened again.",
  "ticket.unlinked": "A link between two tickets was removed.",
  "token.added": "A member created an access token.",
  "token.revoked": "An access token was revoked.",
  "workflow.paused": "A workflow was paused. It starts nothing until it is resumed.",
  "workflow.removed": "A workflow was removed. Its runs are kept.",
  "workflow.saved": "A workflow was created, or a new version of it was saved.",
  "workflow.taken_over": "Someone else became accountable for a workflow.",
  "workflow.turned_on": "A workflow was turned on, or resumed after a pause.",
};
