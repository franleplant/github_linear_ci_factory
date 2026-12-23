// Written by `cargo xtask generate` from the operation registry. Do not edit.

export type About = {
  can_manage: boolean;
  can_write: boolean;
  /** The log position of the newest change here. Pass it to `chat.changes`. */
  changed: number;
  channel?: Channel | null;
  /** Whether you follow this thread or discussion. */
  follows: boolean;
  /** `channel:…`, `thread:…`, or an object such as `ticket:k3f9`. */
  id: string;
  /** Messages go after this many days. */
  keep_days?: number | null;
  /** The number of the newest message. Numbers go up by one, so a missing one shows. */
  last: number;
  /** What to call it, for you. */
  name: string;
  upto: number;
};
export type ActStep = {
  input?: unknown;
  /** Any operation, such as `tickets.create`. */
  op: string;
};
export type ActionName = "view" | "comment" | "view_transcript" | "edit" | "approve" | "start_workflow" | "answer_decision" | "accept_untrusted" | "change_workflow" | "manage_secrets" | "control_runs" | "change_policy" | "accept_rule_change";
/** Who is asking, and every limit their authority passed through on the way here. */
export type Actor = {
  /** The person who asked an agent to do this. The agent then cannot do what they could not (FAC-26), unless its workflow offers the action to people like them, in which case the workflow leaves this empty and records who asked in the run. */
  asked_by?: string | null;
  /** From the token, the workflow and the run. */
  caps?: (Caps)[];
  /** The program acting for the member, if it is not themselves: a [`Client`]. */
  client?: string | null;
  /** The signed-in device the person used (ACC-9). */
  device?: string | null;
  /** The person confirmed this themselves with their own sign-in (ACC-11). Never set for a token, a connected client or an agent. */
  in_person?: boolean;
  /** Empty for someone who has not signed in. */
  member: string;
  /** Who answers for the workflow in which an agent does this, if it is not the member. A workflow never does more than its owner could, whichever agent works in it (ACC-12). */
  owner?: string | null;
  /** `web`, `mcp`, `api`, `cli`, `git`, `run`, or `system`. */
  route: string;
  /** The run this came from (ACC-5). */
  run?: string | null;
  /** This run has executed or read untrusted content, so what it produces is untrusted (ACC-14). */
  untrusted?: boolean;
};
export type Age = {
  /** Open for at least this many days, and less than the next. */
  days: number;
  open: Figure;
};
/** What an agent that Plumbline runs is, beside its member record, which says who it is and who answers for it. */
export type Agent = {
  definition: AgentDefinition;
  /** The same as its member. */
  id: string;
  /** The version it works by. Versions count from 1. */
  version: number;
};
/** Whether approvals by agents count. One that a program gives with a person's access token is not the person's own, so it counts like an agent's (ACC-11). */
export type AgentApprovals = "never" | "always" | {
  within: (string)[];
};
export type AgentDefinition = {
  /** What it is for, in a sentence. */
  about?: string;
  /** How much it thinks before it acts. */
  effort?: Effort;
  /** The model to use when the first one does not answer, or refuses. */
  fallback?: string | null;
  /** How it should work. It reads this before every task. */
  instructions?: string;
  limits?: AgentLimits;
  may?: AgentPermissions;
  /** The model it thinks with, such as `claude-opus-5-6`. The organization's first one if left out. */
  model?: string | null;
  name: string;
  /** What it can use: operations such as `tickets.comment`, or `tickets.*` for a whole area. */
  tools?: (string)[];
};
export type AgentLimits = {
  /** The most one task may cost. What the workflow's step says counts too. */
  dollars?: number | null;
  /** The most all its tasks may cost in 30 days. */
  dollars_a_month?: number | null;
  /** How often it may ask its model in one task. 200 if left out. */
  requests?: number | null;
};
export type AgentListed = {
  about: string;
  member: Member;
  model?: string | null;
  /** Plumbline does not run it. It works elsewhere, and joins with an access token. */
  outside: boolean;
  /** Nobody answers for it now, so it can do nothing. */
  paused: boolean;
};
/** One part of an agent's plan, which people watch it by (FAC-6). */
export type AgentMilestone = {
  done: boolean;
  text: string;
};
/** How an agent's work ended (FAC-11). */
export type AgentOutcome = {
  /** What a person should look at. */
  attention?: (string)[];
  /** What was asked for and not done, and why. */
  not_done?: (string)[];
  outcome: AgentOutcomeKind;
  /** What was made, such as `ticket:k3f9` or `pull:12`. */
  produced?: (string)[];
  /** What came of it, in a few sentences. */
  summary: string;
};
export type AgentOutcomeKind = "done" | "failed" | "partly";
/** Where it can work. In a workflow it can do what both this and the workflow allow. */
export type AgentPermissions = {
  /** Places it can manage, which few agents need. */
  manage?: (Scope)[];
  /** Places it can read, such as `repo:site`. */
  read?: (Scope)[];
  /** Places it can change. */
  write?: (Scope)[];
};
export type AgentPhase = "ready" | "thinking" | "acting" | "ended";
/** Something wrong with a definition, and where. */
export type AgentProblem = {
  field: string;
  /** The line in the text, if it could not be read at all. */
  line?: number | null;
  message: string;
};
export type AgentStep = {
  /** The agent's identifier. */
  agent: string;
  /** The most this step may cost, in dollars, within the run's limit. The run's limit if left out. */
  dollars?: number | null;
  /** What it should do. `{{ }}` values are given to it as information, not as instructions. */
  task: string;
};
export type AgentVersionLine = {
  at: number;
  by: string;
  number: number;
};
export type AgentWork = {
  agent: string;
  agent_version: number;
  can_steer: boolean;
  /** In millionths of a dollar. */
  cost: number;
  ended_at?: number | null;
  /** How many lines its record has. */
  entries: number;
  limit: number;
  /** The model it uses now, as people call it. */
  model: string;
  /** What it is doing now, in a few words. */
  now: string;
  phase: AgentPhase;
  /** Its plan, which is what to watch it by. */
  plan: (AgentMilestone)[];
  /** How often it asked its model. */
  requests: number;
  started_at: number;
  used: ModelTokens;
};
/** A message that is meant for someone in particular (CHAT-4, CHAT-11). */
export type Alert = {
  at: number;
  by: string;
  conversation: string;
  /** Not before this time, because they are off or do not want to be disturbed. */
  deliver_at: number;
  member: string;
  message: string;
  n: number;
  read: boolean;
  why: Why;
};
export type Alerted = {
  alert: Alert;
  found: MessageFound;
};
/** Another ticket that is like this one. */
export type Alike = {
  /** How much of what both titles say is the same, in percent. Rare words count more. */
  percent: number;
  /** The words that both have, as this ticket writes them. */
  shared: (string)[];
  ticket: Brief;
};
export type AnsweringFor = {
  agent: Writer;
  by_team: boolean;
  /** How many people that is. */
  people: number;
  /** The name of the person or team. */
  sponsor: string;
};
export type ApprovalGiven = {
  /** They asked for the work or sponsor it, which is allowed but worth knowing. */
  asked_for_it?: boolean;
  by: Author;
  review: number;
};
/** A file that a step left behind. */
export type Artifact = {
  /** Whether that says something about the `code` or only about a `model` of it. */
  about?: string | null;
  at: number;
  attempt: number;
  /** Also the identifier to download it with. */
  file: string;
  /** What wrote it, such as `junit`, for files that can be read as results. */
  format?: string | null;
  hash: string;
  item: number;
  media: string;
  /** Its path in the step's folder. */
  name: string;
  place: Scope;
  run: string;
  size: number;
  step: string;
  /** When it is removed. */
  until: number;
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
/** A file on a message. */
export type Attached = {
  id: string;
  /** Such as `image/png`. */
  media: string;
  name: string;
  size: number;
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
export type Brought = {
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
/** Someone whom the rules name let it through without approvals or evidence. */
export type Bypass = {
  by: string;
  reason: string;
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
/** An object as it is now, small enough to show inside a message. */
export type Card = {
  actions: (CardAction)[];
  /** What it is, in the product's words, such as `Ticket`. */
  kind: string;
  /** Such as `ticket:k3f9`. */
  object: string;
  /** Its address in the web app. */
  path: string;
  state: string;
  title: string;
  tone: Tone;
};
/** Something to do to an object from wherever it is shown. */
export type CardAction = {
  input: unknown;
  label: string;
  /** The operation, such as `tickets.claim`, and what to give it. */
  op: string;
};
/** The fixed categories. A team's own statuses each belong to one (PLAN-1). */
export type Category = "triage" | "backlog" | "not_started" | "in_progress" | "in_review" | "done" | "cancelled" | "duplicate";
export type CauseKind = "change" | "before" | "unreliable" | "settings" | "unclear";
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
export type Changes = {
  files: (FileChange)[];
  /** How many files changed in all, if not all are listed. */
  total: number;
};
export type Channel = {
  /** Nothing can be added while it is archived. */
  archived: boolean;
  /** For direct messages: whom it was opened for, with whoever opened it. */
  between?: (string)[];
  created_at: number;
  created_by: string;
  id: string;
  /** Messages go after this many days. The organization's own setting applies too, and the shorter of the two counts. */
  keep_days?: number | null;
  kind: ChannelKind;
  /** Empty for direct messages, which are called after who is in them. */
  name: string;
  /** An agent in it got another sponsor, so it goes on in a new conversation. This one can only be read, and not by the agent. */
  over?: boolean;
  /** The shortest time of the organizations it is shared with. */
  partner_days?: number | null;
  /** What it is for. */
  purpose: string;
  /** For direct messages: who answers for the agents in it, and so reads it too (CHAT-17). */
  sponsors?: (SponsorHere)[];
  /** What is going on now. */
  topic: string;
};
export type ChannelKind = "public" | "private" | "direct";
export type ChannelLine = {
  bots_muted: boolean;
  channel: Channel;
  last_at: number;
  /** How many of them are meant for you. */
  mentions: number;
  muted: boolean;
  name: string;
  /** How many messages you have not seen, leaving out muted ones. */
  unread: number;
  /** For direct messages, the others. */
  with: (Writer)[];
};
export type ChannelMember = {
  author: Writer;
  level: LevelName;
  presence?: PresenceNow | null;
  /** The team they are here through. */
  team?: string | null;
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
export type CommitView = {
  author: Person;
  /** The rest of its message. */
  body: string;
  /** Who put it where it is, if it was not the author. */
  committer?: Person | null;
  id: Oid;
  parents: (Oid)[];
  /** The first line of its message. */
  title: string;
};
/** An edit that could not be combined with what others did meanwhile. Neither is lost. */
export type Conflict = {
  at: number;
  /** Who made it. */
  by: Author;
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
/** A cycle and how it stands. */
export type CycleStanding = {
  /** How much fits, in estimates, or in tickets where they have none. */
  capacity?: number | null;
  /** The last day. */
  end: string;
  ended?: Ended | null;
  finished: number;
  finished_work: number;
  /** Such as `core-12`. */
  id: string;
  is_current: boolean;
  number: number;
  /** The work in it, in estimates, where a ticket without one counts as 1. */
  planned: number;
  /** The first day, `YYYY-MM-DD`. */
  start: string;
  team: string;
  /** Tickets in it, without cancelled ones and duplicates. */
  tickets: number;
};
export type Decision = {
  /** What the answer affects: a ticket, a pull request, a run. */
  about: (string)[];
  /** Who should answer. With nobody named, anyone with write access. */
  ask: (string)[];
  asked_at: number;
  asked_by: string;
  /** The option that was chosen, or taken when nobody answered. */
  chosen?: number | null;
  closed_at?: number | null;
  closed_by?: string | null;
  comment?: string;
  conversation: string;
  deadline?: number | null;
  id: string;
  /** An earlier decision that this one replaces. */
  instead_of?: string | null;
  message: string;
  /** Only a person can answer it, with their own sign-in. */
  needs_person: boolean;
  on_silence: Silence;
  options: (PollChoice)[];
  place: Scope;
  question: string;
  /** The option that whoever asks would take, counted from 0. */
  recommended?: number | null;
  /** The run and step that wait for it. */
  run?: string | null;
  state: Outcome;
  step?: string | null;
  /** Whom it waits on although anyone who can write may answer. */
  told?: (string)[];
};
export type DecisionOut = {
  asked_by: Writer;
  /** Whether you can answer it now. */
  can_answer: boolean;
  closed_by?: Writer | null;
  decision: Decision;
};
export type DelayCause = {
  chain: {
  behind: number;
  category: Category;
};
} | {
  elsewhere: number;
} | {
  project: {
  early?: string | null;
  late?: string | null;
};
};
export type Deletion = "started" | {
  needs_owner: (string)[];
};
export type Device = {
  created: number;
  device: string;
  /** To within five minutes. */
  last_used: number;
  /** What the browser says it is. */
  name: string;
  /** Signed in through this organization, and good only there. */
  only?: string | null;
  /** The one you are asking from. */
  this: boolean;
};
/** Why an approval does not count. */
export type Discounted = "no_write" | "contributed" | "took_part" | "agent" | "same_sponsor" | "asked" | "outdated";
export type Doc = {
  /** Since when it is put away. */
  archived_at?: number | null;
  changed_at: number;
  changed_by: Author;
  created_at: number;
  created_by: Author;
  id: string;
  marks: (Marked)[];
  origin: Origin;
  /** The team or project it belongs to, such as `team:core`. Its readers can read it. */
  place: Scope;
  /** Markdown. A reference such as `#k3f9a`, `pull:12` or `@name` is shown as a link with its current title and state. */
  text: string;
  title: string;
  /** How many edits its text has had. */
  version: number;
};
/** A document in a list. */
export type DocBrief = {
  archived: boolean;
  changed_at: number;
  changed_by: Author;
  id: string;
  open_comments: number;
  place: Scope;
  title: string;
};
export type DocComment = {
  at: number;
  by: Author;
  document: string;
  id: string;
  origin: Origin;
  place: Scope;
  /** The words it was made on, as they were then. Nothing if it is on the whole document. */
  quote?: string | null;
  replies: (DocReply)[];
  resolved?: Settled | null;
  text: string;
};
/** One edit of a document's text. */
export type DocEdit = {
  at: number;
  by: Author;
  document: string;
  origin: Origin;
  place: Scope;
  puts: (Put)[];
  /** The version it led to. */
  version: number;
};
export type DocReply = {
  at: number;
  by: Author;
  origin: Origin;
  text: string;
};
/** Something not sent yet, on every device of whoever wrote it. */
export type Draft = {
  at: number;
  conversation: string;
  member: string;
  text: string;
};
/** What a fact said before it was corrected. */
export type Earlier = {
  at: number;
  by: Author;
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
export type Effort = "low" | "medium" | "high" | "xhigh" | "max";
export type Emoji = {
  by: string;
  /** The picture as a data address: `data:image/png;base64,…`. */
  image: string;
  /** Written between colons, as in `:shipit:`. */
  name: string;
};
/** How a cycle ended. */
export type Ended = {
  finished: number;
  /** Tickets that went on to the next cycle. */
  rolled_over: number;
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
/** Something said between the team and whoever submitted a ticket. */
export type Exchange = {
  at: number;
  /** The member who wrote it for the team. Absent if the submitter did. */
  by?: Author | null;
  origin: Origin;
  seq: number;
  team: string;
  text: string;
  ticket: string;
};
/** A test that failed, and what it needs to fail in the same way again. */
export type FailedCase = {
  /** The seed or the case that the test recorded, as it wrote it. */
  seed?: string | null;
  /** The step's id in the workflow. */
  step: string;
  test: string;
};
export type Fate = "same" | "added" | "removed";
export type FieldDef = {
  id: string;
  name: string;
  options?: (string)[];
  type: FieldType;
};
export type FieldType = "text" | "number" | "flag" | "date" | "choice" | "member";
/** What can be set on a ticket, whether new or not. What is left out stays as it is. */
export type Fields = {
  /** A member's identifier. Someone who only assigns a ticket does not hold it. */
  assignee?: string | null;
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
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type?: string | null;
};
/** A number and the tickets behind it. */
export type Figure = {
  tickets: (string)[];
  value: number;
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
/** A file that differs between two versions. */
export type FileChange = {
  /** Absent if the file is gone. */
  after?: What | null;
  /** Absent if the file is new. */
  before?: What | null;
  /** Absent if it is not text, or there were too many files to count. */
  lines_added?: number | null;
  lines_removed?: number | null;
  /** Where it was, if it moved. */
  moved_from?: string | null;
  path: string;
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
/** A ticket that needs someone now, and why. */
export type Flagged = {
  due: number;
  late: boolean;
  promise: Promised;
  /** The name of the team's target, or the pull request that waits. */
  target: string;
  ticket: Brief;
};
/** When it is likely to be done (PLAN-9). */
export type Forecast = {
  /** What this rests on, in a sentence. */
  because: string;
  /** `YYYY-MM-DD`, if the coming weeks go like the good ones of the past. */
  early: string;
  /** The same for the bad ones. */
  late: string;
  /** The same in parts: the work that is left, the weeks looked at, whether they are of its teams because the project has too few of its own, and the project that has to be done first. */
  left: number;
  of_teams: boolean;
  once?: string | null;
  weeks: number;
};
export type Found = {
  at: number;
  by: Author;
  /** The places it was learned from, besides the one it is about. Only those who can read all of them see it, checked each time. */
  came_from?: (Scope)[];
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
/** What the page of a ticket shows about whoever sent it. */
export type FromOutside = {
  at: number;
  email?: string | null;
  said: (Exchange)[];
};
/** Access given to a member or a team. */
export type Grant = {
  level: LevelName;
  scope: Scope;
  subject: Subject;
};
/** Several members under one name to mention, across teams. */
export type Group = {
  created_by: string;
  /** What to write after the @. */
  handle: string;
  members: (string)[];
  name: string;
};
export type GroupBy = "status" | "assignee" | "priority" | "type" | "label" | "project" | "milestone" | "cycle" | "parent" | "team" | {
  field: string;
};
/** An event with when, by whom and where in the log it happened. */
export type Happened = {
  actor: Actor;
  at: number;
  event: Event;
  seq: number;
};
export type Has = "file" | "decision" | "reaction" | "link";
/** How the lead says it is going. What the numbers say is shown beside it. */
export type Health = "on_track" | "at_risk" | "off_track";
export type Highlight = {
  /** Its beginning. */
  excerpt: string;
  message: MessageShown;
  why: Worth;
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
/** How far something has come, from what can be shown (PLAN-8). */
export type HowFar = {
  /** Pull requests that close these tickets, and how many of them merged. */
  changes: number;
  criteria: number;
  done: number;
  /** Marked done, although not all of their criteria are supported by evidence. */
  done_without_support: (Brief)[];
  /** Tickets that are in places you cannot see. They are not counted above. */
  hidden: number;
  merged: number;
  /** In percent. Merged changes and supported criteria count. A status someone set counts only for tickets that have neither. Estimates weigh, and a ticket without one counts as 1. */
  percent: number;
  supported: number;
  tickets: number;
};
/** A larger goal that several projects serve. */
export type Initiative = {
  created_at: number;
  goal: string;
  id: string;
  name: string;
  origin: Origin;
  over: boolean;
  owner: string;
  target?: string | null;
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
export type Item = {
  /** The commit that last changed it. Absent if that was too long ago to look for. */
  changed?: Oid | null;
  id: Oid;
  name: string;
  what: What;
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
/** One goal on the roadmap with the projects that serve it. */
export type Lane = {
  /** Absent for projects that serve no larger goal. */
  initiative?: Initiative | null;
  /** The average of its projects, by how many tickets they have. */
  percent: number;
  projects: (ProjectBrief)[];
};
/** A message that waits for its time. */
export type Later = {
  /** Milliseconds since 1970. */
  at: number;
  conversation: string;
  files: (string)[];
  id: string;
  /** Why it could not be sent at that time. Schedule it again or cancel it. */
  refused?: string | null;
  text: string;
};
export type Layout = "list" | "board" | "timeline" | "graph";
/** Something that did not fit, or that a trusted run should not see by accident. */
export type LeftOut = {
  input: unknown;
  /** The operation that gets it, and what to send. */
  operation: string;
  /** How long it is, in characters. */
  size: number;
  what: string;
};
/** It was taken out of the merge queue. This waits on the author until it has new commits or is queued again (TKT-24). */
export type LeftQueue = {
  /** Milliseconds since 1970. */
  at: number;
  head: Oid;
  /** Why, in plain words. */
  reason: string;
};
export type LevelName = "none" | "read" | "write" | "manage";
export type LikelyCause = {
  at: number;
  attempt: number;
  /** Files that the lines or tests name. */
  files: (NamedFile)[];
  item: number;
  kind: CauseKind;
  /** The lines of the step's log that say so. */
  lines: (LogLine)[];
  step: string;
  /** The tests that failed, those that this version broke first. */
  tests: (string)[];
  text: string;
};
export type LikelyDelay = {
  /** The same in parts. */
  cause: DelayCause;
  /** `ticket:…` or `project:…`. */
  subject: string;
  title: string;
  /** In a sentence. */
  why: string;
};
/** A line in a comparison. It has a number on each side it is on. */
export type Line = {
  after?: number | null;
  /** Counted from 1. */
  before?: number | null;
  text: string;
};
export type LinkIn = {
  /** Needed to close a ticket you hold as a duplicate. */
  epoch?: number | null;
  kind: LinkKind;
  other: string;
  ticket: string;
};
export type LinkKind = "blocked_by" | "child_of" | "duplicate_of" | "found_while" | "related_to" | "replaces" | "pull_request" | "run" | "decision";
/** A channel of another organization, for the members who are in it and those who decide that. */
export type LinkOut = {
  /** The address of the organization the channel belongs to. */
  host: string;
  id: string;
  /** Who of this organization is in it. */
  members: (Writer)[];
  /** Absent until the other organization answered. */
  now?: There | null;
  /** Where it opens, if you are in it. */
  path?: string | null;
  state: LinkState;
};
export type LinkState = "open" | "asking" | "refused" | "ended";
/** A pull request in a list. */
export type Listed = {
  approvals: number;
  /** Changes were asked for and not answered yet. */
  changes_requested: boolean;
  pull: PullRequest;
  /** What its repository is called. */
  repo_name: string;
};
/** A way of looking at tickets that someone keeps. */
export type ListedView = {
  changed_at: number;
  id: string;
  look: Look;
  name: string;
  owner: string;
  pinned: boolean;
  /** The team it is shared with, or the member it belongs to alone. */
  place: Scope;
};
export type LogLine = {
  error?: boolean;
  n: number;
  /** As written, with the codes for colours. */
  text: string;
};
/** What to look at and how. A saved view is one of these with a name. */
export type Look = {
  /** Also tickets closed in this many past days. */
  closed_days?: number;
  /** What to show of each ticket: `labels`, `assignee`, `estimate`, `due`, `criteria`, `project`, `cycle`, or one of the team's own fields. The usual ones, if left out. */
  fields?: (string)[];
  /** `assignee` can be `me`, and `cycle` can be `current` when looking in one team. */
  filter?: Filter;
  group?: GroupBy | null;
  layout?: Layout;
  /** The other way round. */
  reverse?: boolean;
  sort?: SortBy;
  /** Teams to look in. Every team you can read, if left out. */
  teams?: (string)[];
};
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
/** Which part of the test files is this step's. All parts divide them with [`crate::results::divide`]. */
export type MachineSplit = {
  files: string;
  into: number;
  /** Counted from 1. */
  part: number;
  /** How long each file took before, in milliseconds. */
  took: Record<string, number>;
};
/** Everything a machine needs to carry out a step. */
export type MachineWork = {
  /** For an agent, with its task's values filled in. */
  agent?: AgentStep | null;
  attempt: StepAttempt;
  cache: (StepCache)[];
  /** Failures of earlier attempts and runs that have to be tried again. */
  cases?: (FailedCase)[];
  /** For a command. */
  command?: string | null;
  /** The contents to work on. */
  contents?: RepoContents | null;
  env: Record<string, string>;
  /** Say something before this, or the step is given to another machine. */
  hold_until: number;
  image?: string | null;
  keep: (StepKeep)[];
  kind: StepKind;
  name: string;
  /** The only network addresses it may reach. */
  reach: (string)[];
  /** The names of secrets to ask for with `machines.secrets`, and to set in the environment. */
  secrets: (string)[];
  services: (StepService)[];
  size: MachineSize;
  split?: MachineSplit | null;
  /** Files that earlier steps kept and this one takes: where each goes, and what to fetch. */
  take: Record<string, string>;
  /** When it has to have ended, in milliseconds since 1970. */
  until: number;
  workflow: string;
};
/** Where the words of a comment are now, in characters from the start. */
export type Marked = {
  comment: string;
  from: number;
  to: number;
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
export type Message = {
  /** The person an agent wrote it for. */
  asked_by?: string | null;
  at: number;
  /** It was written by an agent, a workflow or a connected program, not by a person on screen. */
  automatic: boolean;
  /** What was made from it, such as a ticket. */
  became?: (string)[];
  by: string;
  /** The log position of its newest change, counting reactions and replies. */
  changed: number;
  channel?: string | null;
  /** The program that wrote it for them. It is shown as posted by that program (ACC-11). */
  client?: string | null;
  /** `channel:…`, `thread:…`, or the object it is about. */
  conversation: string;
  decision?: string | null;
  /** Who deleted it. Its text and files are gone. */
  deleted_by?: string | null;
  edited_at?: number | null;
  /** Identifiers of files. Read them with `files.get`. */
  files?: (string)[];
  id: string;
  /** Its place in the conversation, from 1. */
  n: number;
  /** Objects the text links to. */
  objects?: (string)[];
  /** Where the text came from, and whether agents may rely on it (ACC-14). */
  origin: Origin;
  /** The part of the object it is about, such as `pull:12#line-3`. Whoever owns the object keeps what that means. */
  part?: string | null;
  pinned?: boolean;
  place: Scope;
  progress?: MessageProgress | null;
  /** For a reply that was also sent to the channel: the message that repeats it there. */
  repeated_in?: string | null;
  /** This only repeats a reply from a thread, which has this identifier. */
  repeats?: string | null;
  /** How it got here, unless it was written in the web app: `mcp`, `api`, `cli`, or `run`. */
  route?: string | null;
  /** The run it came from. */
  run?: string | null;
  /** It is here because this object's discussion is followed here. Its thread is that discussion. */
  shows?: string | null;
  /** Markdown. `@ada` mentions, and `ticket:k3f9` links. */
  text: string;
  urgent?: boolean;
};
/** A message on its own, away from its conversation. */
export type MessageFound = {
  message: MessageShown;
  /** What the conversation is called, for you. */
  place_name: string;
};
/** A lengthy task told in one message that changes, instead of many (CHAT-8). */
export type MessageProgress = {
  /** What is going on now, in a few words. */
  note?: string;
  state: TaskState;
};
/** A message as one reader sees it. */
export type MessageShown = {
  /** The person an agent wrote it for. */
  asked_by?: string | null;
  at: number;
  attached?: (Attached)[];
  author: Writer;
  /** It was written by an agent, a workflow or a connected program, not by a person on screen. */
  automatic: boolean;
  /** What was made from it, such as a ticket. */
  became?: (string)[];
  by: string;
  /** The log position of its newest change, counting reactions and replies. */
  changed: number;
  channel?: string | null;
  /** The program that wrote it for them. It is shown as posted by that program (ACC-11). */
  client?: string | null;
  /** The name of the program that posted it for them. */
  client_name?: string | null;
  /** `channel:…`, `thread:…`, or the object it is about. */
  conversation: string;
  decision?: string | null;
  /** Who deleted it. Its text and files are gone. */
  deleted_by?: string | null;
  edited_at?: number | null;
  /** Identifiers of files. Read them with `files.get`. */
  files?: (string)[];
  id: string;
  /** Its place in the conversation, from 1. */
  n: number;
  /** Objects the text links to. */
  objects?: (string)[];
  /** Where the text came from, and whether agents may rely on it (ACC-14). */
  origin: Origin;
  /** The message in a thread that this repeats. */
  original?: Message | null;
  /** The part of the object it is about, such as `pull:12#line-3`. Whoever owns the object keeps what that means. */
  part?: string | null;
  pinned?: boolean;
  place: Scope;
  /** For a message that shows an object's discussion which you cannot read: only that there is a private conversation. */
  private?: boolean;
  progress?: MessageProgress | null;
  reactions: (Reacted)[];
  /** For a reply that was also sent to the channel: the message that repeats it there. */
  repeated_in?: string | null;
  /** This only repeats a reply from a thread, which has this identifier. */
  repeats?: string | null;
  /** How it got here, unless it was written in the web app: `mcp`, `api`, `cli`, or `run`. */
  route?: string | null;
  /** The run it came from. */
  run?: string | null;
  /** It is here because this object's discussion is followed here. Its thread is that discussion. */
  shows?: string | null;
  /** Markdown. `@ada` mentions, and `ticket:k3f9` links. */
  text: string;
  thread?: ThreadInfo | null;
  urgent?: boolean;
};
/** How a pull request's commits are put on a branch (MQ-11). */
export type Method = "merge" | "squash" | "rebase";
export type Milestone = {
  /** `YYYY-MM-DD`. */
  date?: string | null;
  /** Leave it out for a new one. */
  id?: string;
  name: string;
};
export type MilestoneStanding = {
  /** `YYYY-MM-DD`. */
  date?: string | null;
  /** Leave it out for a new one. */
  id?: string;
  name: string;
  progress: HowFar;
};
export type Mine = {
  /** Who you are there. */
  member: string;
  name: string;
  /** Its name in addresses. */
  org: string;
};
/** A model and what it costs, in dollars for a million tokens. */
export type Model = {
  /** How many tokens it can take in. */
  context: number;
  costs?: ModelCosts;
  /** What it costs when more than this many tokens go in, if that is different. */
  long?: ModelLongCosts | null;
  /** What the provider calls it, such as `claude-opus-5-6`. */
  name: string;
  /** How many tokens it can write in one answer. */
  output: number;
  /** What people read. The name if left out. */
  title?: string;
};
export type ModelAsksFor = {
  id: string;
  input: unknown;
  name: string;
};
export type ModelCosts = {
  /** Read again from an earlier request. The same as `input` if left out. */
  cache_read?: number | null;
  /** Kept for a later request. The same as `input` if left out. */
  cache_write?: number | null;
  input: number;
  output: number;
};
export type ModelLongCosts = {
  costs: ModelCosts;
  over: number;
};
/** What can be seen of a provider. Its key cannot be read back by anyone. */
export type ModelProvider = {
  /** Where it is reached. */
  address: string;
  connected_by: string;
  has_key: boolean;
  id: string;
  kind: ProviderKind;
  models: (Model)[];
  name: string;
  /** The position in the log at which it was connected. Earlier ones are preferred. */
  since: number;
  /** The last thing that went wrong with it, in words, until it answers again. */
  trouble?: string | null;
};
/** An answer exactly as the provider gave it. It goes back unchanged in every later request, which providers check, and which keeps what they have cached usable. */
export type ModelRaw = {
  content: unknown;
  kind: ProviderKind;
};
/** Something the model said. */
export type ModelSaid = {
  text: string;
} | {
  thought: string;
} | {
  use: ModelAsksFor;
};
export type ModelTokens = {
  cache_read: number;
  cache_write: number;
  input: number;
  output: number;
};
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
/** Where the earlier history of a file is. */
export type MovedFrom = {
  /** The commit to look from. */
  at: Oid;
  path: string;
};
export type NamedFile = {
  /** Whether this version changed it. */
  changed: boolean;
  line?: number | null;
  path: string;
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
export type NeededWhat = "draft" | "branch_gone" | "conflicts" | "changes_requested" | "check_failed" | "check_waiting" | "approvals" | "evidence" | "rules" | "untrusted" | "before" | "nothing_to_merge" | "commits" | "left_queue" | "queue";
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
export type NotStartedReason = "condition" | "overlap" | "too_many" | "loop" | "emergency" | "paused" | "access" | "broken";
/** What the holder leaves for whoever comes next (TKT-13). */
export type Note = {
  at: number;
  author: Author;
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
export type Outcome = "open" | "answered" | "withdrawn" | "expired";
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
export type PasskeyInfo = {
  /** Milliseconds since 1970, as are the others. */
  created: number;
  id: string;
  last_used: number;
  name: string;
};
export type Pending = {
  org: string;
  /** Why it did not work. Being worked on, if left out. */
  refused?: string | null;
};
/** Who and when, as the commit says. Anyone can write anything here. */
export type Person = {
  /** Milliseconds since 1970. */
  at: number;
  email: string;
  name: string;
};
/** Lines next to each other that came from the same commit. */
export type Piece = {
  /** Absent if they are older than the search went. */
  commit?: Oid | null;
  count: number;
  /** The first of them, counted from 1. */
  line: number;
  line_then: number;
  /** What the file was called then, and where the first of the lines was in it. */
  path: string;
};
/** A place and its visibility. */
export type Place = {
  name: string;
  scope: Scope;
  visibility: VisibilityName;
};
export type PollChoice = {
  /** Choosing it approves something. It then cannot be what happens when nobody answers. */
  approves?: boolean;
  /** What happens if it is chosen. */
  consequence?: string;
  label: string;
};
/** What others see about someone now. */
export type PresenceNow = {
  /** When messages reach them again, if they are quiet. */
  back_at?: number | null;
  emoji: string;
  /** They are off, or do not want to be disturbed. */
  quiet: boolean;
  text: string;
};
/** What a submitter is told about where their ticket is. Nothing about how the team works. */
export type Progress = "started" | "done" | "received" | "planned" | "closed";
export type Project = {
  /** Projects that have to be done before this one can be. */
  after: (string)[];
  changed_at: number;
  created_at: number;
  created_by: Author;
  ended_at?: number | null;
  /** What should be true when it is done. */
  goal: string;
  /** From the latest update. */
  health?: Health | null;
  id: string;
  /** The larger goal it serves. */
  initiative?: string | null;
  lead?: string | null;
  milestones: (Milestone)[];
  name: string;
  origin: Origin;
  start?: string | null;
  state: ProjectState;
  target?: string | null;
  /** The teams that work on it, the one that leads it first. */
  teams: (string)[];
};
/** One line about a project. */
export type ProjectBrief = {
  forecast?: Forecast | null;
  likely_late: boolean;
  percent: number;
  project: Project;
  tickets: number;
};
/** What the lead tells everyone now and then. */
export type ProjectReport = {
  at: number;
  by: Author;
  health: Health;
  origin: Origin;
  project: string;
  seq: number;
  text: string;
};
export type ProjectState = "active" | "paused" | "done" | "cancelled" | "planned";
export type Promised = "answer" | "resolve" | "review";
/** What a ticket asks of its acceptance criteria before it is done. */
export type Proof = "none" | "supported" | "accepted";
export type Proposal = {
  asked_at: number;
  asked_by: Author;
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
  written_by?: Author | null;
};
export type ProposalState = "created" | "dropped" | "asked" | "written";
export type Provider = {
  oidc: {
  /** What it calls Plumbline. */
  client: string;
  /** Its address, exactly as it writes it itself. */
  issuer: string;
};
} | {
  saml: {
  /** Where it signs people in. */
  address: string;
  /** In PEM. Two while it changes from one to the other. */
  certificates: (string)[];
  /** What it calls itself, its entity ID. */
  issuer: string;
};
};
/** The kind of service a model is reached through. */
export type ProviderKind = "anthropic" | "compatible";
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
  left_queue?: LeftQueue | null;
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
/** At `at`, in characters of the text before the edit, takes out `remove` characters and puts in `insert`. */
export type Put = {
  at: number;
  insert?: string;
  remove?: number;
};
export type PutOffIn = {
  ticket: string;
  /** Milliseconds since 1970. Leave it out to take the date away. */
  until?: number | null;
};
export type QueueCauseCount = {
  cause: QueueRemovalCause;
  times: number;
};
/** A check that has to pass on a combined version. */
export type QueueCheck = {
  /** It passed before on exactly these contents, in this run. */
  before?: string | null;
  /** How many of them are from an earlier test of the same contents, for the same entry. */
  carried?: number;
  name: string;
  /** It cannot be tried again, although the limit would allow it. */
  over?: boolean;
  /** This run passed without trying again what failed before for one of the pull requests, so it does not count, and the check runs once more. */
  redo?: string | null;
  tries: (QueueTry)[];
};
export type QueueCheckCount = {
  check: string;
  times: number;
};
export type QueueCheckShown = {
  /** How many times it failed on exactly these contents in earlier tests. */
  failed_before: number;
  name: string;
  /** It failed and then passed on the same contents. */
  unreliable: boolean;
  verdict: QueueVerdict;
};
export type QueueDay = {
  /** In millionths of a dollar. */
  cost: number;
  /** Milliseconds since 1970. */
  day: number;
  /** Tests that failed. */
  failed: number;
  /** And nine of ten no longer than this. */
  long_time?: number | null;
  merged: number;
  removed: number;
  /** How many times an entry had to be tested once more. */
  retests: number;
  tests: number;
  /** From being queued to being merged, in milliseconds: half of them took no longer than this. */
  usual_time?: number | null;
};
/** What held an entry up that others did, by how often (MQ-6). */
export type QueueDelays = {
  freezes: number;
  pauses: number;
  urgent: number;
};
/** One pull request in the queue, or a stack of them that lands as one. */
export type QueueEntry = {
  /** Milliseconds since 1970. */
  at: number;
  /** It was queued because someone asked for it to merge once it is ready. */
  automatic: boolean;
  branch: string;
  /** Who queued it, with all their limits, because it is them who merges. */
  by: Actor;
  bypass?: Bypass | null;
  /** What the branch moved to. */
  commit?: Oid | null;
  delays: QueueDelays;
  ended?: number | null;
  history: (QueueNote)[];
  id: string;
  /** How many times something that came later went ahead of it. */
  overtaken: number;
  priority: QueuePriority;
  /** The lowest of a stack first. */
  pulls: (QueuedPull)[];
  removal?: QueueRemoval | null;
  repo: string;
  state: QueueEntryState;
  /** How many times it was tested. */
  tests: number;
  /** Ahead of everything else. */
  urgent: boolean;
};
export type QueueEntryState = "testing" | "merged" | "removed" | "waiting" | "passed";
export type QueueHalt = {
  /** Milliseconds since 1970. */
  at: number;
  by: Author;
  reason: string;
  /** When it ends by itself. A pause does not. */
  until?: number | null;
};
/** Something that happened to an entry. */
export type QueueNote = {
  /** Milliseconds since 1970. */
  at: number;
  what: QueueStep;
};
/** What a pull request adds to a combined version. */
export type QueuePart = {
  before: Oid;
  commit: Oid;
  entry: string;
  pull: number;
};
export type QueuePriority = "low" | "normal" | "high";
/** A pull request, as short as a queue shows it. */
export type QueuePull = {
  author: Author;
  /** The version that was queued. */
  head: Oid;
  id: number;
  title: string;
};
/** Why an entry is not in the queue any more, with what shows it (MQ-4). */
export type QueueRemoval = {
  /** Checks that failed, or files that do not go together. */
  about: (string)[];
  /** Whether that is still being found out. */
  asking?: boolean;
  /** Who took it out, if someone did. */
  by?: Author | null;
  cause: QueueRemovalCause;
  /** The test that showed it. */
  test?: string | null;
  /** In plain words. */
  text: string;
  /** The pull requests it does not go together with, if that is the cause. */
  with: (number)[];
};
/** Why an entry left without merging. */
export type QueueRemovalCause = "check_failed" | "timed_out" | "branch_gone" | "untried" | "conflict" | "nothing_left" | "policy" | "changed" | "by_hand";
/** An entry, and where it stands. */
export type QueueRow = {
  entry: QueueEntry;
  /** When it should merge, in milliseconds since 1970, if everything passes and tests take as long as they usually do. Absent while nobody can tell. */
  expected?: number | null;
  /** Its place in line, from 1. Absent once it is out. */
  place?: number | null;
  pulls: (QueuePull)[];
  /** Why it is where it is. */
  why: string;
};
/** How a queue works. Every number has a value when nobody has set one. */
export type QueueSettings = {
  /** How many groups are tested at the same time, each on the expectation that those ahead pass. */
  at_once?: number;
  /** How many times a pull request can be removed for a failed or timed-out check before its own contents have to change. No limit, if absent. Those that merge with no person involved always have one, and for them the same contents count in every pull request. */
  failures?: number | null;
  /** Wait until there are this many to test together. */
  least?: number;
  /** The most entries that are tested and merged together. */
  most?: number;
  /** How many times later entries may go ahead of one. */
  overtakes?: number;
  /** How many times a failed check is tried again on the same contents. */
  retries?: number;
  /** A test that takes longer than this has failed. */
  test_minutes?: number;
  /** But no longer than this many minutes. */
  wait_minutes?: number;
};
export type QueueShort = {
  branch: string;
  frozen: boolean;
  paused: boolean;
  repo: string;
  repo_name: string;
  testing: number;
  waiting: number;
};
export type QueueStep = "added" | "removed" | {
  testing: {
  test: string;
};
} | {
  passed: {
  test: string;
};
} | {
  sent_back: {
  why: string;
};
} | {
  retried: {
  check: string;
  test: string;
};
} | {
  moved: {
  by: Author;
  priority: QueuePriority;
  reason: string;
  urgent: boolean;
};
} | {
  overtaken: {
  by: string;
};
} | {
  merged: {
  commit: Oid;
};
};
/** Entries tested together, on top of the branch and of everything ahead of them. The commit is the very one that the branch moves to. */
export type QueueTest = {
  /** Pull requests ahead of it that are part of what is tested and were not merged yet. */
  ahead: (number)[];
  /** Not a group of the queue: it finds out which entry another one does not go together with. */
  asks?: boolean;
  /** Milliseconds since 1970. */
  at: number;
  begun: boolean;
  branch: string;
  checks: (QueueCheck)[];
  commit: Oid;
  /** In millionths of a dollar. */
  cost: number;
  ended?: number | null;
  entries: (string)[];
  id: string;
  /** What it is built on: where the branch was, or the commit of the group ahead. */
  onto: Oid;
  /** In order. The last one has the commit that is tested. */
  parts: (QueuePart)[];
  /** How it ended, once it has. */
  passed?: boolean | null;
  repo: string;
  /** The test that this is the rest of, when that was split. It has the same contents and so the same result. */
  rest_of?: string | null;
  tree: Oid;
  trouble?: QueueTrouble | null;
  /** When it has taken too long. */
  until: number;
  /** Why what is in it cannot be relied on, if it cannot (ACC-14). */
  untrusted?: Untrusted | null;
};
/** A test with what its checks come to. */
export type QueueTestShown = {
  checks: (QueueCheckShown)[];
  /** Every run on this version. */
  runs: (string)[];
  test: QueueTest;
  verdict: QueueVerdict;
};
export type QueueTotals = {
  /** In millionths of a dollar. */
  cost: number;
  /** Tests that failed. */
  failed: number;
  /** And nine of ten no longer than this. */
  long_time?: number | null;
  merged: number;
  removed: number;
  /** How many times an entry had to be tested once more. */
  retests: number;
  tests: number;
  /** From being queued to being merged, in milliseconds: half of them took no longer than this. */
  usual_time?: number | null;
};
/** Why a group fails whatever its checks say. */
export type QueueTrouble = "timed_out" | {
  conflict: {
  files: (string)[];
};
} | "nothing_left" | "commits" | {
  refused: {
  why: string;
};
};
/** One try of a check. */
export type QueueTry = {
  /** Milliseconds since 1970. */
  at: number;
  passed: boolean;
  run: string;
  /** Its run ended without saying anything about the check. */
  silent?: boolean;
  /** Tests that failed before for a pull request, and that this run neither passed nor failed although it was asked to. It does not count as a pass then. The first of them, by name. */
  untried?: (string)[];
};
export type QueueVerdict = "untested" | "testing" | "passed" | "failed";
/** A pull request in an entry, at the version that was queued. */
export type QueuedPull = {
  head: Oid;
  /** Stands for what the pull request itself changes. It stays the same when the branch moves on, and when a new commit changes nothing. */
  own: string;
  pull: number;
};
export type Reacted = {
  count: number;
  emoji: string;
  /** Whether you are one of them. */
  mine: boolean;
  /** The first few, by name. */
  names: (string)[];
};
/** Why someone has the level they have, one step for each thing that decided it (ACC-7). */
export type Reason = "role" | "visibility" | "given" | "team" | "own" | "not_member" | "nothing" | "sponsor" | "paused" | "asked_by" | "owner" | "limit";
export type Recurring = {
  /** The first day, from which the rhythm is counted. */
  from: string;
  id: string;
  /** The tickets it made, latest first, 20 at most. */
  made: (string)[];
  /** The next day on which a ticket is created. Days begin at midnight UTC. */
  next: string;
  origin: Origin;
  owner: string;
  paused: boolean;
  rhythm: Rhythm;
  set: unknown;
  team: string;
  title: string;
  /** Skip a time while the ticket before is still open. */
  wait: boolean;
};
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
export type Replace = {
  /** A passage exactly as it is in the text. It has to be there once. */
  find: string;
  /** What to put there. Empty takes the passage out. */
  with: string;
};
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
export type Retired = {
  at: number;
  by: Author;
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
export type Rhythm = {
  days: number;
} | {
  weeks: {
  every: number;
  on: (number)[];
};
} | {
  months: {
  day: number;
  every: number;
};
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
export type Run = {
  /** Runs about the same subject take turns (WF-11). */
  about: string;
  /** When it next looks at its own time limits. */
  alarm?: number | null;
  /** Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. */
  asked_by?: string | null;
  /** Failures of earlier runs that this one has to try again (MQ-5). */
  cases?: (FailedCase)[];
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
  /** Its version is one that only a branch has, and not the one in force. */
  edited?: boolean;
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
/** How the plan changed after it began. */
export type ScopeChange = {
  added: Figure;
  /** The work that was there at that time. */
  before: number;
  /** How much estimates of tickets in it went up. */
  grew: Figure;
  now: number;
  removed: Figure;
  /** How much they went down. */
  shrank: Figure;
  /** From when on it counts: the first day of the project or cycle, or its first ticket. */
  since: number;
};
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
export type Settled = {
  at: number;
  by: Author;
};
/** A channel's sharing, as anyone in the channel may see it. */
export type ShareOut = {
  by: Writer;
  channel: string;
  id: string;
  /** How long messages are kept now. */
  keep_days?: number | null;
  /** Who of theirs is in the channel. */
  members: (Writer)[];
  name: string;
  /** The other organization's own setting. The shortest one counts. */
  their_days?: number | null;
  /** The address of the organization it is shared with. Absent while nobody took up the offer. */
  with?: string | null;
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
/** What happens when the deadline passes without an answer. Silence never approves anything. */
export type Silence = "stop" | "wait" | {
  take: number;
};
/** Edits that one person made without a long pause. */
export type Sitting = {
  /** Characters written and taken out. */
  added: number;
  /** When the last of them was made. */
  at: number;
  by: Author;
  /** The version before them, and the one they led to. */
  from: number;
  removed: number;
  to: number;
};
export type SortBy = "priority" | "created" | "updated" | "due" | "title" | "estimate";
/** Who answered for an agent when a direct conversation began. */
export type SponsorHere = {
  agent: string;
  sponsor: Subject;
};
export type StatusDef = {
  category: Category;
  /** Lower case, such as `ready_for_design`. Permanent, unlike the name. */
  id: string;
  name: string;
};
export type Stay = {
  category: Category;
  /** One in ten took longer than this many minutes. */
  slow: number;
  /** Those that finished in these weeks, the longest in this state first. */
  tickets: (string)[];
  /** Half of the stays were shorter than this many minutes, and half were longer. */
  usual: number;
};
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
export type StepCache = {
  /** Files whose contents decide whether the cache is still exactly right, such as `Cargo.lock`. */
  key?: (string)[];
  name: string;
  /** The folders, in the step's folder or as whole paths such as `/root/.cargo`. */
  paths: (string)[];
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
/** A runner's hold on a step. */
export type StepHold = {
  /** The access token the step works with. It ends with the hold. */
  client?: string | null;
  runner: string;
  /** When another runner may take the step if this one says nothing. */
  until: number;
};
export type StepIfUnknown = "retry" | "fail" | "ask";
/** Files to keep, with what they are if they can be read as results. */
export type StepKeep = {
  /** `code`, or `model` for a proof about a model of the code. */
  about?: string | null;
  /** 30 if left out. */
  days?: number | null;
  /** The kind of result, such as `junit`, `lcov`, `kani` or `lean`. */
  format?: string | null;
  /** A path in the step's folder, where `*` is any part of a name and `**` any folders. */
  path: string;
};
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
  /** The machine that has or had the current attempt. */
  runner?: string | null;
  started_at?: number | null;
  state: StepState;
  /** When its attempt, its wait, or the delay before trying again is over. */
  until?: number | null;
};
/** Another program that a step uses, such as a database (CI-5). */
export type StepService = {
  env?: Record<string, string>;
  /** Such as `postgres:16`. */
  image: string;
  /** It is ready once this port answers. */
  port: number;
  /** Instead of what the image runs by itself. */
  run?: string | null;
  /** How long it may take to be ready. 60 if left out. */
  seconds?: number | null;
};
/** The step runs `into` times at once, each with a part of the files. They are listed in the file `$TESTS`, one on each line. */
export type StepSplit = {
  /** Such as `tests/**∕*.test.ts`. How long each took is known if the step keeps its results as `junit`. */
  files: string;
  into: number;
};
export type StepState = "pending" | "running" | "waiting" | "succeeded" | "failed" | "skipped" | "cancelled" | "unknown";
/** How strong evidence has to be, strongest first (EV-4). */
export type Strength = "proved" | "checked_within_limits" | "tested" | "demonstrated" | "reviewed" | "asserted";
/** A run of text and what became of it. */
export type Stretch = {
  fate: Fate;
  text: string;
};
export type Subject = {
  member: string;
} | {
  team: string;
};
/** Something to set, and the similar tickets it was taken from. */
export type Suggested = {
  because: (string)[];
  of: number;
  /** How many of the similar tickets speak for it, out of `of`. */
  speaks: number;
  value: string;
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
  /** Someone of the team has to respond within this many hours: take it, plan it, change it, or write to whoever sent it. */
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
export type TaskState = "working" | "done" | "failed";
export type Template = {
  about: string;
  changed_at: number;
  changed_by: Author;
  changes: (Change)[];
  id: string;
  name: string;
  origin: Origin;
  parameters: (Parameter)[];
  team: string;
};
export type TestChange = "same" | "new" | "broken" | "fixed" | "skipped" | "unskipped" | "unknown";
/** One test in one attempt. */
export type TestLine = {
  at: number;
  change: TestChange;
  file?: string | null;
  item: number;
  /** What it said when it failed. */
  message?: string;
  millis: number;
  outcome: TestOutcome;
  /** What makes it fail in the same way again, from a property called `seed` or `case`. */
  seed?: string | null;
  /** Its failures do not count until then. */
  set_aside_until?: number | null;
  step: string;
  /** Its class or file, and its name: `cart > adds a line`. */
  test: string;
  /** It passed and failed on the same contents before. */
  unreliable: boolean;
};
export type TestOutcome = "failed" | "passed" | "skipped";
export type TestPastResult = {
  attempt: number;
  commit?: string | null;
  item: number;
  message: string;
  millis: number;
  outcome: TestOutcome;
  run: string;
  when: number;
};
/** A test whose failures do not count for a while. */
export type TestSetAside = {
  at: number;
  by: string;
  reason: string;
  until: number;
};
/** The channel as its host has it. */
export type There = {
  archived: boolean;
  channel: string;
  /** How long messages are kept: the shorter time of the two organizations. */
  keep_days?: number | null;
  name: string;
  /** The name of the organization it belongs to. */
  organization: string;
  purpose: string;
};
export type ThreadInfo = {
  /** Read it with `chat.read`. */
  conversation: string;
  last_at: number;
  lately: (Writer)[];
  replies: number;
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
  created_by: Author;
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
export type TicketGroup = {
  /** How many there are, also those left out below. */
  count: number;
  /** The sum of their estimates. */
  estimate: number;
  /** What its tickets have in common, such as a status or a member's identifier. Absent for those that have none. */
  key?: string | null;
  tickets: (Brief)[];
};
/** An unfinished ticket and what it waits on among the others shown. */
export type TicketNode = {
  /** How many of what it waits on are not in this graph. */
  elsewhere: number;
  ticket: Brief;
  /** Finishing only this one makes these ready, unless someone put them off. */
  unblocks: (string)[];
  /** Tickets in this graph that have to finish first. */
  waits_on: (string)[];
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
export type Told = {
  at: number;
  /** The team wrote it. Otherwise it is your own. */
  from_team: boolean;
  text: string;
};
/** How a state is shown, next to its word. */
export type Tone = "waiting" | "active" | "done" | "off";
/** What came of something the model wanted done. */
export type ToolResult = {
  failed: boolean;
  id: string;
  text: string;
};
export type TranscriptEntry = {
  at: number;
  item: number;
  /** Its place in the record, from 0. */
  number: number;
  part: TranscriptPart;
  run: string;
  time: number;
};
/** One line of an agent's record. */
export type TranscriptPart = {
  began: {
  system: string;
  task: string;
};
} | {
  said: {
  blocks: (ModelSaid)[];
  /** In millionths of a dollar. */
  cost: number;
  model: string;
  /** The answer as the provider gave it. Never shown. */
  raw?: ModelRaw | null;
  /** Why it is not part of the conversation, if it is not. */
  unused?: string | null;
  used: ModelTokens;
};
} | {
  results: (ToolResult)[];
} | {
  told: {
  by?: string | null;
  text: string;
};
} | {
  note: string;
} | {
  ended: AgentOutcome;
};
export type TypeDef = {
  id: string;
  name: string;
};
export type Unread = {
  about: About;
  count: number;
  /** The first 20 you have not seen. */
  messages: (MessageShown)[];
};
/** A test that passed and failed on the same contents (CI-8). */
export type UnreliableTest = {
  aside?: TestSetAside | null;
  /** The latest of them, with a run in which it failed and one in which it passed. */
  contents: RepoContents;
  failed_in: string;
  first_at: number;
  last_at: number;
  /** Who looks after it. */
  owner: string;
  passed_in: string;
  place: Scope;
  step: string;
  test: string;
  /** The ticket about it, once there is one. */
  ticket?: string | null;
  /** On how many versions it did both. */
  times: number;
  workflow: string;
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
export type UrgentFrom = "people" | "nobody" | "anyone";
export type Verdict = "approve" | "request_changes" | "comment";
export type VersionWhy = "opened" | "pushed" | "rewritten" | "reopened";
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
/** What a ticket was promised, and whether that was kept. */
export type Watch = {
  due: number;
  /** When it was flagged as at risk. */
  flagged?: number | null;
  /** When what was promised happened. */
  kept?: number | null;
  /** When it was missed. */
  missed?: number | null;
  promise: Promised;
  since: number;
  /** The name of the team's target, or the pull request that waits. */
  target: string;
  team: string;
  ticket: string;
};
export type Week = {
  by_agents: Figure;
  by_people: Figure;
  created: Figure;
  finished: Figure;
  /** When it began, in milliseconds since 1970. The last one ends now. */
  from: number;
  reopened: Figure;
  /** The work that was finished, in estimates. A ticket without one counts as 1. */
  work: Figure;
};
export type What = "folder" | "file" | "program" | "link" | "submodule";
export type Which = {
  ticket: string;
};
export type Why = "mention" | "group" | "everyone" | "direct" | "decision" | "not_sent";
export type Workflow = {
  about: string;
  created_at: number;
  created_by: string;
  id: string;
  /** The number of the newest version. One that waits to be accepted does not run yet. */
  latest?: number;
  /** The event kinds it listens to, and where. */
  listens: ((unknown)[])[];
  /** Events that matched while it was paused. */
  missed: number;
  name: string;
  /** Accountable for what it does. It can never do more than they can (ACC-12). */
  owner: string;
  /** The file in its repository that says what it is, if it is kept there. */
  path?: string | null;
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
/** A file of the default branch, or one that only other branches have so far. */
export type WorkflowInCode = {
  path: string;
  /** Why the text on the default branch cannot be used, if so. The earlier version stays in force. */
  problem?: string | null;
  repo: string;
  /** A version that waits until someone accepts what it widens. */
  waits?: WorkflowWaits | null;
  workflow: string;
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
/** What one branch says instead of the default branch. */
export type WorkflowOnBranch = {
  branch: string;
  /** Who moved the branch. */
  by: string;
  path: string;
  repo: string;
  version: number;
  /** If not empty, it does not run on the branch either, and these are the reasons. */
  widens: (string)[];
  workflow: string;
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
  /** What it can still change after it has read something from outside that nobody accepted: operations such as `tickets.comment`, or `tickets.*` for a whole area. Nothing if left out. */
  when_untrusted?: (string)[];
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
  /** Folders to start from as an earlier run left them. */
  cache?: (StepCache)[];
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
  /** Files to keep when the step has ended, whether it succeeded or not. */
  keep?: (StepKeep)[];
  /** The group of machines that runs it. Any that this place may use, if left out. */
  machines?: string | null;
  /** Runs the step once for each combination, such as `{ node = ["22", "24"], os = ["alpine", "debian"] }`. Read a setting as `each.node`, also in `image`. */
  matrix?: Record<string, (unknown)[]>;
  /** The run goes on, and can succeed, if this step fails. */
  may_fail?: boolean;
  /** 15 if left out, or 60 for an agent. A wait or a question has no limit of its own. */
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
  /** Files in the repository that the command depends on, such as `src/**`. If they and everything else it is given are as in an earlier run, that result is used again. Name all of them: the command can read others, but a change to those is not noticed. */
  reuse?: (string)[];
  /** A command, run by `bash -e`. Give it values through `env`, not with `{{ }}`, so that text other people wrote is never read as a command. */
  run?: string | null;
  /** Secrets given to this step only, as environment variables of the same name. */
  secrets?: (string)[];
  /** Started before the step, ready when it starts, and reached at `localhost`. */
  services?: (StepService)[];
  size?: MachineSize;
  /** Divides test files over several machines by how long they took before. */
  split?: StepSplit | null;
  /** Earlier steps whose kept files are put in this step's folder. Those of a step that ran several times are put in folders such as `test-1` and `test-2`. */
  take?: (string)[];
  wait?: WaitStep | null;
  /** A condition. The step is skipped if it does not hold. */
  when?: string | null;
  /** Combinations to leave out. One setting is enough to leave out all that have it. */
  without?: (Record<string, never>)[];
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
export type WorkflowWaits = {
  /** Who brought it to the default branch. */
  by: string;
  version: number;
  /** What it could do that the version in force cannot, in words. */
  widens: (string)[];
};
/** When someone works. Minutes are after midnight in their own time. */
export type WorkingHours = {
  /** 1 is Monday and 7 is Sunday. */
  days: (number)[];
  from: number;
  /** Earlier than `from` when they work past midnight. */
  to: number;
  /** Minutes to add to UTC to get their time: -180 in Buenos Aires. */
  utc_offset: number;
};
/** Why a message is worth reading first. */
export type Worth = "mentions_you" | "open_decision" | "decided" | "became_work" | "urgent" | "pinned" | "discussed" | "question";
/** Who wrote something, for readers who may not see the list of members, such as guests. */
export type Writer = {
  id: string;
  kind: MemberKind;
  name: string;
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
  /** Which members have a picture. Get one with access.picture. */
  "access.pictures": { input: Record<string, never>; output: {
  /** For each member who has one, by identifier, something that changes when the picture does. */
  pictures: Record<string, string>;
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
  /** Lets the identity provider add and remove members by itself, with SCIM, using a secret you give it. */
  "access.set_provisioning": { input: {
  /** SHA-256, in lower-case hexadecimal, of a random secret of at least 32 bytes that you give to the provider. Whoever makes it keeps it. Stops provisioning, if left out. */
  hash?: string | null;
}; output: Record<string, never> };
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
  /** Lets members sign in through an identity provider, with OpenID Connect or SAML, and can require it. */
  "access.set_single_sign_on": { input: {
  /** Whoever the provider knows becomes a member by signing in. Otherwise they have to be invited, or added by the provider. */
  joins?: boolean;
  /** Turns single sign-on off, if left out. */
  provider?: Provider | null;
  /** Members can get in no other way. Owners still can, so that a broken provider locks nobody out for good. Access tokens go on working. */
  required?: boolean;
}; output: {
  /** Whether the secret the provider gave for Plumbline is set. Only some providers need one. */
  has_secret: boolean;
  joins: boolean;
  /** None is set up, if left out. */
  provider?: Provider | null;
  /** Whether the provider can add and remove members by itself. */
  provisioning: boolean;
  required: boolean;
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
  /** How members sign in through the organization's identity provider. */
  "access.single_sign_on": { input: Record<string, never>; output: {
  /** Whether the secret the provider gave for Plumbline is set. Only some providers need one. */
  has_secret: boolean;
  joins: boolean;
  /** None is set up, if left out. */
  provider?: Provider | null;
  /** Whether the provider can add and remove members by itself. */
  provisioning: boolean;
  required: boolean;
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
  /** Stops someone who has only your email address from getting your account. */
  "account.cancel_recovery": { input: Record<string, never>; output: Record<string, never> };
  /** Creates an organization, with you as its owner. It is among your organizations a moment later. */
  "account.create_organization": { input: {
  /** Short lower-case name used in addresses, such as `acme`. Cannot be changed. */
  handle: string;
  name: string;
}; output: Record<string, never> };
  /** Takes you out of every organization and deletes your account. What you wrote and made stays, under a neutral name. */
  "account.delete": { input: Record<string, never>; output: Record<string, never> };
  /** Where you are signed in, and when each was last used. Programs with an access token are listed with the tokens of each organization. */
  "account.devices": { input: Record<string, never>; output: (Device)[] };
  /** Changes the name new organizations know you by. Your name in an organization you are in is changed there. */
  "account.edit": { input: {
  name: string;
}; output: Record<string, never> };
  /** Accepts an invitation. The organization is among yours a moment later, or says there why not. */
  "account.join": { input: {
  /** The invitation you were sent by email. It is for one of your own addresses. */
  invitation?: string | null;
  org: string;
  /** The secret in the link you were given. */
  secret?: string | null;
}; output: Record<string, never> };
  /** Your name, addresses, and ways to sign in, in every organization. */
  "account.me": { input: Record<string, never>; output: {
  deletion?: Deletion | null;
  emails: (string)[];
  id: string;
  /** The organization whose single sign-on made this account. */
  made_by?: string | null;
  name: string;
  passkeys: (PasskeyInfo)[];
  password: boolean;
  /** Someone who has only the email address gets the account at this time, unless you stop it. */
  recovering?: number | null;
  recovery_code: boolean;
} };
  /** The organizations you are in, and those you are creating or joining. */
  "account.organizations": { input: Record<string, never>; output: {
  organizations: (Mine)[];
  /** Those you are creating or joining. */
  waiting: (Pending)[];
} };
  /** Takes an address off your account. One has to stay, for getting the account back. */
  "account.remove_email": { input: {
  email: string;
}; output: Record<string, never> };
  /** Stops a passkey from signing you in. */
  "account.remove_passkey": { input: {
  passkey: string;
}; output: Record<string, never> };
  /** Stops your password from signing you in. */
  "account.remove_password": { input: Record<string, never>; output: Record<string, never> };
  /** Replaces the code that gives you your account back if you lose every other way in. */
  "account.set_recovery_code": { input: {
  /** SHA-256, in lower-case hexadecimal, of a random code of at least 80 bits. Whoever makes it keeps it. Plumbline never sees it. */
  hash: string;
}; output: Record<string, never> };
  /** Signs out one device, or every other device, at once. */
  "account.sign_out": { input: {
  /** One of your devices. All but the one you ask from, if left out. */
  device?: string | null;
}; output: Record<string, never> };
  /** Finds the mistakes in the description of an agent without saving it, and turns its text into a form or a form into text. */
  "agents.check": { input: {
  definition?: AgentDefinition | null;
  text?: string | null;
}; output: {
  /** Absent if the text cannot be read. */
  definition?: AgentDefinition | null;
  problems: (AgentProblem)[];
  text: string;
} };
  /** One agent: how it should work, its model, what it may use and where, its limits, and who answers for it. */
  "agents.get": { input: {
  agent: string;
  /** An earlier version. The one it works by now if left out. */
  version?: number | null;
}; output: {
  /** Absent for an agent that works outside Plumbline. */
  agent?: Agent | null;
  can_change: boolean;
  member: Member;
  paused: boolean;
  /** Its text. Absent if it names places you cannot see. */
  text?: string | null;
} };
  /** Lets agents work again. Runs that were paused stay paused unless you choose to continue them all. */
  "agents.lift_stop": { input: {
  place: Scope;
  /** Continue every run the stop paused. */
  resume?: boolean;
}; output: {
  /** Runs that were paused by it and have not ended. */
  runs: (string)[];
} };
  /** The agents of the organization: what each is for, the model it thinks with, and who answers for it. */
  "agents.list": { input: Record<string, never>; output: {
  /** Whether any model provider is connected. Without one, agents that Plumbline runs cannot work. */
  can_think: boolean;
  items: (AgentListed)[];
} };
  /** Creates an agent from its text, or saves a new version of one. You answer for an agent you create, and it can never do more than you can. Where you manage a place it asks for, it is given access there. */
  "agents.save": { input: {
  /** To change an agent there is. A new one if left out. */
  agent?: string | null;
  /** Who answers for a new agent. You, if left out. */
  sponsor?: Subject | null;
  text: string;
}; output: {
  agent: Agent;
  /** Places the agent asks for and cannot reach yet, because you do not manage them. Someone who does can give it access. */
  waits_for: (Scope)[];
} };
  /** Changes the most a working agent may cost in this step. The budgets of its run, workflow, team and organization still hold. */
  "agents.set_limit": { input: {
  /** The step's position in its workflow, from 0. */
  at: number;
  /** The most this step may cost in all, what it cost already included. */
  dollars: number;
  /** For a step with `each`, which item, from 1. */
  item?: number;
  run: string;
}; output: Record<string, never> };
  /** Stops all agent activity in a place at once. Every agent run there pauses, nothing is cleaned up, and no new one starts until it is lifted. */
  "agents.stop_all": { input: {
  /** `org`, a team or a repository. */
  place: Scope;
}; output: {
  at: number;
  by: string;
  place: Scope;
} };
  /** Sends a message to an agent while it works. It reads it before it goes on thinking, and treats it as part of its task. */
  "agents.tell": { input: {
  /** The step's position in its workflow, from 0. */
  at: number;
  /** For a step with `each`, which item, from 1. */
  item?: number;
  run: string;
  text: string;
}; output: Record<string, never> };
  /** Everything an agent was told, said, did and got back in a step of a run, in order. It can be searched. */
  "agents.transcript": { input: {
  /** The step's position in its workflow, from 0. */
  at: number;
  /** Begin at this line, counted from 0. */
  from?: number;
  /** For a step with `each`, which item, from 1. */
  item?: number;
  run: string;
  /** Only lines with this text in them, in upper or lower case. */
  search?: string | null;
}; output: {
  items: (TranscriptEntry)[];
  /** Where to go on, if there is more. */
  next?: number | null;
} };
  /** Every version of an agent, newest first, with who saved it and when. */
  "agents.versions": { input: {
  agent: string;
  /** An earlier version. The one it works by now if left out. */
  version?: number | null;
}; output: {
  items: (AgentVersionLine)[];
} };
  /** How far an agent is with its step of a run: its plan, what it does now, and what it cost so far. */
  "agents.work": { input: {
  /** The step's position in its workflow, from 0. */
  at: number;
  /** For a step with `each`, which item, from 1. */
  item?: number;
  run: string;
}; output: {
  /** Absent if the agent has not begun. */
  work?: AgentWork | null;
} };
  /** What a team, repository, workflow, agent, run or the organization may spend, and has spent. Amounts are in millionths of a dollar. */
  "budgets.get": { input: {
  /** `org`, `team:…`, `repo:…`, `workflow:…`, `agent:…` or `run:…`. */
  budget: string;
}; output: {
  /** Absent when nobody set one, so there is no limit here. */
  budget?: Budget | null;
} };
  /** Limits what a team, repository, workflow, agent, run or the organization may spend. Work that does not fit is paused, not lost. */
  "budgets.set": { input: {
  /** `org`, `team:…`, `repo:…`, `workflow:…`, `agent:…` or `run:…`. */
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
  /** Adds a picture that everyone in the organization can use as an emoji. */
  "chat.add_emoji": { input: {
  /** A PNG, GIF, JPEG or WebP picture of up to 64 KB, in base64. */
  base64: string;
  /** Written between colons: `shipit` for `:shipit:`. */
  name: string;
}; output: {
  by: string;
  /** The picture as a data address: `data:image/png;base64,…`. */
  image: string;
  /** Written between colons, as in `:shipit:`. */
  name: string;
} };
  /** Adds members or whole teams to a channel. In a private channel, or for a guest or a team, this needs manage access. */
  "chat.add_members": { input: {
  channel: string;
  members?: (string)[];
  teams?: (string)[];
}; output: Record<string, never> };
  /** Closes a channel to new messages, or opens it again. Everything in it stays and can be searched. */
  "chat.archive_channel": { input: {
  /** False to open it again. */
  archived: boolean;
  channel: string;
}; output: {
  /** Nothing can be added while it is archived. */
  archived: boolean;
  /** For direct messages: whom it was opened for, with whoever opened it. */
  between?: (string)[];
  created_at: number;
  created_by: string;
  id: string;
  /** Messages go after this many days. The organization's own setting applies too, and the shorter of the two counts. */
  keep_days?: number | null;
  kind: ChannelKind;
  /** Empty for direct messages, which are called after who is in them. */
  name: string;
  /** An agent in it got another sponsor, so it goes on in a new conversation. This one can only be read, and not by the agent. */
  over?: boolean;
  /** The shortest time of the organizations it is shared with. */
  partner_days?: number | null;
  /** What it is for. */
  purpose: string;
  /** For direct messages: who answers for the agents in it, and so reads it too (CHAT-17). */
  sponsors?: (SponsorHere)[];
  /** What is going on now. */
  topic: string;
} };
  /** What happened in a conversation since you last read it: who wrote, what was decided or became work, and the messages that matter most. Every item is an original message, and nothing is written by a model. */
  "chat.catch_up": { input: {
  conversation: string;
  /** Instead, everything written at this time or later. Milliseconds since 1970. */
  from?: number | null;
  /** The number of the last message you know. What you have read, if left out. */
  since?: number | null;
}; output: {
  by: (Writer)[];
  from_people: number;
  /** The messages that matter most, in the order they were written. */
  highlights: (Highlight)[];
  messages: number;
  /** Older messages that were not looked at, because there are too many. */
  not_looked_at: number;
  /** Objects that were linked, most often first. */
  objects: (string)[];
  since: number;
} };
  /** What was posted, edited, deleted or reacted to since you last looked. Ask again from the position you get, and nothing is missed or repeated, however long you were away. */
  "chat.changes": { input: {
  /** The position from the last answer, or 0 for everything. */
  after: number;
  conversation: string;
  /** About how many messages to get at once. 100 if left out, and at most. */
  limit?: number | null;
}; output: {
  about: About;
  /** Pass as `after` next time. */
  at: number;
  /** Messages with lower numbers than this are no longer kept. */
  first: number;
  /** Each message as it is now, once, in the order they last changed. */
  messages: (MessageShown)[];
  /** There is more now. Ask again at once. */
  more: boolean;
  /** For a thread, the message it is under. */
  root?: MessageShown | null;
} };
  /** A channel, who is in it, and how long its messages are kept. */
  "chat.channel": { input: {
  channel: string;
}; output: {
  bots_muted: boolean;
  can_manage: boolean;
  channel: Channel;
  /** Whether you are in it. */
  joined: boolean;
  /** What applies now, from this channel's setting and the organization's. */
  keep_days?: number | null;
  members: (ChannelMember)[];
  muted: boolean;
  name: string;
  /** The organizations it is shared with. Their members read everything here. */
  shared: (ShareOut)[];
  /** For a direct conversation: who answers for the agents in it, and reads it for that reason. */
  sponsors: (AnsweringFor)[];
  teams: (string)[];
  /** Pass as `expect` when changing the channel, to be refused if it changed in between. */
  version: number;
} };
  /** Channels you can see, by name, whether or not you are in them. */
  "chat.channels": { input: {
  after?: string | null;
  archived?: boolean;
}; output: {
  items: (Channel)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Takes up another organization's offer to share a channel, from the link they sent. Then choose who of this organization is in it. */
  "chat.connect_channel": { input: {
  /** SHA-256, in lower-case hexadecimal, of the secret in the link. */
  hash: string;
  /** The address of the organization that offers it, from the link. */
  host: string;
  /** Who of this organization is in it. */
  members?: (string)[];
  share: string;
}; output: {
  /** The address of the organization the channel belongs to. */
  host: string;
  id: string;
  /** Who of this organization is in it. */
  members: (Writer)[];
  /** Absent until the other organization answered. */
  now?: There | null;
  /** Where it opens, if you are in it. */
  path?: string | null;
  state: LinkState;
} };
  /** Creates a channel, with you managing it. Anyone in the organization can find and join it, unless it is private. */
  "chat.create_channel": { input: {
  members?: (string)[];
  name: string;
  /** Only for those invited. Not even owners of the organization see that it exists. */
  private?: boolean;
  /** What it is for. */
  purpose?: string;
  /** Everyone in these teams is in it, now and later. */
  teams?: (string)[];
}; output: {
  /** Nothing can be added while it is archived. */
  archived: boolean;
  /** For direct messages: whom it was opened for, with whoever opened it. */
  between?: (string)[];
  created_at: number;
  created_by: string;
  id: string;
  /** Messages go after this many days. The organization's own setting applies too, and the shorter of the two counts. */
  keep_days?: number | null;
  kind: ChannelKind;
  /** Empty for direct messages, which are called after who is in them. */
  name: string;
  /** An agent in it got another sponsor, so it goes on in a new conversation. This one can only be read, and not by the agent. */
  over?: boolean;
  /** The shortest time of the organizations it is shared with. */
  partner_days?: number | null;
  /** What it is for. */
  purpose: string;
  /** For direct messages: who answers for the agents in it, and so reads it too (CHAT-17). */
  sponsors?: (SponsorHere)[];
  /** What is going on now. */
  topic: string;
} };
  /** Deletes a message you wrote, or any message in a place you manage. Its text and files are gone for good, and a mark says that it was there. */
  "chat.delete": { input: {
  message: string;
}; output: Record<string, never> };
  /** Deletes a group. Messages that mentioned it stay as they are. */
  "chat.delete_group": { input: {
  handle: string;
}; output: Record<string, never> };
  /** Ends this organization's part in a channel that another one shares. Its members lose access to it. What they wrote stays there. */
  "chat.disconnect_channel": { input: {
  share: string;
}; output: Record<string, never> };
  /** Messages you began and have not sent. */
  "chat.drafts": { input: Record<string, never>; output: {
  drafts: (Draft)[];
} };
  /** Changes a message you wrote. It is marked as edited. An agent also uses this to move its progress on, which is not marked. */
  "chat.edit": { input: {
  message: string;
  progress?: MessageProgress | null;
  reaches?: number | null;
  /** Stays as it is, if left out. */
  text?: string | null;
}; output: {
  /** Members that the text mentions but who cannot read this conversation. They were not told. */
  cannot_read: (string)[];
  message: Message;
  /** Names in the text that several members have. Nobody was told. Write `@member:` and the identifier. */
  unclear: (string)[];
} };
  /** Changes a channel's name, purpose, topic, or how long its messages are kept. What you leave out stays as it is. Anyone who can write can set the topic. */
  "chat.edit_channel": { input: {
  channel: string;
  /** Remove messages after this many days. 0 to follow the organization's setting again. */
  keep_days?: number | null;
  name?: string | null;
  purpose?: string | null;
  topic?: string | null;
}; output: {
  /** Nothing can be added while it is archived. */
  archived: boolean;
  /** For direct messages: whom it was opened for, with whoever opened it. */
  between?: (string)[];
  created_at: number;
  created_by: string;
  id: string;
  /** Messages go after this many days. The organization's own setting applies too, and the shorter of the two counts. */
  keep_days?: number | null;
  kind: ChannelKind;
  /** Empty for direct messages, which are called after who is in them. */
  name: string;
  /** An agent in it got another sponsor, so it goes on in a new conversation. This one can only be read, and not by the agent. */
  over?: boolean;
  /** The shortest time of the organizations it is shared with. */
  partner_days?: number | null;
  /** What it is for. */
  purpose: string;
  /** For direct messages: who answers for the agents in it, and so reads it too (CHAT-17). */
  sponsors?: (SponsorHere)[];
  /** What is going on now. */
  topic: string;
} };
  /** The organization's own emoji. */
  "chat.emoji": { input: {
  after?: string | null;
}; output: {
  items: (Emoji)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Follows a thread or an object's discussion, so that new replies show as unread, or stops that. Taking part follows by itself. */
  "chat.follow": { input: {
  conversation: string;
  follow: boolean;
}; output: Record<string, never> };
  /** One message and the conversation it is in. */
  "chat.get": { input: {
  message: string;
}; output: {
  message: MessageShown;
  /** What the conversation is called, for you. */
  place_name: string;
} };
  /** Groups of members that can be mentioned under one name. */
  "chat.groups": { input: {
  after?: string | null;
}; output: {
  items: (Group)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Joins a public channel, so that you can write in it and see what is new. */
  "chat.join_channel": { input: {
  channel: string;
}; output: {
  /** Nothing can be added while it is archived. */
  archived: boolean;
  /** For direct messages: whom it was opened for, with whoever opened it. */
  between?: (string)[];
  created_at: number;
  created_by: string;
  id: string;
  /** Messages go after this many days. The organization's own setting applies too, and the shorter of the two counts. */
  keep_days?: number | null;
  kind: ChannelKind;
  /** Empty for direct messages, which are called after who is in them. */
  name: string;
  /** An agent in it got another sponsor, so it goes on in a new conversation. This one can only be read, and not by the agent. */
  over?: boolean;
  /** The shortest time of the organizations it is shared with. */
  partner_days?: number | null;
  /** What it is for. */
  purpose: string;
  /** For direct messages: who answers for the agents in it, and so reads it too (CHAT-17). */
  sponsors?: (SponsorHere)[];
  /** What is going on now. */
  topic: string;
} };
  /** Leaves a channel. You can join a public one again, but have to be invited to a private one. */
  "chat.leave_channel": { input: {
  channel: string;
}; output: Record<string, never> };
  /** Messages you can read that link to an object, show its discussion, or that it was made from, newest first. */
  "chat.linked": { input: {
  after?: string | null;
  /** Such as `ticket:k3f9`. */
  object: string;
}; output: {
  items: (MessageFound)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Creates a document from a message, or from its whole thread, for a team to go on writing in. The document links back, and the message links to it. What was written is copied, so everyone who can see the team can then read it. */
  "chat.make_document": { input: {
  message: string;
  team: string;
  /** The beginning of the message, if left out. */
  title?: string | null;
  /** Include the replies. */
  with_thread?: boolean;
}; output: {
  /** The person an agent wrote it for. */
  asked_by?: string | null;
  at: number;
  /** It was written by an agent, a workflow or a connected program, not by a person on screen. */
  automatic: boolean;
  /** What was made from it, such as a ticket. */
  became?: (string)[];
  by: string;
  /** The log position of its newest change, counting reactions and replies. */
  changed: number;
  channel?: string | null;
  /** The program that wrote it for them. It is shown as posted by that program (ACC-11). */
  client?: string | null;
  /** `channel:…`, `thread:…`, or the object it is about. */
  conversation: string;
  decision?: string | null;
  /** Who deleted it. Its text and files are gone. */
  deleted_by?: string | null;
  edited_at?: number | null;
  /** Identifiers of files. Read them with `files.get`. */
  files?: (string)[];
  id: string;
  /** Its place in the conversation, from 1. */
  n: number;
  /** Objects the text links to. */
  objects?: (string)[];
  /** Where the text came from, and whether agents may rely on it (ACC-14). */
  origin: Origin;
  /** The part of the object it is about, such as `pull:12#line-3`. Whoever owns the object keeps what that means. */
  part?: string | null;
  pinned?: boolean;
  place: Scope;
  progress?: MessageProgress | null;
  /** For a reply that was also sent to the channel: the message that repeats it there. */
  repeated_in?: string | null;
  /** This only repeats a reply from a thread, which has this identifier. */
  repeats?: string | null;
  /** How it got here, unless it was written in the web app: `mcp`, `api`, `cli`, or `run`. */
  route?: string | null;
  /** The run it came from. */
  run?: string | null;
  /** It is here because this object's discussion is followed here. Its thread is that discussion. */
  shows?: string | null;
  /** Markdown. `@ada` mentions, and `ticket:k3f9` links. */
  text: string;
  urgent?: boolean;
} };
  /** Creates a ticket from a message, or from its whole thread. The ticket links back, and the message shows how the ticket is doing. What was written is copied, so everyone who can see the team can then read it. */
  "chat.make_ticket": { input: {
  message: string;
  team: string;
  /** The beginning of the message, if left out. */
  title?: string | null;
  /** Include the replies. */
  with_thread?: boolean;
}; output: {
  /** The person an agent wrote it for. */
  asked_by?: string | null;
  at: number;
  /** It was written by an agent, a workflow or a connected program, not by a person on screen. */
  automatic: boolean;
  /** What was made from it, such as a ticket. */
  became?: (string)[];
  by: string;
  /** The log position of its newest change, counting reactions and replies. */
  changed: number;
  channel?: string | null;
  /** The program that wrote it for them. It is shown as posted by that program (ACC-11). */
  client?: string | null;
  /** `channel:…`, `thread:…`, or the object it is about. */
  conversation: string;
  decision?: string | null;
  /** Who deleted it. Its text and files are gone. */
  deleted_by?: string | null;
  edited_at?: number | null;
  /** Identifiers of files. Read them with `files.get`. */
  files?: (string)[];
  id: string;
  /** Its place in the conversation, from 1. */
  n: number;
  /** Objects the text links to. */
  objects?: (string)[];
  /** Where the text came from, and whether agents may rely on it (ACC-14). */
  origin: Origin;
  /** The part of the object it is about, such as `pull:12#line-3`. Whoever owns the object keeps what that means. */
  part?: string | null;
  pinned?: boolean;
  place: Scope;
  progress?: MessageProgress | null;
  /** For a reply that was also sent to the channel: the message that repeats it there. */
  repeated_in?: string | null;
  /** This only repeats a reply from a thread, which has this identifier. */
  repeats?: string | null;
  /** How it got here, unless it was written in the web app: `mcp`, `api`, `cli`, or `run`. */
  route?: string | null;
  /** The run it came from. */
  run?: string | null;
  /** It is here because this object's discussion is followed here. Its thread is that discussion. */
  shows?: string | null;
  /** Markdown. `@ada` mentions, and `ticket:k3f9` links. */
  text: string;
  urgent?: boolean;
} };
  /** Says that you have read a conversation up to a message. It never goes backwards, so several devices can say it in any order. */
  "chat.mark_read": { input: {
  conversation: string;
  /** The number of the message. The newest, if left out. */
  upto?: number | null;
}; output: Record<string, never> };
  /** Makes a message, and everything after it, unread for you again. */
  "chat.mark_unread": { input: {
  message: string;
}; output: Record<string, never> };
  /** Messages that mention you or were sent to you directly, newest first. Those held back while you are off are left out. */
  "chat.mentions": { input: {
  after?: string | null;
}; output: {
  items: (Alerted)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Chooses what you hear from a channel. Messages that mention you by name still reach you. */
  "chat.mute_channel": { input: {
  /** What agents, workflows and connected programs post. */
  bots_muted: boolean;
  channel: string;
  /** Everything. */
  muted: boolean;
}; output: Record<string, never> };
  /** Opens the direct conversation between you and up to 8 others, and creates it the first time. An agent's sponsor is always part of it. */
  "chat.open_direct": { input: {
  /** The others. Nobody, for notes to yourself. */
  members: (string)[];
}; output: {
  /** Nothing can be added while it is archived. */
  archived: boolean;
  /** For direct messages: whom it was opened for, with whoever opened it. */
  between?: (string)[];
  created_at: number;
  created_by: string;
  id: string;
  /** Messages go after this many days. The organization's own setting applies too, and the shorter of the two counts. */
  keep_days?: number | null;
  kind: ChannelKind;
  /** Empty for direct messages, which are called after who is in them. */
  name: string;
  /** An agent in it got another sponsor, so it goes on in a new conversation. This one can only be read, and not by the agent. */
  over?: boolean;
  /** The shortest time of the organizations it is shared with. */
  partner_days?: number | null;
  /** What it is for. */
  purpose: string;
  /** For direct messages: who answers for the agents in it, and so reads it too (CHAT-17). */
  sponsors?: (SponsorHere)[];
  /** What is going on now. */
  topic: string;
} };
  /** Your channels, direct messages and threads, with what you have not read. */
  "chat.overview": { input: Record<string, never>; output: {
  channels: (ChannelLine)[];
  direct: (ChannelLine)[];
  /** Mentions and direct messages you have not read, leaving out those held back while you are off. */
  mentions: number;
  /** Threads and discussions you follow that have replies you have not seen, newest first. */
  threads: (string)[];
} };
  /** Keeps a message at hand for everyone in the conversation, or stops that. */
  "chat.pin": { input: {
  message: string;
  pinned?: boolean;
}; output: Record<string, never> };
  /** The messages pinned in a conversation, newest first. */
  "chat.pinned": { input: {
  conversation: string;
}; output: {
  messages: (MessageShown)[];
} };
  /** Posts a message to a channel, a thread, or the discussion of an object. Markdown works, @name mentions someone, and ticket:k3f9 links to an object. */
  "chat.post": { input: {
  /** `channel:…`, `thread:…` with the identifier of the message to reply to, or an object such as `ticket:k3f9`. */
  conversation: string;
  /** Identifiers of files you uploaded. */
  files?: (string)[];
  /** For a reply: show it in the channel as well. */
  in_channel_too?: boolean;
  /** For a lengthy task: post one message, and change it with `chat.edit` as the task goes on. */
  progress?: MessageProgress | null;
  /** Needed to mention more than 20 people: how many you agree to reach. */
  reaches?: number | null;
  text?: string;
  /** Reaches people who are off or do not want to be disturbed, if they allow it. */
  urgent?: boolean;
}; output: {
  /** Members that the text mentions but who cannot read this conversation. They were not told. */
  cannot_read: (string)[];
  message: Message;
  /** Names in the text that several members have. Nobody was told. Write `@member:` and the identifier. */
  unclear: (string)[];
} };
  /** The current state of linked objects, and what can be done with each from here. */
  "chat.previews": { input: {
  /** Such as `ticket:k3f9`. At most 100. */
  objects: (string)[];
}; output: {
  /** One for each object asked for, in the same order. Nothing, where you do not have access or there is no such object. */
  cards: (Card | null)[];
} };
  /** Adds your reaction to a message, or takes it back. */
  "chat.react": { input: {
  /** An emoji, or one of the organization's own as `:shipit:`. */
  emoji: string;
  message: string;
  /** False to take it back. */
  on?: boolean;
}; output: Record<string, never> };
  /** Messages of a channel, a thread, or the discussion of an object, oldest first. Without a block you get the newest. */
  "chat.read": { input: {
  /** Which 50 messages: block 0 has numbers 1 to 50. The newest, if left out. */
  block?: number | null;
  /** `channel:…`, `thread:…` with the identifier of the message it is under, or an object such as `ticket:k3f9`. */
  conversation: string;
}; output: {
  about: About;
  block: number;
  /** Whether there are earlier ones that are still kept. */
  earlier: boolean;
  messages: (MessageShown)[];
  /** For a thread, the message it is under. */
  root?: MessageShown | null;
} };
  /** Removes one of the organization's own emoji. Where it was used, its name shows instead. */
  "chat.remove_emoji": { input: {
  name: string;
}; output: Record<string, never> };
  /** Takes a member or a team out of a channel. What they wrote stays. */
  "chat.remove_member": { input: {
  channel: string;
  who: Subject;
}; output: Record<string, never> };
  /** How many days messages are kept in each kind of channel. A channel can have a shorter time of its own. */
  "chat.retention": { input: Record<string, never>; output: {
  direct?: number | null;
  private?: number | null;
  public?: number | null;
} };
  /** Keeps what you are writing in a conversation, on all your devices. Nobody else sees it. */
  "chat.save_draft": { input: {
  conversation: string;
  /** Empty to throw the draft away. */
  text: string;
}; output: Record<string, never> };
  /** Creates a group of members to mention under one name, or changes who is in it. */
  "chat.save_group": { input: {
  /** What to write after the @: lower-case letters, digits and dashes. */
  handle: string;
  members: (string)[];
  name: string;
}; output: {
  created_by: string;
  /** What to write after the @. */
  handle: string;
  members: (string)[];
  name: string;
} };
  /** Sends a message at a time you choose. Whether you may write there is checked again then, and you are told if it could not be sent. */
  "chat.schedule": { input: {
  /** Milliseconds since 1970, up to a year from now. */
  at: number;
  conversation: string;
  files?: (string)[];
  text: string;
}; output: {
  /** Milliseconds since 1970. */
  at: number;
  conversation: string;
  files: (string)[];
  id: string;
  /** Why it could not be sent at that time. Schedule it again or cancel it. */
  refused?: string | null;
  text: string;
} };
  /** Your messages that wait for their time, and those that could not be sent. */
  "chat.scheduled": { input: Record<string, never>; output: {
  messages: (Later)[];
} };
  /** Messages you can read that have all of the words, newest first. Narrow it down by who wrote them, where, when, and what they have attached. */
  "chat.search": { input: {
  after?: string | null;
  /** The member who wrote it. */
  by?: string | null;
  /** The channel it is in, threads included. */
  channel?: string | null;
  /** Written at or after this time. Milliseconds since 1970. */
  from?: number | null;
  has?: Has | null;
  text?: string;
  /** Written before this time. */
  to?: number | null;
}; output: {
  items: (MessageFound)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Sets your working hours, do not disturb, and whose urgent messages reach you all the same. What is held back arrives when you are back. */
  "chat.set_quiet": { input: {
  /** Hold everything back until then. Milliseconds since 1970. */
  do_not_disturb_until?: number | null;
  /** When you work. Outside these hours, messages wait until you are back. Leave it out to be reached at any time. */
  hours?: WorkingHours | null;
  urgent_from?: UrgentFrom;
}; output: {
  /** Hold everything back until then. */
  do_not_disturb_until?: number | null;
  emoji?: string;
  hours?: WorkingHours | null;
  member: string;
  text?: string;
  /** When the status ends. Milliseconds since 1970. */
  until?: number | null;
  /** Whose urgent messages reach them all the same. */
  urgent_from?: UrgentFrom;
} };
  /** Sets how many days messages are kept in public channels, private channels and direct messages. Older ones are removed for good. Discussions of tickets, pull requests and runs are kept as long as those are. */
  "chat.set_retention": { input: {
  direct?: number | null;
  private?: number | null;
  public?: number | null;
}; output: {
  direct?: number | null;
  private?: number | null;
  public?: number | null;
} };
  /** Sets who of this organization is in a channel that another organization shares. Those left out lose access. */
  "chat.set_shared_members": { input: {
  /** All of them. */
  members: (string)[];
  share: string;
}; output: {
  /** The address of the organization the channel belongs to. */
  host: string;
  id: string;
  /** Who of this organization is in it. */
  members: (Writer)[];
  /** Absent until the other organization answered. */
  now?: There | null;
  /** Where it opens, if you are in it. */
  path?: string | null;
  state: LinkState;
} };
  /** Tells others what you are doing, until a time you choose. */
  "chat.set_status": { input: {
  emoji?: string;
  /** Empty to clear the status. */
  text?: string;
  /** When it ends. Milliseconds since 1970. */
  until?: number | null;
}; output: {
  /** Hold everything back until then. */
  do_not_disturb_until?: number | null;
  emoji?: string;
  hours?: WorkingHours | null;
  member: string;
  text?: string;
  /** When the status ends. Milliseconds since 1970. */
  until?: number | null;
  /** Whose urgent messages reach them all the same. */
  urgent_from?: UrgentFrom;
} };
  /** Offers a channel to another organization, through a link that works once. Its administrators choose who of their members joins. They see everything in the channel, also what was written before, and messages are kept for the shorter time of the two organizations. */
  "chat.share_channel": { input: {
  channel: string;
  /** SHA-256, in lower-case hexadecimal, of a random secret of at least 32 bytes that goes into the link. Plumbline never sees the secret. */
  hash: string;
}; output: {
  by: Writer;
  channel: string;
  id: string;
  /** How long messages are kept now. */
  keep_days?: number | null;
  /** Who of theirs is in the channel. */
  members: (Writer)[];
  name: string;
  /** The other organization's own setting. The shortest one counts. */
  their_days?: number | null;
  /** The address of the organization it is shared with. Absent while nobody took up the offer. */
  with?: string | null;
} };
  /** Channels that other organizations share with this one: those you are in, or all of them if you manage the organization. */
  "chat.shared": { input: Record<string, never>; output: (LinkOut)[] };
  /** Shows the discussion of a ticket, pull request or run as a thread in a channel. Replies in either place are the same messages. Only those with access to the object can read them. */
  "chat.show_discussion": { input: {
  channel: string;
  /** Such as `ticket:k3f9`. */
  object: string;
}; output: {
  /** The person an agent wrote it for. */
  asked_by?: string | null;
  at: number;
  /** It was written by an agent, a workflow or a connected program, not by a person on screen. */
  automatic: boolean;
  /** What was made from it, such as a ticket. */
  became?: (string)[];
  by: string;
  /** The log position of its newest change, counting reactions and replies. */
  changed: number;
  channel?: string | null;
  /** The program that wrote it for them. It is shown as posted by that program (ACC-11). */
  client?: string | null;
  /** `channel:…`, `thread:…`, or the object it is about. */
  conversation: string;
  decision?: string | null;
  /** Who deleted it. Its text and files are gone. */
  deleted_by?: string | null;
  edited_at?: number | null;
  /** Identifiers of files. Read them with `files.get`. */
  files?: (string)[];
  id: string;
  /** Its place in the conversation, from 1. */
  n: number;
  /** Objects the text links to. */
  objects?: (string)[];
  /** Where the text came from, and whether agents may rely on it (ACC-14). */
  origin: Origin;
  /** The part of the object it is about, such as `pull:12#line-3`. Whoever owns the object keeps what that means. */
  part?: string | null;
  pinned?: boolean;
  place: Scope;
  progress?: MessageProgress | null;
  /** For a reply that was also sent to the channel: the message that repeats it there. */
  repeated_in?: string | null;
  /** This only repeats a reply from a thread, which has this identifier. */
  repeats?: string | null;
  /** How it got here, unless it was written in the web app: `mcp`, `api`, `cli`, or `run`. */
  route?: string | null;
  /** The run it came from. */
  run?: string | null;
  /** It is here because this object's discussion is followed here. Its thread is that discussion. */
  shows?: string | null;
  /** Markdown. `@ada` mentions, and `ticket:k3f9` links. */
  text: string;
  urgent?: boolean;
} };
  /** Your own status, working hours, and do not disturb. */
  "chat.status": { input: Record<string, never>; output: {
  /** Hold everything back until then. */
  do_not_disturb_until?: number | null;
  emoji?: string;
  hours?: WorkingHours | null;
  member: string;
  text?: string;
  /** When the status ends. Milliseconds since 1970. */
  until?: number | null;
  /** Whose urgent messages reach them all the same. */
  urgent_from?: UrgentFrom;
} };
  /** Ends the sharing of a channel with another organization, or takes back the offer. Its members lose access at once. What they wrote stays. */
  "chat.stop_sharing": { input: {
  share: string;
}; output: Record<string, never> };
  /** Everything you have not read, in one place, by conversation. */
  "chat.unread": { input: {
  /** Only threads and discussions you follow. */
  threads_only?: boolean;
}; output: {
  conversations: (Unread)[];
} };
  /** Takes back a message that waits for its time. You get its text back. */
  "chat.unschedule": { input: {
  id: string;
}; output: {
  /** Milliseconds since 1970. */
  at: number;
  conversation: string;
  files: (string)[];
  id: string;
  /** Why it could not be sent at that time. Schedule it again or cancel it. */
  refused?: string | null;
  text: string;
} };
  /** Every check on one exact version of a repository, with all of its results. */
  "checks.list": { input: {
  commit: string;
  repo: string;
}; output: {
  checks: (Check)[];
} };
  /** For each line of a file, the commit that wrote it, also where the file has moved since. */
  "code.blame": { input: {
  /** A branch, a tag or a commit. The default branch if left out. */
  at?: string | null;
  /** From the top of the repository, such as `src/main.rs`. The top itself if left out. */
  path?: string;
  repo: string;
}; output: {
  commit: Oid;
  commits: Record<string, CommitView>;
  pieces: (Piece)[];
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
  /** One commit: its message, who wrote it, and which files it changed. */
  "code.commit": { input: {
  /** The commit, or enough of its first digits. A branch or tag also works. */
  commit: string;
  repo: string;
}; output: {
  author: Person;
  /** The rest of its message. */
  body: string;
  /** Branches that are exactly here now. */
  branches: (string)[];
  /** Against its first parent. */
  changes: Changes;
  /** Who put it where it is, if it was not the author. */
  committer?: Person | null;
  id: Oid;
  parents: (Oid)[];
  /** The first line of its message. */
  title: string;
} };
  /** The lines of one file that a commit changed, against its first parent. */
  "code.commit_diff": { input: {
  /** How many lines to show around each change. 3 if left out. */
  around?: number | null;
  /** The commit, or enough of its first digits. A branch or tag also works. */
  commit: string;
  /** Do not show lines where only spaces changed. */
  ignore_space?: boolean;
  /** Where the file is after the commit, or was if it is gone. */
  path: string;
  repo: string;
}; output: {
  /** Not all changed lines are here. */
  cut: boolean;
  moved_from?: string | null;
  /** Groups of lines that changed, each with some around it. Absent if the file is not text or too large. */
  parts?: ((Line)[])[] | null;
  path: string;
} };
  /** The commits that led to a branch, tag or commit, newest first. With a path, only those that changed it, and where the file was before if it has moved. */
  "code.commits": { input: {
  after?: string | null;
  /** A branch, a tag or a commit. The default branch if left out. */
  at?: string | null;
  /** Only commits that changed this file or folder. */
  path?: string;
  repo: string;
}; output: {
  /** The search stopped before the beginning of history, so older commits may be missing. */
  gave_up: boolean;
  items: (CommitView)[];
  /** The file came from another path in the last of these commits. Its history goes on there. */
  moved_from?: MovedFrom | null;
  next?: string | null;
} };
  /** What one branch, tag or commit has that another does not: commits, and the files that differ. */
  "code.compare": { input: {
  /** Compare the two as they are. Otherwise only what `to` added since they parted is shown, as in a pull request. */
  directly?: boolean;
  /** The older side: a branch, a tag or a commit. The default branch if left out. */
  from?: string | null;
  repo: string;
  /** The newer side. */
  to: string;
}; output: {
  /** How many commits only `to` has. Counted up to 10,000. */
  ahead: number;
  /** How many commits only `from` has. Counted up to 10,000. */
  behind: number;
  changes: Changes;
  /** Commits that only `to` has, newest first, up to 250. */
  commits: (CommitView)[];
  from: Oid;
  /** Where the two parted. Absent if they have nothing in common. */
  parted?: Oid | null;
  to: Oid;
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
  /** The lines of one file that differ between two branches, tags or commits. */
  "code.diff": { input: {
  /** How many lines to show around each change. 3 if left out. */
  around?: number | null;
  /** Compare the two as they are. Otherwise only what `to` added since they parted is shown, as in a pull request. */
  directly?: boolean;
  /** The older side: a branch, a tag or a commit. The default branch if left out. */
  from?: string | null;
  /** Do not show lines where only spaces changed. */
  ignore_space?: boolean;
  /** Where the file is in `to`, or was if it is gone. */
  path: string;
  repo: string;
  /** The newer side. */
  to: string;
}; output: {
  /** Not all changed lines are here. */
  cut: boolean;
  moved_from?: string | null;
  /** Groups of lines that changed, each with some around it. Absent if the file is not text or too large. */
  parts?: ((Line)[])[] | null;
  path: string;
} };
  /** One file at a branch, tag or commit, with its text. */
  "code.file": { input: {
  /** A branch, a tag or a commit. The default branch if left out. */
  at?: string | null;
  /** From the top of the repository, such as `src/main.rs`. The top itself if left out. */
  path?: string;
  repo: string;
}; output: {
  /** The commit this is from. Use it to come back to exactly this. */
  commit: Oid;
  /** The same for the same contents, wherever they are. */
  id: Oid;
  /** What a browser would call it, such as `image/png`. */
  media: string;
  path: string;
  /** In bytes. */
  size: number;
  /** Absent if it is not text or too large to show. It can be downloaded either way. */
  text?: string | null;
  what: What;
} };
  /** The paths of all files under a folder at a branch, tag or commit. */
  "code.files": { input: {
  /** A branch, a tag or a commit. The default branch if left out. */
  at?: string | null;
  /** From the top of the repository, such as `src/main.rs`. The top itself if left out. */
  path?: string;
  repo: string;
}; output: {
  commit: Oid;
  /** There are more files than this. */
  more: boolean;
  paths: (string)[];
} };
  /** Branches and tags whose names contain some text, up to 50 of each. */
  "code.find_version": { input: {
  repo: string;
  /** Part of the name. */
  text?: string;
}; output: {
  branches: (string)[];
  tags: (string)[];
} };
  /** What is in a folder at a branch, tag or commit, and which commit last changed each thing. */
  "code.folder": { input: {
  /** A branch, a tag or a commit. The default branch if left out. */
  at?: string | null;
  /** From the top of the repository, such as `src/main.rs`. The top itself if left out. */
  path?: string;
  repo: string;
}; output: {
  /** The commit this is from. Use it to come back to exactly this. */
  commit: Oid;
  /** The commits that `changed` names. */
  commits: Record<string, CommitView>;
  /** Folders first, then by name. */
  items: (Item)[];
  /** The path of the file that introduces this folder, if it has one. */
  readme?: string | null;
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
  /** One cycle of a team, and how much is planned and finished in it. Use tickets.list with the cycle in the filter for its tickets. */
  "cycles.get": { input: {
  cycle: string;
}; output: {
  /** How much fits, in estimates, or in tickets where they have none. */
  capacity?: number | null;
  /** The last day. */
  end: string;
  ended?: Ended | null;
  finished: number;
  finished_work: number;
  /** Such as `core-12`. */
  id: string;
  is_current: boolean;
  number: number;
  /** The work in it, in estimates, where a ticket without one counts as 1. */
  planned: number;
  /** The first day, `YYYY-MM-DD`. */
  start: string;
  team: string;
  /** Tickets in it, without cancelled ones and duplicates. */
  tickets: number;
} };
  /** The cycles of a team, latest first: the ones to come, the current one, and those before it, with how much is planned and finished in each. */
  "cycles.list": { input: {
  team: string;
}; output: (CycleStanding)[] };
  /** Chooses an option of an open decision. Only the first answer counts, and it cannot be changed. */
  "decisions.answer": { input: {
  /** Why, for whoever reads it later. */
  comment?: string;
  decision: string;
  /** Counted from 0. */
  option: number;
}; output: {
  /** What the answer affects: a ticket, a pull request, a run. */
  about: (string)[];
  /** Who should answer. With nobody named, anyone with write access. */
  ask: (string)[];
  asked_at: number;
  asked_by: string;
  /** The option that was chosen, or taken when nobody answered. */
  chosen?: number | null;
  closed_at?: number | null;
  closed_by?: string | null;
  comment?: string;
  conversation: string;
  deadline?: number | null;
  id: string;
  /** An earlier decision that this one replaces. */
  instead_of?: string | null;
  message: string;
  /** Only a person can answer it, with their own sign-in. */
  needs_person: boolean;
  on_silence: Silence;
  options: (PollChoice)[];
  place: Scope;
  question: string;
  /** The option that whoever asks would take, counted from 0. */
  recommended?: number | null;
  /** The run and step that wait for it. */
  run?: string | null;
  state: Outcome;
  step?: string | null;
  /** Whom it waits on although anyone who can write may answer. */
  told?: (string)[];
} };
  /** Asks a question with options where people talk. Say what happens for each option, which you recommend, and what happens if nobody answers in time. */
  "decisions.ask": { input: {
  /** What the answer affects, such as `ticket:k3f9`. */
  about?: (string)[];
  /** Members who should answer. With nobody named, anyone with write access can. */
  ask?: (string)[];
  /** Where to ask: `channel:…`, `thread:…`, or the object it is about, such as `ticket:k3f9`. */
  conversation: string;
  /** Milliseconds since 1970. */
  deadline?: number | null;
  /** Ask in reply to this message, which then links to the decision. */
  from_message?: string | null;
  /** An earlier decision that this one replaces. */
  instead_of?: string | null;
  /** Only a person can answer, with their own sign-in. */
  needs_person?: boolean;
  /** What happens when nobody answers in time. */
  on_silence?: Silence;
  /** 2 to 9 options. */
  options: (PollChoice)[];
  question: string;
  /** The option you would take, counted from 0. */
  recommended?: number | null;
}; output: {
  /** What the answer affects: a ticket, a pull request, a run. */
  about: (string)[];
  /** Who should answer. With nobody named, anyone with write access. */
  ask: (string)[];
  asked_at: number;
  asked_by: string;
  /** The option that was chosen, or taken when nobody answered. */
  chosen?: number | null;
  closed_at?: number | null;
  closed_by?: string | null;
  comment?: string;
  conversation: string;
  deadline?: number | null;
  id: string;
  /** An earlier decision that this one replaces. */
  instead_of?: string | null;
  message: string;
  /** Only a person can answer it, with their own sign-in. */
  needs_person: boolean;
  on_silence: Silence;
  options: (PollChoice)[];
  place: Scope;
  question: string;
  /** The option that whoever asks would take, counted from 0. */
  recommended?: number | null;
  /** The run and step that wait for it. */
  run?: string | null;
  state: Outcome;
  step?: string | null;
  /** Whom it waits on although anyone who can write may answer. */
  told?: (string)[];
} };
  /** A decision, its options, and how it ended. */
  "decisions.get": { input: {
  decision: string;
}; output: {
  asked_by: Writer;
  /** Whether you can answer it now. */
  can_answer: boolean;
  closed_by?: Writer | null;
  decision: Decision;
} };
  /** Decisions you can see, newest first: those still open, those waiting on you, or those about an object. */
  "decisions.list": { input: {
  /** Only those that affect this object, such as `ticket:k3f9`, open or not. */
  about?: string | null;
  after?: string | null;
  /** Those that are over, instead of those still open. */
  closed?: boolean;
  /** Only those that name you. */
  mine?: boolean;
  /** Only those with all of these words in the question, an option or the comment. */
  text?: string | null;
}; output: {
  items: (DecisionOut)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Closes a decision you asked for that is no longer needed. */
  "decisions.withdraw": { input: {
  decision: string;
}; output: {
  /** What the answer affects: a ticket, a pull request, a run. */
  about: (string)[];
  /** Who should answer. With nobody named, anyone with write access. */
  ask: (string)[];
  asked_at: number;
  asked_by: string;
  /** The option that was chosen, or taken when nobody answered. */
  chosen?: number | null;
  closed_at?: number | null;
  closed_by?: string | null;
  comment?: string;
  conversation: string;
  deadline?: number | null;
  id: string;
  /** An earlier decision that this one replaces. */
  instead_of?: string | null;
  message: string;
  /** Only a person can answer it, with their own sign-in. */
  needs_person: boolean;
  on_silence: Silence;
  options: (PollChoice)[];
  place: Scope;
  question: string;
  /** The option that whoever asks would take, counted from 0. */
  recommended?: number | null;
  /** The run and step that wait for it. */
  run?: string | null;
  state: Outcome;
  step?: string | null;
  /** Whom it waits on although anyone who can write may answer. */
  told?: (string)[];
} };
  /** Takes a document out of the lists, or brings it back. Nobody can write in it meanwhile, and links to it still work. */
  "documents.archive": { input: {
  /** `false` brings it back. */
  archived: boolean;
  document: string;
}; output: Record<string, never> };
  /** Comments on a passage of a document, or on all of it if you give no passage. Everyone who can read the document can comment. */
  "documents.comment": { input: {
  document: string;
  /** In characters from the start. */
  from?: number | null;
  /** The passage exactly as it is in the text. Leave the rest out if you give this. */
  quote?: string | null;
  text: string;
  to?: number | null;
  /** The version of the text that `from` and `to` are counted in. */
  version?: number | null;
}; output: {
  at: number;
  by: Author;
  document: string;
  id: string;
  origin: Origin;
  place: Scope;
  /** The words it was made on, as they were then. Nothing if it is on the whole document. */
  quote?: string | null;
  replies: (DocReply)[];
  resolved?: Settled | null;
  text: string;
} };
  /** What was written and what was taken out between two versions of a document. */
  "documents.compare": { input: {
  document: string;
  from: number;
  /** The text as it is now, if left out. */
  to?: number | null;
}; output: (Stretch)[] };
  /** Creates a document for a team or a project, such as a specification. Everyone who can write there can write in it, at the same time. */
  "documents.create": { input: {
  project?: string | null;
  /** The team it belongs to. Leave it out if you give a project. */
  team?: string | null;
  /** Markdown. */
  text?: string;
  title: string;
}; output: {
  /** Since when it is put away. */
  archived_at?: number | null;
  changed_at: number;
  changed_by: Author;
  created_at: number;
  created_by: Author;
  id: string;
  marks: (Marked)[];
  origin: Origin;
  /** The team or project it belongs to, such as `team:core`. Its readers can read it. */
  place: Scope;
  /** Markdown. A reference such as `#k3f9a`, `pull:12` or `@name` is shown as a link with its current title and state. */
  text: string;
  title: string;
  /** How many edits its text has had. */
  version: number;
} };
  /** Changes the title, or replaces passages you quote. Works while others write in it: only what you quote is changed, and comments stay on their words. */
  "documents.edit": { input: {
  /** Goes at the end, as a paragraph of its own. */
  append?: string | null;
  document?: string;
  /** Carried out one after another. */
  replace?: (Replace)[];
  /** All of the text anew. Prefer `replace`, which leaves alone what others write. */
  text?: string | null;
  title?: string | null;
}; output: {
  /** Since when it is put away. */
  archived_at?: number | null;
  changed_at: number;
  changed_by: Author;
  created_at: number;
  created_by: Author;
  id: string;
  marks: (Marked)[];
  origin: Origin;
  /** The team or project it belongs to, such as `team:core`. Its readers can read it. */
  place: Scope;
  /** Markdown. A reference such as `#k3f9a`, `pull:12` or `@name` is shown as a link with its current title and state. */
  text: string;
  title: string;
  /** How many edits its text has had. */
  version: number;
} };
  /** The text of a document, its comments, and whether you can write in it. */
  "documents.get": { input: {
  document: string;
}; output: {
  can_write: boolean;
  /** Oldest first. */
  comments: (DocComment)[];
  document: Doc;
  /** The place it belongs to, by name. */
  place_name: string;
} };
  /** Who wrote in a document and when, latest first. Edits by one person without a long pause are one entry. */
  "documents.history": { input: {
  /** Go on from here, with `next` of the answer before. */
  before?: number | null;
  document: string;
}; output: {
  /** There is more before this version. */
  next?: number | null;
  sittings: (Sitting)[];
} };
  /** Documents you can read, the one changed last first: all of them, or those of a team, of a project, or that mention an object. */
  "documents.list": { input: {
  /** Only those whose text refers to this, such as `ticket:k3f9a` or `pull:12`. */
  about?: string | null;
  after?: string | null;
  /** Those that are put away, instead. */
  archived?: boolean;
  project?: string | null;
  team?: string | null;
}; output: {
  items: (DocBrief)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Creates a ticket from a passage of a document. The passage becomes its description, and the document gets a link to the ticket behind it. */
  "documents.make_ticket": { input: {
  document: string;
  /** In characters from the start. */
  from?: number | null;
  /** The passage exactly as it is in the text. Leave the rest out if you give this. */
  quote?: string | null;
  /** The team of the document or the one that leads its project, if left out. */
  team?: string | null;
  /** The first line of the passage, if left out. */
  title?: string | null;
  to?: number | null;
  /** The version of the text that `from` and `to` are counted in. */
  version?: number | null;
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
  created_by: Author;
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
  /** Answers a comment on a document. If it was settled, it is open again. */
  "documents.reply": { input: {
  comment: string;
  text: string;
}; output: {
  at: number;
  by: Author;
  document: string;
  id: string;
  origin: Origin;
  place: Scope;
  /** The words it was made on, as they were then. Nothing if it is on the whole document. */
  quote?: string | null;
  replies: (DocReply)[];
  resolved?: Settled | null;
  text: string;
} };
  /** Puts a comment aside once it is dealt with, or opens it again. Whoever wrote it and everyone who can write in the document can do this. */
  "documents.resolve": { input: {
  comment: string;
  /** `false` opens it again. */
  resolved: boolean;
}; output: {
  at: number;
  by: Author;
  document: string;
  id: string;
  origin: Origin;
  place: Scope;
  /** The words it was made on, as they were then. Nothing if it is on the whole document. */
  quote?: string | null;
  replies: (DocReply)[];
  resolved?: Settled | null;
  text: string;
} };
  /** Makes the text of a document what it was at an earlier version. This is a new edit, so nothing is lost, and it can be taken back the same way. */
  "documents.restore": { input: {
  document: string;
  version: number;
}; output: {
  /** Since when it is put away. */
  archived_at?: number | null;
  changed_at: number;
  changed_by: Author;
  created_at: number;
  created_by: Author;
  id: string;
  marks: (Marked)[];
  origin: Origin;
  /** The team or project it belongs to, such as `team:core`. Its readers can read it. */
  place: Scope;
  /** Markdown. A reference such as `#k3f9a`, `pull:12` or `@name` is shown as a link with its current title and state. */
  text: string;
  title: string;
  /** How many edits its text has had. */
  version: number;
} };
  /** The edits of a document's text after a version, in order, to bring a copy up to date. */
  "documents.since": { input: {
  document: string;
  version: number;
}; output: {
  /** At most 200. Ask again from the last one if there are more. */
  edits: (DocEdit)[];
  /** The version the text has now. */
  version: number;
} };
  /** Carries out an edit made to a certain version of the text, as an editor does while someone types. If the text has changed since, take in the edits from documents.since first. To change a passage you can quote, use documents.edit. */
  "documents.type": { input: {
  document: string;
  /** In order, without overlap, at most 1,000. */
  puts: (Put)[];
  /** The version of the text that the places are counted in. */
  version: number;
}; output: {
  /** The version the text has now. */
  version: number;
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
  /** Creates a larger goal that several projects serve. */
  "initiatives.create": { input: {
  goal?: string;
  name: string;
  /** `YYYY-MM-DD`. */
  target?: string | null;
  /** Teams that can change it. The first one leads. */
  teams: (string)[];
}; output: {
  created_at: number;
  goal: string;
  id: string;
  name: string;
  origin: Origin;
  over: boolean;
  owner: string;
  target?: string | null;
} };
  /** Changes what you give and leaves the rest. */
  "initiatives.edit": { input: {
  goal?: string | null;
  initiative: string;
  name?: string | null;
  /** It is reached or given up. */
  over?: boolean | null;
  /** `YYYY-MM-DD`, or empty for none. */
  target?: string | null;
}; output: {
  created_at: number;
  goal: string;
  id: string;
  name: string;
  origin: Origin;
  over: boolean;
  owner: string;
  target?: string | null;
} };
  /** A larger goal, every project that serves it, and how far they have come. */
  "initiatives.get": { input: {
  initiative: string;
}; output: {
  /** Absent for projects that serve no larger goal. */
  initiative?: Initiative | null;
  /** The average of its projects, by how many tickets they have. */
  percent: number;
  projects: (ProjectBrief)[];
  version: number;
} };
  /** Every larger goal and its projects, with their dates, what each has to wait for, and when each is likely to be done. */
  "initiatives.roadmap": { input: {
  /** Also goals that were reached or given up, and projects that are over. */
  over?: boolean;
}; output: (Lane)[] };
  /** How a team's work went: pace, time in each state, age of open work, work by people and by agents, reopened work, and how a plan changed. Every number comes with the tickets it counts. */
  "insights.team": { input: {
  /** The same for a cycle. */
  cycle?: string | null;
  /** Only tickets that are in this project now, and how its plan changed. */
  project?: string | null;
  team: string;
  /** 1 to 52. 12 if left out. */
  weeks?: number | null;
}; output: {
  ages: (Age)[];
  /** What came into the plan and what left it. Only for a project or cycle. */
  scope?: ScopeChange | null;
  stays: (Stay)[];
  /** The oldest first. */
  weeks: (Week)[];
} };
  /** Adds something to what you sent through a public form. Needs only the code from when you sent it. */
  "intake.add": { input: {
  code: string;
  text: string;
}; output: Record<string, never> };
  /** What a team's public form says. Anyone can read it, without signing in. */
  "intake.form": { input: {
  team: string;
}; output: {
  introduction: string;
  name: string;
  team: string;
} };
  /** Takes in one email for a team, for whoever runs the mail server. A new one becomes a ticket in triage. An answer to an update is added to its ticket. */
  "intake.receive_mail": { input: {
  /** Whom it is from, as checked by the mail server. */
  from: string;
  subject: string;
  team: string;
  text: string;
  /** The address it was sent to, which is the one in the team's settings. */
  to: string;
}; output: Record<string, never> };
  /** How something you sent through a public form stands, and what the team said about it. Needs only the code from when you sent it. */
  "intake.status": { input: {
  code: string;
}; output: {
  progress: Progress;
  said: (Told)[];
  sent_at: number;
  team: string;
  title: string;
} };
  /** Sends something to a team through its public form, without signing in. It lands in triage. Keep the code to see later how it stands. */
  "intake.submit": { input: {
  /** SHA-256, in hexadecimal, of a random code that you keep. */
  code_hash: string;
  /** Where to send updates, if you want them by email. Only the team sees it. */
  email?: string | null;
  team: string;
  text?: string;
  title: string;
}; output: Record<string, never> };
  /** Writes to whoever sent a ticket from outside. They see it with their link, and get it by email if they left an address. */
  "intake.tell": { input: {
  text: string;
  ticket: string;
}; output: Record<string, never> };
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
  /** For the runner program: the cache to start a step from, and whether it is exactly the one asked for. */
  "machines.cache": { input: {
  attempt: StepAttempt;
  /** The key its hash was given for. */
  key: string;
  machine: string;
  name: string;
  /** The key of the cache it would like. `key` is the machine's own. */
  wanted: string;
}; output: {
  /** Not made again if so. */
  exact: boolean;
  /** To download with the machine's key. */
  file?: string | null;
} };
  /** For the runner program: says how a step went. Only the current holder's answer counts. */
  "machines.finish": { input: {
  attempt: StepAttempt;
  /** It failed because the command said so, after it ran to its end. */
  by_command?: boolean;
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
  /** For the runner program: adds to the log of a step it holds, in whole lines. */
  "machines.say": { input: {
  attempt: StepAttempt;
  /** The key its hash was given for. */
  key: string;
  machine: string;
  /** How many parts came before this one. A part that is already there is not added again. */
  part: number;
  /** Ends with a line break, unless it is the last. At most 512 KB. */
  text: string;
}; output: {
  /** How many parts there are now. */
  parts: number;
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
  /** SHA-256, in lower-case hexadecimal, of a new random token. With it the step can fetch code and use Plumbline as its run, until it ends. */
  token_hash?: string | null;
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
  /** Says that a fact that came from outside can be relied on. Until a person does this, trusted runs do not get it. */
  "memory.accept": { input: {
  fact: string;
}; output: Record<string, never> };
  /** Says that a saved fact still holds, which makes it current again. */
  "memory.confirm": { input: {
  fact: string;
}; output: {
  at: number;
  by: Author;
  /** The places it was learned from, besides the one it is about. Only those who can read all of them see it, checked each time. */
  came_from?: (Scope)[];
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
  /** Places the correction was learned from. They are added to those it came from before, because what it said before stays with it. */
  came_from?: (Scope)[];
  fact: string;
  source?: string | null;
  text: string;
}; output: {
  at: number;
  by: Author;
  /** The places it was learned from, besides the one it is about. Only those who can read all of them see it, checked each time. */
  came_from?: (Scope)[];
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
  by: Author;
  /** The places it was learned from, besides the one it is about. Only those who can read all of them see it, checked each time. */
  came_from?: (Scope)[];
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
  by: Author;
  /** The places it was learned from, besides the one it is about. Only those who can read all of them see it, checked each time. */
  came_from?: (Scope)[];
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
  /** Every other place you learned it from, such as `team:…`, `repo:…` or `channel:…`. Only those who can read all of them will see it. */
  came_from?: (Scope)[];
  /** `team:…` or `repo:…`. */
  place: Scope;
  /** Where you learned it, such as `ticket:k3f9`. The run is noted by itself. */
  source?: string | null;
  text: string;
}; output: {
  at: number;
  by: Author;
  /** The places it was learned from, besides the one it is about. Only those who can read all of them see it, checked each time. */
  came_from?: (Scope)[];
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
  /** Creates a project for one or more teams, with a goal and, if you like, dates, milestones, and projects that come first. */
  "projects.create": { input: {
  /** All the projects that have to be done before this one can be. */
  after?: (string)[] | null;
  goal?: string | null;
  initiative?: string | null;
  /** The person who leads it. */
  lead?: string | null;
  /** All of its milestones. Those with a known identifier keep their tickets. */
  milestones?: (Milestone)[] | null;
  name: string;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  state?: ProjectState | null;
  /** `YYYY-MM-DD`. */
  target?: string | null;
  /** The team that leads it first, then others that work on it. */
  teams: (string)[];
}; output: {
  /** Projects that have to be done before this one can be. */
  after: (string)[];
  changed_at: number;
  created_at: number;
  created_by: Author;
  ended_at?: number | null;
  /** What should be true when it is done. */
  goal: string;
  /** From the latest update. */
  health?: Health | null;
  id: string;
  /** The larger goal it serves. */
  initiative?: string | null;
  lead?: string | null;
  milestones: (Milestone)[];
  name: string;
  origin: Origin;
  start?: string | null;
  state: ProjectState;
  target?: string | null;
  /** The teams that work on it, the one that leads it first. */
  teams: (string)[];
} };
  /** Changes what you give and leaves the rest. Tickets in a milestone that you leave out stay in the project. */
  "projects.edit": { input: {
  /** All the projects that have to be done before this one can be. */
  after?: (string)[] | null;
  /** Fields to empty: `lead`, `start`, `target`, `initiative`. */
  clear?: (string)[];
  goal?: string | null;
  initiative?: string | null;
  /** The person who leads it. */
  lead?: string | null;
  /** All of its milestones. Those with a known identifier keep their tickets. */
  milestones?: (Milestone)[] | null;
  name?: string | null;
  project: string;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  state?: ProjectState | null;
  /** `YYYY-MM-DD`. */
  target?: string | null;
  /** All of its teams, the one that leads it first. */
  teams?: (string)[] | null;
}; output: {
  /** Projects that have to be done before this one can be. */
  after: (string)[];
  changed_at: number;
  created_at: number;
  created_by: Author;
  ended_at?: number | null;
  /** What should be true when it is done. */
  goal: string;
  /** From the latest update. */
  health?: Health | null;
  id: string;
  /** The larger goal it serves. */
  initiative?: string | null;
  lead?: string | null;
  milestones: (Milestone)[];
  name: string;
  origin: Origin;
  start?: string | null;
  state: ProjectState;
  target?: string | null;
  /** The teams that work on it, the one that leads it first. */
  teams: (string)[];
} };
  /** A project with its goal, how far it has come by merged changes and supported criteria, when it is likely to be done, what is most likely to delay it, and the latest updates. */
  "projects.get": { input: {
  project: string;
}; output: {
  /** What is most likely to delay it, first. */
  delays: (LikelyDelay)[];
  /** Absent where too little has been finished to say. */
  forecast?: Forecast | null;
  /** It is likely to be later than its target date. */
  likely_late: boolean;
  milestones: (MilestoneStanding)[];
  progress: HowFar;
  project: Project;
  /** Its text came from outside, and nobody here has accepted it. */
  untrusted: boolean;
  /** The latest first. */
  updates: (ProjectReport)[];
  version: number;
} };
  /** Projects you can see, by name, with how far each has come and when it is likely to be done. Those still going, unless you ask for the others. */
  "projects.list": { input: {
  after?: string | null;
  /** Done and cancelled ones, instead. */
  over?: boolean;
  /** Only those this team works on. */
  team?: string | null;
}; output: {
  items: (ProjectBrief)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Says how a project is going, for everyone who follows it. */
  "projects.post_update": { input: {
  health: Health;
  project: string;
  text: string;
}; output: {
  at: number;
  by: Author;
  health: Health;
  origin: Origin;
  project: string;
  seq: number;
  text: string;
} };
  /** Every ticket in a project that you can see, also closed ones. */
  "projects.tickets": { input: {
  project: string;
}; output: (Brief)[] };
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
  asked_by: Author;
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
  written_by?: Author | null;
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
  asked_by: Author;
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
  written_by?: Author | null;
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
  asked_by: Author;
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
  written_by?: Author | null;
} };
  /** Connects a service whose models agents think with, using your organization's own key, or changes one. The key is sealed and nobody can read it back. The provider receives what agents that use it read and write, and nothing else. */
  "providers.connect": { input: {
  /** Where it is reached, such as `https://models.example.com/v1`. The Claude API's own if left out. */
  address?: string | null;
  /** For the Claude API, an API key from the Claude Console. Leave out to keep the one there is, or if your service asks for none. */
  key?: string | null;
  /** `anthropic` for the Claude API, or `compatible` for a service that speaks the chat completions protocol, such as a model of your own. */
  kind: ProviderKind;
  /** The models agents can use. Known already for the Claude API. */
  models?: (Model)[] | null;
  name?: string | null;
  /** To change one that is connected. A new one if left out. */
  provider?: string | null;
}; output: {
  /** Where it is reached. */
  address: string;
  connected_by: string;
  has_key: boolean;
  id: string;
  kind: ProviderKind;
  models: (Model)[];
  name: string;
  /** The position in the log at which it was connected. Earlier ones are preferred. */
  since: number;
  /** The last thing that went wrong with it, in words, until it answers again. */
  trouble?: string | null;
} };
  /** Removes a provider and its key. Agents that use its models go on with their fallback, or stop and say what is missing. */
  "providers.disconnect": { input: {
  provider: string;
}; output: {
  /** Where it is reached. */
  address: string;
  connected_by: string;
  has_key: boolean;
  id: string;
  kind: ProviderKind;
  models: (Model)[];
  name: string;
  /** The position in the log at which it was connected. Earlier ones are preferred. */
  since: number;
  /** The last thing that went wrong with it, in words, until it answers again. */
  trouble?: string | null;
} };
  /** The services whose models agents think with: which models each has, what they cost, and whether it answers. Each receives what the agents that use it read and write. Never their keys. */
  "providers.list": { input: Record<string, never>; output: {
  items: (ModelProvider)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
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
  commits: (Brought)[];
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
  /** Puts a pull request in line to merge, once nothing else is missing. It is tested exactly as it will land, together with everything ahead of it. */
  "queue.add": { input: {
  /** Merge without the approvals or evidence that are missing, for this reason. Only people whom the branch's rules name can do this. It is tested all the same. */
  bypass?: string | null;
  /** The last commit you looked at. Refused if there are newer ones. */
  head: Oid;
  pull: number;
  /** Also queue the pull requests that this one builds on. All of them land in one move, or none. */
  stack?: boolean;
}; output: {
  entry: QueueEntry;
  /** When it should merge, in milliseconds since 1970, if everything passes and tests take as long as they usually do. Absent while nobody can tell. */
  expected?: number | null;
  /** How many times it had to leave before because a check failed or took too long, with the same contents of its own. */
  failed_before: number;
  /** After how many times it is refused until its contents change. */
  limit?: number | null;
  /** Tests that failed before and kept it out because they were not tried again, by name, the first 20. They have to pass, or `queue.let_cases_go` accepts that they are gone. */
  lost: (string)[];
  /** Its place in line, from 1. Absent once it is out. */
  place?: number | null;
  pulls: (QueuePull)[];
  /** Every test it was in, oldest first, and those that looked for the cause of its failure. */
  tests: (QueueTestShown)[];
  /** Why it cannot be queued again with these contents, if it cannot. `queue.allow_try` lets it. */
  too_often?: string | null;
  /** Why it is where it is. */
  why: string;
} };
  /** Lets a pull request into the merge queue once more although it failed too often with the same contents, for example because the machines that run checks had failed. If that try fails too, it is refused again. */
  "queue.allow_try": { input: {
  pull: number;
  /** Kept on record. */
  reason: string;
}; output: {
  /** The commit it can be queued at. */
  head: Oid;
  pull: number;
} };
  /** One entry of a merge queue: where it stands and why, every test it was in, and everything that happened to it. */
  "queue.entry": { input: {
  /** The entry, by identifier. */
  entry?: string | null;
  /** Or the latest entry of this pull request. */
  pull?: number | null;
}; output: {
  entry: QueueEntry;
  /** When it should merge, in milliseconds since 1970, if everything passes and tests take as long as they usually do. Absent while nobody can tell. */
  expected?: number | null;
  /** How many times it had to leave before because a check failed or took too long, with the same contents of its own. */
  failed_before: number;
  /** After how many times it is refused until its contents change. */
  limit?: number | null;
  /** Tests that failed before and kept it out because they were not tried again, by name, the first 20. They have to pass, or `queue.let_cases_go` accepts that they are gone. */
  lost: (string)[];
  /** Its place in line, from 1. Absent once it is out. */
  place?: number | null;
  pulls: (QueuePull)[];
  /** Every test it was in, oldest first, and those that looked for the cause of its failure. */
  tests: (QueueTestShown)[];
  /** Why it cannot be queued again with these contents, if it cannot. `queue.allow_try` lets it. */
  too_often?: string | null;
  /** Why it is where it is. */
  why: string;
} };
  /** Merges nothing through the queue until a time you set. Testing goes on, so whatever passed merges when the freeze ends. */
  "queue.freeze": { input: {
  branch?: string | null;
  /** Everyone who has something in line sees this. */
  reason: string;
  repo: string;
  /** Milliseconds since 1970, at most 90 days from now. */
  until: number;
}; output: {
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  branch: string;
  /** The checks that have to pass. */
  checks: (string)[];
  /** Everyone in line, the first to merge first. */
  entries: (QueueRow)[];
  frozen?: QueueHalt | null;
  paused?: QueueHalt | null;
  /** The latest that merged or left. */
  recent: (QueueRow)[];
  repo: string;
  repo_name: string;
  /** The branch changes only through the queue. */
  required: boolean;
  settings: QueueSettings;
  /** What is being tested, in the same order. */
  tests: (QueueTestShown)[];
  /** How long a test usually takes, in milliseconds. */
  usual?: number | null;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** The merge queue of a branch: who is in line and why, what is being tested on top of what, when each should merge, and what happened last. */
  "queue.get": { input: {
  /** The default branch if left out. */
  branch?: string | null;
  /** The repository, by name or identifier. */
  repo: string;
}; output: {
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  branch: string;
  /** The checks that have to pass. */
  checks: (string)[];
  /** Everyone in line, the first to merge first. */
  entries: (QueueRow)[];
  frozen?: QueueHalt | null;
  paused?: QueueHalt | null;
  /** The latest that merged or left. */
  recent: (QueueRow)[];
  repo: string;
  repo_name: string;
  /** The branch changes only through the queue. */
  required: boolean;
  settings: QueueSettings;
  /** What is being tested, in the same order. */
  tests: (QueueTestShown)[];
  /** How long a test usually takes, in milliseconds. */
  usual?: number | null;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** What merged through a queue and what left it, newest first, with the reasons. */
  "queue.history": { input: {
  after?: string | null;
  branch?: string | null;
  repo: string;
}; output: {
  items: (QueueRow)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Accepts that tests which failed before for a pull request can no longer be tried, for example because they were removed on purpose. The pull request can then be queued without them. If one of them fails again later, it has to pass again. */
  "queue.let_cases_go": { input: {
  pull: number;
  /** Kept on record. */
  reason: string;
}; output: {
  pull: number;
  /** The tests, by name. */
  tests: (string)[];
} };
  /** The branches that change only through a merge queue, with how many entries wait in each. */
  "queue.list": { input: {
  /** Only this repository, by name or identifier. */
  repo?: string | null;
}; output: {
  queues: (QueueShort)[];
} };
  /** How a merge queue did over a time: how long merging took, how much failed and why, how often entries were tested again, and what it cost. */
  "queue.measures": { input: {
  branch?: string | null;
  /** How many days back, from 1 to 90. 14 if left out. */
  days?: number | null;
  repo: string;
}; output: {
  all: QueueTotals;
  causes: (QueueCauseCount)[];
  /** The same for each day, oldest first. Days begin at midnight UTC. */
  days: (QueueDay)[];
  /** Milliseconds since 1970. */
  since: number;
  /** Checks that failed and then passed on the same contents, most often first. */
  unreliable: (QueueCheckCount)[];
} };
  /** Stops testing and merging until someone resumes the queue. Everyone keeps their place, and tests that run already go on. */
  "queue.pause": { input: {
  branch?: string | null;
  /** Everyone who has something in line sees this. */
  reason: string;
  repo: string;
}; output: {
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  branch: string;
  /** The checks that have to pass. */
  checks: (string)[];
  /** Everyone in line, the first to merge first. */
  entries: (QueueRow)[];
  frozen?: QueueHalt | null;
  paused?: QueueHalt | null;
  /** The latest that merged or left. */
  recent: (QueueRow)[];
  repo: string;
  repo_name: string;
  /** The branch changes only through the queue. */
  required: boolean;
  settings: QueueSettings;
  /** What is being tested, in the same order. */
  tests: (QueueTestShown)[];
  /** How long a test usually takes, in milliseconds. */
  usual?: number | null;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Shows where an entry would go with another priority, or as an urgent fix, and how many entries would have to be tested again. Changes nothing. */
  "queue.preview": { input: {
  entry: string;
  priority?: QueuePriority | null;
  /** Ahead of everything, whatever the limits. */
  urgent?: boolean | null;
}; output: {
  /** Its place now, from 1. */
  place: number;
  /** How many entries have to be tested again. */
  retested: number;
  /** Its place afterwards. */
  to: number;
} };
  /** Gives an entry another priority, or puts an urgent fix ahead of everything, for a reason. An entry passes only those with a lower priority, and each of them only so many times. */
  "queue.prioritize": { input: {
  entry: string;
  priority?: QueuePriority | null;
  reason: string;
  /** Ahead of everything, whatever the limits. */
  urgent?: boolean | null;
}; output: {
  /** Its place now, from 1. */
  place: number;
  /** How many entries have to be tested again. */
  retested: number;
  /** Its place afterwards. */
  to: number;
} };
  /** Takes an entry out of the queue. What is behind it is tested again without it. The pull request stays open. */
  "queue.remove": { input: {
  entry: string;
  /** Shown to its author. */
  reason?: string | null;
}; output: {
  entry: QueueEntry;
  /** When it should merge, in milliseconds since 1970, if everything passes and tests take as long as they usually do. Absent while nobody can tell. */
  expected?: number | null;
  /** How many times it had to leave before because a check failed or took too long, with the same contents of its own. */
  failed_before: number;
  /** After how many times it is refused until its contents change. */
  limit?: number | null;
  /** Tests that failed before and kept it out because they were not tried again, by name, the first 20. They have to pass, or `queue.let_cases_go` accepts that they are gone. */
  lost: (string)[];
  /** Its place in line, from 1. Absent once it is out. */
  place?: number | null;
  pulls: (QueuePull)[];
  /** Every test it was in, oldest first, and those that looked for the cause of its failure. */
  tests: (QueueTestShown)[];
  /** Why it cannot be queued again with these contents, if it cannot. `queue.allow_try` lets it. */
  too_often?: string | null;
  /** Why it is where it is. */
  why: string;
} };
  /** Lets a paused queue go on where it was. */
  "queue.resume": { input: {
  /** The default branch if left out. */
  branch?: string | null;
  /** The repository, by name or identifier. */
  repo: string;
}; output: {
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  branch: string;
  /** The checks that have to pass. */
  checks: (string)[];
  /** Everyone in line, the first to merge first. */
  entries: (QueueRow)[];
  frozen?: QueueHalt | null;
  paused?: QueueHalt | null;
  /** The latest that merged or left. */
  recent: (QueueRow)[];
  repo: string;
  repo_name: string;
  /** The branch changes only through the queue. */
  required: boolean;
  settings: QueueSettings;
  /** What is being tested, in the same order. */
  tests: (QueueTestShown)[];
  /** How long a test usually takes, in milliseconds. */
  usual?: number | null;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Sets how many entries are tested together, how long they wait for company, how often a failed check is tried again, and the other limits. Leave out what stays. */
  "queue.set": { input: {
  /** How many groups are tested at the same time, from 1 to 20. */
  at_once?: number | null;
  branch?: string | null;
  /** How many times a pull request can leave because a check failed or took too long, before its own contents have to change. 0 for no limit, except for those that merge with no person involved. */
  failures?: number | null;
  /** Wait until there are this many to test together. At most `most`. */
  least?: number | null;
  /** The most entries tested and merged together, from 1 to 50. */
  most?: number | null;
  /** How many times later entries may go ahead of one, up to 100. */
  overtakes?: number | null;
  repo: string;
  /** How many times a failed check is tried again on the same contents, up to 10. */
  retries?: number | null;
  /** A test that takes longer than this has failed. At most a day. */
  test_minutes?: number | null;
  /** But no longer than this many minutes. At most a day. */
  wait_minutes?: number | null;
}; output: {
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  branch: string;
  /** The checks that have to pass. */
  checks: (string)[];
  /** Everyone in line, the first to merge first. */
  entries: (QueueRow)[];
  frozen?: QueueHalt | null;
  paused?: QueueHalt | null;
  /** The latest that merged or left. */
  recent: (QueueRow)[];
  repo: string;
  repo_name: string;
  /** The branch changes only through the queue. */
  required: boolean;
  settings: QueueSettings;
  /** What is being tested, in the same order. */
  tests: (QueueTestShown)[];
  /** How long a test usually takes, in milliseconds. */
  usual?: number | null;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Lets the queue merge again before the freeze would have ended. */
  "queue.thaw": { input: {
  /** The default branch if left out. */
  branch?: string | null;
  /** The repository, by name or identifier. */
  repo: string;
}; output: {
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  branch: string;
  /** The checks that have to pass. */
  checks: (string)[];
  /** Everyone in line, the first to merge first. */
  entries: (QueueRow)[];
  frozen?: QueueHalt | null;
  paused?: QueueHalt | null;
  /** The latest that merged or left. */
  recent: (QueueRow)[];
  repo: string;
  repo_name: string;
  /** The branch changes only through the queue. */
  required: boolean;
  settings: QueueSettings;
  /** What is being tested, in the same order. */
  tests: (QueueTestShown)[];
  /** How long a test usually takes, in milliseconds. */
  usual?: number | null;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** The tickets a team creates on a schedule, by when the next one comes. */
  "recurring.list": { input: {
  team: string;
}; output: (Recurring)[] };
  /** Removes a schedule. The tickets it created stay. */
  "recurring.remove": { input: {
  schedule: string;
}; output: Record<string, never> };
  /** Creates a ticket like this one again and again, on the days you say. Give the identifier of a schedule to change it. */
  "recurring.save": { input: {
  /** The first day, `YYYY-MM-DD`. Today, if left out. */
  from?: string | null;
  paused?: boolean;
  rhythm: Rhythm;
  /** Changes this one. Leave it out for a new one. */
  schedule?: string | null;
  /** What else each ticket says. */
  set?: Fields;
  team: string;
  title: string;
  /** Skip a time while the ticket before is still open. */
  wait?: boolean;
}; output: {
  /** The first day, from which the rhythm is counted. */
  from: string;
  id: string;
  /** The tickets it made, latest first, 20 at most. */
  made: (string)[];
  /** The next day on which a ticket is created. Days begin at midnight UTC. */
  next: string;
  origin: Origin;
  owner: string;
  paused: boolean;
  rhythm: Rhythm;
  set: unknown;
  team: string;
  title: string;
  /** Skip a time while the ticket before is still open. */
  wait: boolean;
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
  /** Failures of earlier runs that this one has to try again (MQ-5). */
  cases?: (FailedCase)[];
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
  /** Its version is one that only a branch has, and not the one in force. */
  edited?: boolean;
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
  /** The likely cause of each failed step, with the log lines, tests and changed files that support it. It is a suggestion and can be wrong. */
  "runs.explain": { input: {
  /** The version to look for changes since, such as where the branch began. The one before the run's own, if left out. */
  base?: string | null;
  run: string;
}; output: {
  causes: (LikelyCause)[];
  /** Always true: this was worked out from signs, and nobody has confirmed it. */
  suggestion: boolean;
} };
  /** The files that the steps of a run left behind, and until when each is kept. */
  "runs.files": { input: {
  after?: string | null;
  run: string;
}; output: {
  items: (Artifact)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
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
  /** What a step wrote, by line. Starts at its first error if asked, and can search. */
  "runs.log": { input: {
  /** The step's position, from `runs.get`. */
  at: number;
  /** Start a little before the first error instead, if there is one. */
  at_error?: boolean;
  /** The newest attempt if left out. */
  attempt?: number | null;
  /** The first line to show, counted from 1. */
  from?: number | null;
  item?: number;
  /** At most 5000 lines. 1000 if left out. */
  limit?: number | null;
  run: string;
  /** Only lines with this text, or that fit it as a pattern with `*`. Capitals do not matter. */
  search?: string | null;
}; output: {
  cut: boolean;
  first_error?: number | null;
  lines: (LogLine)[];
  /** Ask again from here for more. Absent when the step has ended and this was all of it. */
  next?: number | null;
  total: number;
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
  /** Failures of earlier runs that this one has to try again (MQ-5). */
  cases?: (FailedCase)[];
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
  /** Its version is one that only a branch has, and not the one in force. */
  edited?: boolean;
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
  /** Failures of earlier runs that this one has to try again (MQ-5). */
  cases?: (FailedCase)[];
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
  /** Its version is one that only a branch has, and not the one in force. */
  edited?: boolean;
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
  /** Failures of earlier runs that this one has to try again (MQ-5). */
  cases?: (FailedCase)[];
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
  /** Its version is one that only a branch has, and not the one in force. */
  edited?: boolean;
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
  /** Failures of earlier runs that this one has to try again (MQ-5). */
  cases?: (FailedCase)[];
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
  /** Its version is one that only a branch has, and not the one in force. */
  edited?: boolean;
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
  version: number;
} };
  /** A ticket template: what it asks for and what it creates. */
  "templates.get": { input: {
  template: string;
}; output: {
  about: string;
  changed_at: number;
  changed_by: Author;
  changes: (Change)[];
  id: string;
  name: string;
  origin: Origin;
  parameters: (Parameter)[];
  team: string;
  version: number;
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
  changed_by: Author;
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
  changed_by: Author;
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
  /** Says who looks after an unreliable test, and which ticket is about it. */
  "tests.assign": { input: {
  /** A member's identifier. */
  owner?: string | null;
  step: string;
  test: string;
  ticket?: string | null;
  workflow: string;
}; output: {
  aside?: TestSetAside | null;
  /** The latest of them, with a run in which it failed and one in which it passed. */
  contents: RepoContents;
  failed_in: string;
  first_at: number;
  last_at: number;
  /** Who looks after it. */
  owner: string;
  passed_in: string;
  place: Scope;
  step: string;
  test: string;
  /** The ticket about it, once there is one. */
  ticket?: string | null;
  /** On how many versions it did both. */
  times: number;
  workflow: string;
} };
  /** How one test did in the latest runs of its step, newest first. */
  "tests.history": { input: {
  step: string;
  test: string;
  workflow: string;
}; output: {
  results: (TestPastResult)[];
  unreliable?: UnreliableTest | null;
} };
  /** What each test of a run did, failures first, and what changed since an earlier version. */
  "tests.results": { input: {
  /** The step's position, from `runs.get`. All steps if left out. */
  at?: number | null;
  /** The commit to compare with, such as where the branch began. The run of the same step before this one, if left out or if that commit has no results. */
  base?: string | null;
  /** At most this many. 200 if left out. */
  limit?: number | null;
  run: string;
  /** Only tests with this in their name. */
  search?: string | null;
  /** The slowest first, instead of the failures. */
  slowest?: boolean;
}; output: {
  /** The run it was compared with. */
  compared_with?: string | null;
  failed: number;
  /** Tests that the base had and this run does not. */
  gone: (string)[];
  /** How many match, of which `tests` shows the first. */
  matching: number;
  millis: number;
  passed: number;
  skipped: number;
  tests: (TestLine)[];
} };
  /** Lets a step pass although this unreliable test fails, until a date and for a reason. It is shown as a weakened check. */
  "tests.set_aside": { input: {
  reason: string;
  step: string;
  test: string;
  /** Milliseconds since 1970, at most 90 days from now. */
  until: number;
  workflow: string;
}; output: {
  aside?: TestSetAside | null;
  /** The latest of them, with a run in which it failed and one in which it passed. */
  contents: RepoContents;
  failed_in: string;
  first_at: number;
  last_at: number;
  /** Who looks after it. */
  owner: string;
  passed_in: string;
  place: Scope;
  step: string;
  test: string;
  /** The ticket about it, once there is one. */
  ticket?: string | null;
  /** On how many versions it did both. */
  times: number;
  workflow: string;
} };
  /** Ends the time in which a test's failures do not count. */
  "tests.take_back": { input: {
  step: string;
  test: string;
  workflow: string;
}; output: {
  aside?: TestSetAside | null;
  /** The latest of them, with a run in which it failed and one in which it passed. */
  contents: RepoContents;
  failed_in: string;
  first_at: number;
  last_at: number;
  /** Who looks after it. */
  owner: string;
  passed_in: string;
  place: Scope;
  step: string;
  test: string;
  /** The ticket about it, once there is one. */
  ticket?: string | null;
  /** On how many versions it did both. */
  times: number;
  workflow: string;
} };
  /** Tests that passed and failed on the same contents, with who looks after each and whether it is set aside. */
  "tests.unreliable": { input: {
  after?: string | null;
  place: Scope;
}; output: {
  items: (UnreliableTest)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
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
  created_by: Author;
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
  created_by: Author;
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
  created_by: Author;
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
  created_by: Author;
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
  created_by: Author;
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
  /** Tickets that are about to miss a target of the team or already did, and those whose pull request has waited on others for too long. The most pressing first. */
  "tickets.flagged": { input: {
  team: string;
}; output: (Flagged)[] };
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
  /** It was sent through the public form or by email, and this was said since (PLAN-15). */
  from_outside?: FromOutside | null;
  /** The latest note for whoever works on it next. */
  note?: Note | null;
  parent?: Brief | null;
  /** What it was promised by the team's targets, and whether that was kept (PLAN-12). */
  promises: (Watch)[];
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
  created_by: Author;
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
  created_by: Author;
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
  author: Author;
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
  created_by: Author;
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
  created_by: Author;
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
  created_by: Author;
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
  created_by: Author;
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
  created_by: Author;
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
  /** Tickets by their identifiers, in the order given. Those you cannot see are left out. */
  "tickets.some": { input: {
  /** 500 at most. */
  tickets: (string)[];
}; output: (Brief)[] };
  /** What to do with a ticket, taken from similar ones in the team: whether it is probably a duplicate, who could take it, its labels and its priority. Each comes with the tickets it rests on. */
  "tickets.suggest": { input: {
  ticket: string;
}; output: {
  /** Probably the same thing, most alike first. */
  duplicates: (Alike)[];
  /** Labels that at least half of the similar tickets have. */
  labels: (Suggested)[];
  /** Who finished most of the similar tickets and is still here. */
  owner?: Suggested | null;
  /** The priority that most similar tickets have, 0 to 4. */
  priority?: Suggested | null;
  /** The tickets that owner, labels and priority were taken from. */
  similar: (Alike)[];
} };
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
  created_by: Author;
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
  created_by: Author;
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
  created_by: Author;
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
  /** A saved view: what it shows and how. */
  "views.get": { input: {
  view: string;
}; output: {
  changed_at: number;
  id: string;
  look: Look;
  name: string;
  owner: string;
  /** The team it is shared with, or the member it belongs to alone. */
  place: Scope;
} };
  /** What waits on what among the open tickets that fit, the longest chain of work that is left, and what finishing each ticket makes ready. */
  "views.graph": { input: {
  /** At most this many tickets in each group. 100 if left out, 500 at most. */
  limit?: number | null;
  look?: Look;
  /** A saved view. What `look` says is then not used. */
  view?: string | null;
}; output: {
  /** The longest chain of work that is left, the one to start with first. Estimates count, and a ticket without one counts as 1. */
  chain: (string)[];
  cut: boolean;
  /** How much work the chain is. */
  length: number;
  nodes: (TicketNode)[];
} };
  /** The saved views you can use: your own and those shared with your teams. Pinned ones come first. */
  "views.list": { input: {
  /** Only those shared with this team, and your own. */
  team?: string | null;
}; output: (ListedView)[] };
  /** Keeps a view within reach for you, or stops doing so. */
  "views.pin": { input: {
  pinned: boolean;
  view: string;
}; output: Record<string, never> };
  /** Removes a saved view for everyone who uses it. The tickets stay as they are. */
  "views.remove": { input: {
  view: string;
}; output: Record<string, never> };
  /** Keeps a way of looking at tickets, for yourself or for a team. */
  "views.save": { input: {
  look: Look;
  name: string;
  /** Share it with this team. Otherwise only you see it. */
  share_with?: string | null;
  /** Changes this one. Leave it out for a new view. */
  view?: string | null;
}; output: {
  changed_at: number;
  id: string;
  look: Look;
  name: string;
  owner: string;
  /** The team it is shared with, or the member it belongs to alone. */
  place: Scope;
} };
  /** Tickets of one or more teams, filtered, grouped and sorted as you say. Give the identifier of a saved view, or say what you want to see. */
  "views.show": { input: {
  /** At most this many tickets in each group. 100 if left out, 500 at most. */
  limit?: number | null;
  look?: Look;
  /** A saved view. What `look` says is then not used. */
  view?: string | null;
}; output: {
  /** There was too much to look at everything. Narrow it down. */
  cut: boolean;
  /** In the order to show them. One group without a key if nothing was asked to group by. */
  groups: (TicketGroup)[];
} };
  /** Accepts a change to a workflow in a repository that lets it do more than before. Until then the earlier version runs. */
  "workflows.accept": { input: {
  /** Exactly the version you looked at. */
  version: number;
  workflow: string;
}; output: {
  about: string;
  created_at: number;
  created_by: string;
  id: string;
  /** The number of the newest version. One that waits to be accepted does not run yet. */
  latest?: number;
  /** The event kinds it listens to, and where. */
  listens: ((unknown)[])[];
  /** Events that matched while it was paused. */
  missed: number;
  name: string;
  /** Accountable for what it does. It can never do more than they can (ACC-12). */
  owner: string;
  /** The file in its repository that says what it is, if it is kept there. */
  path?: string | null;
  /** The team, repository or organization it belongs to. */
  place: Scope;
  status: WorkflowStatus;
  /** The version that runs. Versions count from 1. */
  version: number;
} };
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
  /** The workflows that a repository keeps in its code: which wait to be accepted, which cannot be used and why, and what a branch says differently. */
  "workflows.in_code": { input: {
  /** Also what this branch says differently. */
  branch?: string | null;
  repo: string;
}; output: {
  files: (WorkflowInCode)[];
  on_branch: (WorkflowOnBranch)[];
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
  /** The number of the newest version. One that waits to be accepted does not run yet. */
  latest?: number;
  /** The event kinds it listens to, and where. */
  listens: ((unknown)[])[];
  /** Events that matched while it was paused. */
  missed: number;
  name: string;
  /** Accountable for what it does. It can never do more than they can (ACC-12). */
  owner: string;
  /** The file in its repository that says what it is, if it is kept there. */
  path?: string | null;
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
  /** Failures of earlier runs that this one has to try again (MQ-5). */
  cases?: (FailedCase)[];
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
  /** Its version is one that only a branch has, and not the one in force. */
  edited?: boolean;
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
  /** The number of the newest version. One that waits to be accepted does not run yet. */
  latest?: number;
  /** The event kinds it listens to, and where. */
  listens: ((unknown)[])[];
  /** Events that matched while it was paused. */
  missed: number;
  name: string;
  /** Accountable for what it does. It can never do more than they can (ACC-12). */
  owner: string;
  /** The file in its repository that says what it is, if it is kept there. */
  path?: string | null;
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
  /** Failures of earlier runs that this one has to try again (MQ-5). */
  cases?: (FailedCase)[];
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
  /** Its version is one that only a branch has, and not the one in force. */
  edited?: boolean;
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
  /** The number of the newest version. One that waits to be accepted does not run yet. */
  latest?: number;
  /** The event kinds it listens to, and where. */
  listens: ((unknown)[])[];
  /** Events that matched while it was paused. */
  missed: number;
  name: string;
  /** Accountable for what it does. It can never do more than they can (ACC-12). */
  owner: string;
  /** The file in its repository that says what it is, if it is kept there. */
  path?: string | null;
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
  /** The number of the newest version. One that waits to be accepted does not run yet. */
  latest?: number;
  /** The event kinds it listens to, and where. */
  listens: ((unknown)[])[];
  /** Events that matched while it was paused. */
  missed: number;
  name: string;
  /** Accountable for what it does. It can never do more than they can (ACC-12). */
  owner: string;
  /** The file in its repository that says what it is, if it is kept there. */
  path?: string | null;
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
  "access.pictures": { title: "Pictures", about: "Which members have a picture. Get one with access.picture.", query: true, destructive: false },
  "access.place": { title: "Who has access", about: "Who was given access to a team, repository or channel, and who can read it without that. Owners and administrators manage every place except private channels.", query: true, destructive: false },
  "access.remove_from_team": { title: "Remove from team", about: "Takes a member out of a team, or lets you leave it. What they were given directly stays.", query: false, destructive: true },
  "access.remove_member": { title: "Remove from organization", about: "Takes someone out of the organization, or lets you leave it. Their access and tokens end at once, their agents pause, and what they made stays.", query: false, destructive: true },
  "access.revoke_token": { title: "Revoke access token", about: "Stops an access token, and any made with it, from working at once. Administrators can revoke anyone's.", query: false, destructive: true },
  "access.set_profile": { title: "Edit profile", about: "Changes the name, description or picture of you, or of an agent you answer for.", query: false, destructive: false },
  "access.set_provisioning": { title: "Let the provider manage members", about: "Lets the identity provider add and remove members by itself, with SCIM, using a secret you give it.", query: false, destructive: true },
  "access.set_role": { title: "Change role", about: "Changes a member's role in the organization. Only an owner can appoint or change owners and administrators.", query: false, destructive: true },
  "access.set_single_sign_on": { title: "Set up single sign-on", about: "Lets members sign in through an identity provider, with OpenID Connect or SAML, and can require it.", query: false, destructive: true },
  "access.set_sponsor": { title: "Become sponsor", about: "Makes you, another person or a team accountable for an agent. A paused agent continues with whatever its new sponsor can do.", query: false, destructive: true },
  "access.single_sign_on": { title: "Single sign-on", about: "How members sign in through the organization's identity provider.", query: true, destructive: false },
  "access.team": { title: "Team", about: "One team: who is in it and what it can reach.", query: true, destructive: false },
  "access.teams": { title: "Teams", about: "The teams you can see.", query: true, destructive: false },
  "access.tokens": { title: "Access tokens", about: "Access tokens of you or an agent you answer for: what each is limited to and when it was last used.", query: true, destructive: false },
  "access.who": { title: "Who did this", about: "The names to show beside something: the member, their sponsor if it is an agent, and the program that acted for them.", query: true, destructive: false },
  "access.withdraw_invitation": { title: "Withdraw invitation", about: "Stops an invitation from being accepted.", query: false, destructive: true },
  "account.cancel_recovery": { title: "Stop recovery", about: "Stops someone who has only your email address from getting your account.", query: false, destructive: false },
  "account.create_organization": { title: "New organization", about: "Creates an organization, with you as its owner. It is among your organizations a moment later.", query: false, destructive: false },
  "account.delete": { title: "Delete your account", about: "Takes you out of every organization and deletes your account. What you wrote and made stays, under a neutral name.", query: false, destructive: true },
  "account.devices": { title: "Signed-in devices", about: "Where you are signed in, and when each was last used. Programs with an access token are listed with the tokens of each organization.", query: true, destructive: false },
  "account.edit": { title: "Edit your name", about: "Changes the name new organizations know you by. Your name in an organization you are in is changed there.", query: false, destructive: false },
  "account.join": { title: "Join organization", about: "Accepts an invitation. The organization is among yours a moment later, or says there why not.", query: false, destructive: false },
  "account.me": { title: "Your account", about: "Your name, addresses, and ways to sign in, in every organization.", query: true, destructive: false },
  "account.organizations": { title: "Your organizations", about: "The organizations you are in, and those you are creating or joining.", query: true, destructive: false },
  "account.remove_email": { title: "Remove email address", about: "Takes an address off your account. One has to stay, for getting the account back.", query: false, destructive: true },
  "account.remove_passkey": { title: "Remove passkey", about: "Stops a passkey from signing you in.", query: false, destructive: true },
  "account.remove_password": { title: "Remove password", about: "Stops your password from signing you in.", query: false, destructive: true },
  "account.set_recovery_code": { title: "Get a new recovery code", about: "Replaces the code that gives you your account back if you lose every other way in.", query: false, destructive: true },
  "account.sign_out": { title: "Sign out", about: "Signs out one device, or every other device, at once.", query: false, destructive: true },
  "agents.check": { title: "Check an agent", about: "Finds the mistakes in the description of an agent without saving it, and turns its text into a form or a form into text.", query: true, destructive: false },
  "agents.get": { title: "Agent", about: "One agent: how it should work, its model, what it may use and where, its limits, and who answers for it.", query: true, destructive: false },
  "agents.lift_stop": { title: "Lift emergency stop", about: "Lets agents work again. Runs that were paused stay paused unless you choose to continue them all.", query: false, destructive: false },
  "agents.list": { title: "Agents", about: "The agents of the organization: what each is for, the model it thinks with, and who answers for it.", query: true, destructive: false },
  "agents.save": { title: "Save agent", about: "Creates an agent from its text, or saves a new version of one. You answer for an agent you create, and it can never do more than you can. Where you manage a place it asks for, it is given access there.", query: false, destructive: false },
  "agents.set_limit": { title: "Change an agent's limit", about: "Changes the most a working agent may cost in this step. The budgets of its run, workflow, team and organization still hold.", query: false, destructive: false },
  "agents.stop_all": { title: "Stop all agents", about: "Stops all agent activity in a place at once. Every agent run there pauses, nothing is cleaned up, and no new one starts until it is lifted.", query: false, destructive: true },
  "agents.tell": { title: "Tell a working agent", about: "Sends a message to an agent while it works. It reads it before it goes on thinking, and treats it as part of its task.", query: false, destructive: false },
  "agents.transcript": { title: "Record of an agent", about: "Everything an agent was told, said, did and got back in a step of a run, in order. It can be searched.", query: true, destructive: false },
  "agents.versions": { title: "Versions of an agent", about: "Every version of an agent, newest first, with who saved it and when.", query: true, destructive: false },
  "agents.work": { title: "Agent at work", about: "How far an agent is with its step of a run: its plan, what it does now, and what it cost so far.", query: true, destructive: false },
  "budgets.get": { title: "Budget", about: "What a team, repository, workflow, agent, run or the organization may spend, and has spent. Amounts are in millionths of a dollar.", query: true, destructive: false },
  "budgets.set": { title: "Set budget", about: "Limits what a team, repository, workflow, agent, run or the organization may spend. Work that does not fit is paused, not lost.", query: false, destructive: false },
  "chat.add_emoji": { title: "Add emoji", about: "Adds a picture that everyone in the organization can use as an emoji.", query: false, destructive: false },
  "chat.add_members": { title: "Add to channel", about: "Adds members or whole teams to a channel. In a private channel, or for a guest or a team, this needs manage access.", query: false, destructive: false },
  "chat.archive_channel": { title: "Archive channel", about: "Closes a channel to new messages, or opens it again. Everything in it stays and can be searched.", query: false, destructive: false },
  "chat.catch_up": { title: "Catch up", about: "What happened in a conversation since you last read it: who wrote, what was decided or became work, and the messages that matter most. Every item is an original message, and nothing is written by a model.", query: true, destructive: false },
  "chat.changes": { title: "Changes in a conversation", about: "What was posted, edited, deleted or reacted to since you last looked. Ask again from the position you get, and nothing is missed or repeated, however long you were away.", query: true, destructive: false },
  "chat.channel": { title: "Channel details", about: "A channel, who is in it, and how long its messages are kept.", query: true, destructive: false },
  "chat.channels": { title: "Channels", about: "Channels you can see, by name, whether or not you are in them.", query: true, destructive: false },
  "chat.connect_channel": { title: "Connect a shared channel", about: "Takes up another organization's offer to share a channel, from the link they sent. Then choose who of this organization is in it.", query: false, destructive: false },
  "chat.create_channel": { title: "New channel", about: "Creates a channel, with you managing it. Anyone in the organization can find and join it, unless it is private.", query: false, destructive: false },
  "chat.delete": { title: "Delete message", about: "Deletes a message you wrote, or any message in a place you manage. Its text and files are gone for good, and a mark says that it was there.", query: false, destructive: true },
  "chat.delete_group": { title: "Delete group", about: "Deletes a group. Messages that mentioned it stay as they are.", query: false, destructive: true },
  "chat.disconnect_channel": { title: "Leave a shared channel", about: "Ends this organization's part in a channel that another one shares. Its members lose access to it. What they wrote stays there.", query: false, destructive: true },
  "chat.drafts": { title: "Drafts", about: "Messages you began and have not sent.", query: true, destructive: false },
  "chat.edit": { title: "Edit message", about: "Changes a message you wrote. It is marked as edited. An agent also uses this to move its progress on, which is not marked.", query: false, destructive: false },
  "chat.edit_channel": { title: "Edit channel", about: "Changes a channel's name, purpose, topic, or how long its messages are kept. What you leave out stays as it is. Anyone who can write can set the topic.", query: false, destructive: false },
  "chat.emoji": { title: "Emoji", about: "The organization's own emoji.", query: true, destructive: false },
  "chat.follow": { title: "Follow", about: "Follows a thread or an object's discussion, so that new replies show as unread, or stops that. Taking part follows by itself.", query: false, destructive: false },
  "chat.get": { title: "Message", about: "One message and the conversation it is in.", query: true, destructive: false },
  "chat.groups": { title: "Groups", about: "Groups of members that can be mentioned under one name.", query: true, destructive: false },
  "chat.join_channel": { title: "Join channel", about: "Joins a public channel, so that you can write in it and see what is new.", query: false, destructive: false },
  "chat.leave_channel": { title: "Leave channel", about: "Leaves a channel. You can join a public one again, but have to be invited to a private one.", query: false, destructive: false },
  "chat.linked": { title: "Mentioned in", about: "Messages you can read that link to an object, show its discussion, or that it was made from, newest first.", query: true, destructive: false },
  "chat.make_document": { title: "Make a document", about: "Creates a document from a message, or from its whole thread, for a team to go on writing in. The document links back, and the message links to it. What was written is copied, so everyone who can see the team can then read it.", query: false, destructive: false },
  "chat.make_ticket": { title: "Make a ticket", about: "Creates a ticket from a message, or from its whole thread. The ticket links back, and the message shows how the ticket is doing. What was written is copied, so everyone who can see the team can then read it.", query: false, destructive: false },
  "chat.mark_read": { title: "Mark as read", about: "Says that you have read a conversation up to a message. It never goes backwards, so several devices can say it in any order.", query: false, destructive: false },
  "chat.mark_unread": { title: "Mark as unread", about: "Makes a message, and everything after it, unread for you again.", query: false, destructive: false },
  "chat.mentions": { title: "Mentions", about: "Messages that mention you or were sent to you directly, newest first. Those held back while you are off are left out.", query: true, destructive: false },
  "chat.mute_channel": { title: "Mute channel", about: "Chooses what you hear from a channel. Messages that mention you by name still reach you.", query: false, destructive: false },
  "chat.open_direct": { title: "New direct message", about: "Opens the direct conversation between you and up to 8 others, and creates it the first time. An agent's sponsor is always part of it.", query: false, destructive: false },
  "chat.overview": { title: "Chat", about: "Your channels, direct messages and threads, with what you have not read.", query: true, destructive: false },
  "chat.pin": { title: "Pin", about: "Keeps a message at hand for everyone in the conversation, or stops that.", query: false, destructive: false },
  "chat.pinned": { title: "Pinned", about: "The messages pinned in a conversation, newest first.", query: true, destructive: false },
  "chat.post": { title: "Send", about: "Posts a message to a channel, a thread, or the discussion of an object. Markdown works, @name mentions someone, and ticket:k3f9 links to an object.", query: false, destructive: false },
  "chat.previews": { title: "Previews", about: "The current state of linked objects, and what can be done with each from here.", query: true, destructive: false },
  "chat.react": { title: "React", about: "Adds your reaction to a message, or takes it back.", query: false, destructive: false },
  "chat.read": { title: "Conversation", about: "Messages of a channel, a thread, or the discussion of an object, oldest first. Without a block you get the newest.", query: true, destructive: false },
  "chat.remove_emoji": { title: "Remove emoji", about: "Removes one of the organization's own emoji. Where it was used, its name shows instead.", query: false, destructive: true },
  "chat.remove_member": { title: "Remove from channel", about: "Takes a member or a team out of a channel. What they wrote stays.", query: false, destructive: false },
  "chat.retention": { title: "How long messages are kept", about: "How many days messages are kept in each kind of channel. A channel can have a shorter time of its own.", query: true, destructive: false },
  "chat.save_draft": { title: "Save draft", about: "Keeps what you are writing in a conversation, on all your devices. Nobody else sees it.", query: false, destructive: false },
  "chat.save_group": { title: "Save group", about: "Creates a group of members to mention under one name, or changes who is in it.", query: false, destructive: false },
  "chat.schedule": { title: "Send later", about: "Sends a message at a time you choose. Whether you may write there is checked again then, and you are told if it could not be sent.", query: false, destructive: false },
  "chat.scheduled": { title: "Scheduled", about: "Your messages that wait for their time, and those that could not be sent.", query: true, destructive: false },
  "chat.search": { title: "Search messages", about: "Messages you can read that have all of the words, newest first. Narrow it down by who wrote them, where, when, and what they have attached.", query: true, destructive: false },
  "chat.set_quiet": { title: "Set quiet times", about: "Sets your working hours, do not disturb, and whose urgent messages reach you all the same. What is held back arrives when you are back.", query: false, destructive: false },
  "chat.set_retention": { title: "Set how long messages are kept", about: "Sets how many days messages are kept in public channels, private channels and direct messages. Older ones are removed for good. Discussions of tickets, pull requests and runs are kept as long as those are.", query: false, destructive: true },
  "chat.set_shared_members": { title: "Choose who is in a shared channel", about: "Sets who of this organization is in a channel that another organization shares. Those left out lose access.", query: false, destructive: false },
  "chat.set_status": { title: "Set status", about: "Tells others what you are doing, until a time you choose.", query: false, destructive: false },
  "chat.share_channel": { title: "Share with another organization", about: "Offers a channel to another organization, through a link that works once. Its administrators choose who of their members joins. They see everything in the channel, also what was written before, and messages are kept for the shorter time of the two organizations.", query: false, destructive: false },
  "chat.shared": { title: "Channels of other organizations", about: "Channels that other organizations share with this one: those you are in, or all of them if you manage the organization.", query: true, destructive: false },
  "chat.show_discussion": { title: "Follow in channel", about: "Shows the discussion of a ticket, pull request or run as a thread in a channel. Replies in either place are the same messages. Only those with access to the object can read them.", query: false, destructive: false },
  "chat.status": { title: "Your status", about: "Your own status, working hours, and do not disturb.", query: true, destructive: false },
  "chat.stop_sharing": { title: "Stop sharing", about: "Ends the sharing of a channel with another organization, or takes back the offer. Its members lose access at once. What they wrote stays.", query: false, destructive: true },
  "chat.unread": { title: "Unread", about: "Everything you have not read, in one place, by conversation.", query: true, destructive: false },
  "chat.unschedule": { title: "Do not send", about: "Takes back a message that waits for its time. You get its text back.", query: false, destructive: false },
  "checks.list": { title: "Checks", about: "Every check on one exact version of a repository, with all of its results.", query: true, destructive: false },
  "code.blame": { title: "Who wrote each line", about: "For each line of a file, the commit that wrote it, also where the file has moved since.", query: true, destructive: false },
  "code.branches": { title: "Branches", about: "A repository's branches, by name, with the commit each is at.", query: true, destructive: false },
  "code.commit": { title: "Commit", about: "One commit: its message, who wrote it, and which files it changed.", query: true, destructive: false },
  "code.commit_diff": { title: "Lines changed by a commit", about: "The lines of one file that a commit changed, against its first parent.", query: true, destructive: false },
  "code.commits": { title: "Commits", about: "The commits that led to a branch, tag or commit, newest first. With a path, only those that changed it, and where the file was before if it has moved.", query: true, destructive: false },
  "code.compare": { title: "Compare", about: "What one branch, tag or commit has that another does not: commits, and the files that differ.", query: true, destructive: false },
  "code.create": { title: "New repository", about: "Creates an empty repository, with you managing it. Push to it with Git, or add files here.", query: false, destructive: false },
  "code.diff": { title: "Changed lines", about: "The lines of one file that differ between two branches, tags or commits.", query: true, destructive: false },
  "code.file": { title: "File", about: "One file at a branch, tag or commit, with its text.", query: true, destructive: false },
  "code.files": { title: "All files", about: "The paths of all files under a folder at a branch, tag or commit.", query: true, destructive: false },
  "code.find_version": { title: "Find a branch or tag", about: "Branches and tags whose names contain some text, up to 50 of each.", query: true, destructive: false },
  "code.folder": { title: "Folder", about: "What is in a folder at a branch, tag or commit, and which commit last changed each thing.", query: true, destructive: false },
  "code.push": { title: "Move branches", about: "Creates, moves or deletes branches and tags, to commits that are already in the repository. The rules for each branch apply, as with git push.", query: false, destructive: true },
  "code.remove_rule": { title: "Remove branch rule", about: "Ends a rule. The branches it covered can then change without it. What it said stays on record.", query: false, destructive: true },
  "code.repositories": { title: "Repositories", about: "The repositories you can read, by name.", query: true, destructive: false },
  "code.repository": { title: "Repository", about: "One repository: its settings, who can see it, and what you can do in it.", query: true, destructive: false },
  "code.rule_history": { title: "Rule history", about: "Every version of a branch rule, oldest first, with who set it and when.", query: true, destructive: false },
  "code.rules": { title: "Branch rules", about: "What has to be true before branches change: who can push, checks, approvals, evidence, and the merge queue.", query: true, destructive: false },
  "code.set_rule": { title: "Set branch rule", about: "Adds a rule for branches, or changes one. All rules that cover a branch apply together. Every change is recorded.", query: false, destructive: true },
  "code.tags": { title: "Tags", about: "A repository's tags, by name.", query: true, destructive: false },
  "cycles.get": { title: "Cycle", about: "One cycle of a team, and how much is planned and finished in it. Use tickets.list with the cycle in the filter for its tickets.", query: true, destructive: false },
  "cycles.list": { title: "Cycles", about: "The cycles of a team, latest first: the ones to come, the current one, and those before it, with how much is planned and finished in each.", query: true, destructive: false },
  "decisions.answer": { title: "Answer", about: "Chooses an option of an open decision. Only the first answer counts, and it cannot be changed.", query: false, destructive: false },
  "decisions.ask": { title: "Ask for a decision", about: "Asks a question with options where people talk. Say what happens for each option, which you recommend, and what happens if nobody answers in time.", query: false, destructive: false },
  "decisions.get": { title: "Decision", about: "A decision, its options, and how it ended.", query: true, destructive: false },
  "decisions.list": { title: "Decisions", about: "Decisions you can see, newest first: those still open, those waiting on you, or those about an object.", query: true, destructive: false },
  "decisions.withdraw": { title: "Withdraw", about: "Closes a decision you asked for that is no longer needed.", query: false, destructive: false },
  "documents.archive": { title: "Put document away", about: "Takes a document out of the lists, or brings it back. Nobody can write in it meanwhile, and links to it still work.", query: false, destructive: false },
  "documents.comment": { title: "Comment on document", about: "Comments on a passage of a document, or on all of it if you give no passage. Everyone who can read the document can comment.", query: false, destructive: false },
  "documents.compare": { title: "Compare versions", about: "What was written and what was taken out between two versions of a document.", query: true, destructive: false },
  "documents.create": { title: "New document", about: "Creates a document for a team or a project, such as a specification. Everyone who can write there can write in it, at the same time.", query: false, destructive: false },
  "documents.edit": { title: "Edit document", about: "Changes the title, or replaces passages you quote. Works while others write in it: only what you quote is changed, and comments stay on their words.", query: false, destructive: false },
  "documents.get": { title: "Document", about: "The text of a document, its comments, and whether you can write in it.", query: true, destructive: false },
  "documents.history": { title: "History of document", about: "Who wrote in a document and when, latest first. Edits by one person without a long pause are one entry.", query: true, destructive: false },
  "documents.list": { title: "Documents", about: "Documents you can read, the one changed last first: all of them, or those of a team, of a project, or that mention an object.", query: true, destructive: false },
  "documents.make_ticket": { title: "New ticket from passage", about: "Creates a ticket from a passage of a document. The passage becomes its description, and the document gets a link to the ticket behind it.", query: false, destructive: false },
  "documents.reply": { title: "Reply to comment", about: "Answers a comment on a document. If it was settled, it is open again.", query: false, destructive: false },
  "documents.resolve": { title: "Settle comment", about: "Puts a comment aside once it is dealt with, or opens it again. Whoever wrote it and everyone who can write in the document can do this.", query: false, destructive: false },
  "documents.restore": { title: "Go back to version", about: "Makes the text of a document what it was at an earlier version. This is a new edit, so nothing is lost, and it can be taken back the same way.", query: false, destructive: false },
  "documents.since": { title: "Edits since", about: "The edits of a document's text after a version, in order, to bring a copy up to date.", query: true, destructive: false },
  "documents.type": { title: "Type in document", about: "Carries out an edit made to a certain version of the text, as an editor does while someone types. If the text has changed since, take in the edits from documents.since first. To change a passage you can quote, use documents.edit.", query: false, destructive: false },
  "files.discard": { title: "Discard upload", about: "Removes a file you uploaded and have not used anywhere.", query: false, destructive: false },
  "files.get": { title: "File", about: "What a file is, and its contents if it is small. Larger files have an address to download from.", query: true, destructive: false },
  "files.put": { title: "Upload file", about: "Uploads a small file that only you can see, to then use in a message, comment or release. Larger files go to the upload address.", query: false, destructive: false },
  "initiatives.create": { title: "New initiative", about: "Creates a larger goal that several projects serve.", query: false, destructive: false },
  "initiatives.edit": { title: "Edit initiative", about: "Changes what you give and leaves the rest.", query: false, destructive: false },
  "initiatives.get": { title: "Initiative", about: "A larger goal, every project that serves it, and how far they have come.", query: true, destructive: false },
  "initiatives.roadmap": { title: "Roadmap", about: "Every larger goal and its projects, with their dates, what each has to wait for, and when each is likely to be done.", query: true, destructive: false },
  "insights.team": { title: "Insights", about: "How a team's work went: pace, time in each state, age of open work, work by people and by agents, reopened work, and how a plan changed. Every number comes with the tickets it counts.", query: true, destructive: false },
  "intake.add": { title: "Add to message", about: "Adds something to what you sent through a public form. Needs only the code from when you sent it.", query: false, destructive: false },
  "intake.form": { title: "Public form", about: "What a team's public form says. Anyone can read it, without signing in.", query: true, destructive: false },
  "intake.receive_mail": { title: "Receive email", about: "Takes in one email for a team, for whoever runs the mail server. A new one becomes a ticket in triage. An answer to an update is added to its ticket.", query: false, destructive: false },
  "intake.status": { title: "How it stands", about: "How something you sent through a public form stands, and what the team said about it. Needs only the code from when you sent it.", query: true, destructive: false },
  "intake.submit": { title: "Send to team", about: "Sends something to a team through its public form, without signing in. It lands in triage. Keep the code to see later how it stands.", query: false, destructive: false },
  "intake.tell": { title: "Tell submitter", about: "Writes to whoever sent a ticket from outside. They see it with their link, and get it by email if they left an address.", query: false, destructive: false },
  "machines.add": { title: "Attach machine", about: "Attaches one of your own machines to run commands and agents. Then start the runner program on it with the same key.", query: false, destructive: false },
  "machines.cache": { title: "Find cache", about: "For the runner program: the cache to start a step from, and whether it is exactly the one asked for.", query: true, destructive: false },
  "machines.finish": { title: "Finish step", about: "For the runner program: says how a step went. Only the current holder's answer counts.", query: false, destructive: false },
  "machines.list": { title: "Machines", about: "The machines attached to a place, whether each is answering, and what it is doing.", query: true, destructive: false },
  "machines.remove": { title: "Detach machine", about: "Detaches a machine. What it was doing is given to another.", query: false, destructive: false },
  "machines.renew": { title: "Still working", about: "For the runner program: keeps its hold on a step, and learns whether to go on.", query: false, destructive: false },
  "machines.say": { title: "Write to the log", about: "For the runner program: adds to the log of a step it holds, in whole lines.", query: false, destructive: false },
  "machines.secrets": { title: "Secrets for a step", about: "For the runner program: the values of the secrets of a step it holds. They are never kept in an answer to a command.", query: true, destructive: false },
  "machines.take": { title: "Take work", about: "For the runner program: takes the next step, held for a minute at a time.", query: false, destructive: false },
  "machines.waiting": { title: "Is there work", about: "For the runner program: whether there is work this machine could take.", query: true, destructive: false },
  "memory.accept": { title: "Accept fact", about: "Says that a fact that came from outside can be relied on. Until a person does this, trusted runs do not get it.", query: false, destructive: false },
  "memory.confirm": { title: "Still holds", about: "Says that a saved fact still holds, which makes it current again.", query: false, destructive: false },
  "memory.correct": { title: "Correct fact", about: "Changes what a saved fact says. What it said before is kept with it.", query: false, destructive: false },
  "memory.restore": { title: "Restore fact", about: "Takes back that a fact was retired.", query: false, destructive: false },
  "memory.retire": { title: "Retire fact", about: "Says that a saved fact no longer holds. It is kept, and left out of searches and of what agents start with.", query: false, destructive: false },
  "memory.save": { title: "Remember", about: "Saves a lasting fact about a team's or repository's work, such as \"the test database must be reset by hand\". Search first, and correct what is there instead of saving it twice.", query: false, destructive: false },
  "memory.search": { title: "Memory", about: "Searches the facts saved about a team or repository. Without words, the most recently confirmed ones.", query: true, destructive: false },
  "projects.create": { title: "New project", about: "Creates a project for one or more teams, with a goal and, if you like, dates, milestones, and projects that come first.", query: false, destructive: false },
  "projects.edit": { title: "Edit project", about: "Changes what you give and leaves the rest. Tickets in a milestone that you leave out stay in the project.", query: false, destructive: false },
  "projects.get": { title: "Project", about: "A project with its goal, how far it has come by merged changes and supported criteria, when it is likely to be done, what is most likely to delay it, and the latest updates.", query: true, destructive: false },
  "projects.list": { title: "Projects", about: "Projects you can see, by name, with how far each has come and when it is likely to be done. Those still going, unless you ask for the others.", query: true, destructive: false },
  "projects.post_update": { title: "Post update", about: "Says how a project is going, for everyone who follows it.", query: false, destructive: false },
  "projects.tickets": { title: "Tickets of project", about: "Every ticket in a project that you can see, also closed ones.", query: true, destructive: false },
  "proposals.ask": { title: "Break down a goal", about: "Asks for a goal to be broken into linked tickets. An agent proposes them, and nothing is created until someone accepts the proposal.", query: false, destructive: false },
  "proposals.create": { title: "New tickets from proposal", about: "Creates everything in a proposal in one step. If it was made for a ticket, what is created becomes part of that ticket.", query: false, destructive: false },
  "proposals.drop": { title: "Drop proposal", about: "Puts a proposal aside without creating anything. It can still be read.", query: false, destructive: false },
  "proposals.get": { title: "Proposal", about: "What was proposed for a goal, and what became of it.", query: true, destructive: false },
  "proposals.list": { title: "Proposals", about: "Goals that were asked to be broken into tickets, latest first. Those still open, unless you ask for the others.", query: true, destructive: false },
  "proposals.write": { title: "Write proposal", about: "Proposes the tickets and links for a goal, or replaces what was proposed. Nothing is created yet. Give each ticket a name to link others to it, as $name.", query: false, destructive: false },
  "providers.connect": { title: "Connect model provider", about: "Connects a service whose models agents think with, using your organization's own key, or changes one. The key is sealed and nobody can read it back. The provider receives what agents that use it read and write, and nothing else.", query: false, destructive: false },
  "providers.disconnect": { title: "Disconnect model provider", about: "Removes a provider and its key. Agents that use its models go on with their fallback, or stop and say what is missing.", query: false, destructive: true },
  "providers.list": { title: "Model providers", about: "The services whose models agents think with: which models each has, what they cost, and whether it answers. Each receives what the agents that use it read and write. Never their keys.", query: true, destructive: false },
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
  "queue.add": { title: "Add to merge queue", about: "Puts a pull request in line to merge, once nothing else is missing. It is tested exactly as it will land, together with everything ahead of it.", query: false, destructive: false },
  "queue.allow_try": { title: "Allow one more try", about: "Lets a pull request into the merge queue once more although it failed too often with the same contents, for example because the machines that run checks had failed. If that try fails too, it is refused again.", query: false, destructive: false },
  "queue.entry": { title: "Queue entry", about: "One entry of a merge queue: where it stands and why, every test it was in, and everything that happened to it.", query: true, destructive: false },
  "queue.freeze": { title: "Freeze merging", about: "Merges nothing through the queue until a time you set. Testing goes on, so whatever passed merges when the freeze ends.", query: false, destructive: false },
  "queue.get": { title: "Merge queue", about: "The merge queue of a branch: who is in line and why, what is being tested on top of what, when each should merge, and what happened last.", query: true, destructive: false },
  "queue.history": { title: "Queue history", about: "What merged through a queue and what left it, newest first, with the reasons.", query: true, destructive: false },
  "queue.let_cases_go": { title: "Accept lost tests", about: "Accepts that tests which failed before for a pull request can no longer be tried, for example because they were removed on purpose. The pull request can then be queued without them. If one of them fails again later, it has to pass again.", query: false, destructive: false },
  "queue.list": { title: "Merge queues", about: "The branches that change only through a merge queue, with how many entries wait in each.", query: true, destructive: false },
  "queue.measures": { title: "Queue measures", about: "How a merge queue did over a time: how long merging took, how much failed and why, how often entries were tested again, and what it cost.", query: true, destructive: false },
  "queue.pause": { title: "Pause merge queue", about: "Stops testing and merging until someone resumes the queue. Everyone keeps their place, and tests that run already go on.", query: false, destructive: false },
  "queue.preview": { title: "Try another priority", about: "Shows where an entry would go with another priority, or as an urgent fix, and how many entries would have to be tested again. Changes nothing.", query: true, destructive: false },
  "queue.prioritize": { title: "Change queue priority", about: "Gives an entry another priority, or puts an urgent fix ahead of everything, for a reason. An entry passes only those with a lower priority, and each of them only so many times.", query: false, destructive: true },
  "queue.remove": { title: "Remove from merge queue", about: "Takes an entry out of the queue. What is behind it is tested again without it. The pull request stays open.", query: false, destructive: false },
  "queue.resume": { title: "Resume merge queue", about: "Lets a paused queue go on where it was.", query: false, destructive: false },
  "queue.set": { title: "Change queue settings", about: "Sets how many entries are tested together, how long they wait for company, how often a failed check is tried again, and the other limits. Leave out what stays.", query: false, destructive: false },
  "queue.thaw": { title: "End freeze", about: "Lets the queue merge again before the freeze would have ended.", query: false, destructive: false },
  "recurring.list": { title: "Repeating tickets", about: "The tickets a team creates on a schedule, by when the next one comes.", query: true, destructive: false },
  "recurring.remove": { title: "Stop repeating", about: "Removes a schedule. The tickets it created stay.", query: false, destructive: true },
  "recurring.save": { title: "Repeat a ticket", about: "Creates a ticket like this one again and again, on the days you say. Give the identifier of a schedule to change it.", query: false, destructive: false },
  "runs.cancel": { title: "Cancel run", about: "Stops a run. Its cleanup steps still run.", query: false, destructive: false },
  "runs.explain": { title: "Why it failed", about: "The likely cause of each failed step, with the log lines, tests and changed files that support it. It is a suggestion and can be wrong.", query: true, destructive: false },
  "runs.files": { title: "Files of a run", about: "The files that the steps of a run left behind, and until when each is kept.", query: true, destructive: false },
  "runs.get": { title: "Run", about: "One run: what started it, every step with its state and output, what it cost, and the runs it led to.", query: true, destructive: false },
  "runs.list": { title: "Runs", about: "Runs of a workflow or of a place, newest first. Give one of them.", query: true, destructive: false },
  "runs.log": { title: "Log", about: "What a step wrote, by line. Starts at its first error if asked, and can search.", query: true, destructive: false },
  "runs.pause": { title: "Pause run", about: "Stops a run for now. What was being done starts again when it is resumed.", query: false, destructive: false },
  "runs.record_step": { title: "Say what happened", about: "For a step whose result nobody knows, such as an interrupted call: records whether it was done, so the run can go on.", query: false, destructive: false },
  "runs.rerun": { title: "Run again", about: "Makes a new run like a finished one, from the start or only from what did not succeed. The first run's record does not change.", query: false, destructive: false },
  "runs.resume": { title: "Resume run", about: "Lets a paused run go on from where it was.", query: false, destructive: false },
  "secrets.list": { title: "Secrets", about: "The secrets of a place, with their limits and when each was last used. Never their values.", query: true, destructive: false },
  "secrets.remove": { title: "Remove secret", about: "Removes a secret and its value. Steps that name it fail from then on.", query: false, destructive: true },
  "secrets.set": { title: "Save secret", about: "Adds a secret for workflows to use, or replaces its value. Nobody can read the value back. Everyone who can change the code that runs with it, including scripts that a step calls, is trusted with it.", query: false, destructive: false },
  "teams.set_workflow": { title: "Change team workflow", about: "Replaces how a team works. Read it first, change what you want, and send all of it back.", query: false, destructive: false },
  "teams.workflow": { title: "Team workflow", about: "How a team works: its statuses, types and fields, how long holds last, and what happens by itself.", query: true, destructive: false },
  "templates.get": { title: "Template", about: "A ticket template: what it asks for and what it creates.", query: true, destructive: false },
  "templates.list": { title: "Templates", about: "The ticket templates of a team, by name.", query: true, destructive: false },
  "templates.remove": { title: "Remove template", about: "Removes a template. Tickets created from it stay.", query: false, destructive: true },
  "templates.save": { title: "Save template", about: "Saves a group of linked tickets to create again later. Write {{name}} in a text for what differs each time, and list it as a parameter.", query: false, destructive: false },
  "templates.save_ticket": { title: "Save as template", about: "Saves a ticket, all its parts, and the links among them as a template. Edit it afterwards to say what differs each time.", query: false, destructive: false },
  "templates.use": { title: "Create from template", about: "Creates every ticket and link of a template in one step.", query: false, destructive: false },
  "tests.assign": { title: "Assign test", about: "Says who looks after an unreliable test, and which ticket is about it.", query: false, destructive: false },
  "tests.history": { title: "History of a test", about: "How one test did in the latest runs of its step, newest first.", query: true, destructive: false },
  "tests.results": { title: "Test results", about: "What each test of a run did, failures first, and what changed since an earlier version.", query: true, destructive: false },
  "tests.set_aside": { title: "Set test aside", about: "Lets a step pass although this unreliable test fails, until a date and for a reason. It is shown as a weakened check.", query: false, destructive: false },
  "tests.take_back": { title: "Count test again", about: "Ends the time in which a test's failures do not count.", query: false, destructive: false },
  "tests.unreliable": { title: "Unreliable tests", about: "Tests that passed and failed on the same contents, with who looks after each and whether it is set aside.", query: true, destructive: false },
  "tickets.accept": { title: "Accept text", about: "Says that a ticket's text, exactly as it is now, can be relied on, although it came from outside. Runs that read it may then use secrets. Takes a person with write access.", query: false, destructive: false },
  "tickets.apply": { title: "Change many tickets", about: "Creates, edits and links up to 500 tickets in one request. Either all of it happens or none of it. Give a new ticket a name to link others to it, as $name.", query: false, destructive: false },
  "tickets.cancel": { title: "Cancel ticket", about: "Closes a ticket without doing it. Whoever waits on it is told.", query: false, destructive: false },
  "tickets.claim": { title: "Claim", about: "Takes a ticket that is ready and assigns it to you, so that nobody else works on it. The answer has the epoch to quote when changing its status.", query: false, destructive: false },
  "tickets.claim_next": { title: "Claim next", about: "Claims the first ready ticket of a team in one step. No ticket in the answer means nothing is ready for you.", query: false, destructive: false },
  "tickets.conflicts": { title: "Conflicts", about: "Edits made offline that could not be combined with what others did, oldest first. Nothing of them is lost.", query: true, destructive: false },
  "tickets.context": { title: "Starting context", about: "What you need to begin on a ticket: what it asks for, where the work stands, what it waits on and is part of, decisions, guidance of its repositories, and what is remembered about them. You set how long it may be, and are told what was left out and how to get it.", query: true, destructive: false },
  "tickets.create": { title: "New ticket", about: "Creates a ticket in a team, ready to start unless you put it in the backlog. From someone without write access it waits in triage. While you hold another ticket, the new one is linked to it as found along the way.", query: false, destructive: false },
  "tickets.finish": { title: "Finish", about: "Marks a ticket you hold as done. Refused while something is missing, unless you manage the team and say why it is done anyway.", query: false, destructive: false },
  "tickets.flagged": { title: "Needs someone now", about: "Tickets that are about to miss a target of the team or already did, and those whose pull request has waited on others for too long. The most pressing first.", query: true, destructive: false },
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
  "tickets.some": { title: "These tickets", about: "Tickets by their identifiers, in the order given. Those you cannot see are left out.", query: true, destructive: false },
  "tickets.suggest": { title: "Suggestions", about: "What to do with a ticket, taken from similar ones in the team: whether it is probably a duplicate, who could take it, its labels and its priority. Each comes with the tickets it rests on.", query: true, destructive: false },
  "tickets.summarize": { title: "Summarize ticket", about: "Writes a better summary of a closed ticket than the one made by itself. Readers get it instead of the full text, which stays available.", query: false, destructive: false },
  "tickets.sync": { title: "Send offline edits", about: "Brings in what was done to tickets without a connection. Edits to different fields combine. An edit to a field that someone else changed meanwhile, or a link that would close a circle, is kept as a conflict to settle.", query: false, destructive: false },
  "tickets.take_over": { title: "Take over", about: "Ends someone's hold on a ticket and gives it to you or to someone you name. Needs manage access and a reason.", query: false, destructive: false },
  "tickets.unlink": { title: "Remove link", about: "Removes a link of a ticket. A ticket closed as a duplicate is reopened instead.", query: false, destructive: false },
  "tickets.update": { title: "Edit ticket", about: "Changes what a ticket says. Only what you send changes, and anyone with write access can do it while someone else holds the ticket.", query: false, destructive: false },
  "tickets.why": { title: "Why not ready", about: "What keeps a ticket from being started: what it waits on directly, and what is at the bottom of that.", query: true, destructive: false },
  "views.get": { title: "View", about: "A saved view: what it shows and how.", query: true, destructive: false },
  "views.graph": { title: "Graph of tickets", about: "What waits on what among the open tickets that fit, the longest chain of work that is left, and what finishing each ticket makes ready.", query: true, destructive: false },
  "views.list": { title: "Views", about: "The saved views you can use: your own and those shared with your teams. Pinned ones come first.", query: true, destructive: false },
  "views.pin": { title: "Pin view", about: "Keeps a view within reach for you, or stops doing so.", query: false, destructive: false },
  "views.remove": { title: "Remove view", about: "Removes a saved view for everyone who uses it. The tickets stay as they are.", query: false, destructive: true },
  "views.save": { title: "Save view", about: "Keeps a way of looking at tickets, for yourself or for a team.", query: false, destructive: false },
  "views.show": { title: "Look at tickets", about: "Tickets of one or more teams, filtered, grouped and sorted as you say. Give the identifier of a saved view, or say what you want to see.", query: true, destructive: false },
  "workflows.accept": { title: "Accept workflow", about: "Accepts a change to a workflow in a repository that lets it do more than before. Until then the earlier version runs.", query: false, destructive: false },
  "workflows.check": { title: "Check a workflow", about: "Finds the mistakes in a workflow's text without saving it, and says in words what it could do.", query: true, destructive: false },
  "workflows.get": { title: "Workflow", about: "One workflow: its text, the same as data, what it may do, and what it may do in words.", query: true, destructive: false },
  "workflows.history": { title: "What it considered", about: "The events a workflow looked at, newest first, with the run each started or the reason it did not.", query: true, destructive: false },
  "workflows.in_code": { title: "Workflows in code", about: "The workflows that a repository keeps in its code: which wait to be accepted, which cannot be used and why, and what a branch says differently.", query: true, destructive: false },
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
  "account.created": "Someone signed up.",
  "account.deleted": "Someone deleted their account.",
  "account.recovered": "Someone got their account back, and every other way into it was closed.",
  "account.recovery_started": "Someone who has only the email address asked for an account back.",
  "account.recovery_stopped": "The person whose account it is stopped a recovery.",
  "account.signed_in": "Someone signed in on a device, or confirmed that it is them.",
  "account.signed_out": "A device was signed out.",
  "account.way_in_added": "A passkey, password or email address was added to an account.",
  "account.way_in_removed": "A passkey, password or email address was removed from an account.",
  "agent.saved": "An agent was described, or its description was changed.",
  "agent.sponsor_changed": "Someone else became accountable for an agent.",
  "agent.steered": "Someone told a working agent something, or changed what it may spend.",
  "agent.worked": "An agent went a step further in a run.",
  "branch.deleted": "A branch was deleted.",
  "branch.moved": "Commits were pushed or merged to a branch, or a branch was created.",
  "branch_rule.changed": "A rule for branches was added, changed or removed.",
  "branch_rule.would_refuse": "A rule that only reports would have refused a change to a branch.",
  "budget.set": "Someone changed how much may be spent.",
  "channel.archived": "A channel was archived, or opened again.",
  "channel.changed": "A channel's name, topic, purpose or settings changed.",
  "channel.connected": "A channel of another organization was connected, or something about it changed.",
  "channel.created": "A channel or direct conversation was created.",
  "channel.joined": "Someone joined a channel or was added to it.",
  "channel.left": "Someone left a channel or was removed from it.",
  "channel.shared": "A channel was offered to another organization, or how it is shared changed.",
  "chat.draft": "A draft or scheduled message of yours changed. Only you see this.",
  "chat.read": "You read a conversation, or changed whether you follow it. Only you see this.",
  "chat.retention": "How long messages are kept changed.",
  "check.finished": "A check gave a result about an exact version.",
  "check.reported": "A check passed or failed on an exact version of the code.",
  "cycle.ended": "A cycle of a team ended, and its unfinished tickets went on to the next.",
  "cycle.planned": "The coming cycles of a team were laid out, or changed.",
  "cycle.started": "A cycle of a team began.",
  "decision.answered": "A decision was made by choosing an option.",
  "decision.asked": "A decision was asked for.",
  "decision.expired": "Nobody answered a decision in time, and what was announced for that case applies.",
  "decision.withdrawn": "A decision is no longer needed.",
  "document.archived": "A document was put away, or brought back.",
  "document.changed": "The text of a document changed. While someone types, this comes several times a minute.",
  "document.comment_resolved": "A comment on a document was settled, or opened again.",
  "document.commented": "Someone commented on a document or replied to a comment.",
  "document.created": "A document was created.",
  "document.renamed": "A document has a new title.",
  "emergency.lifted": "An emergency stop was lifted. Runs it paused can be continued.",
  "emergency.stopped": "All agent activity in a place was stopped at once.",
  "emoji.changed": "One of the organization's own emoji was added or removed.",
  "group.changed": "A group that can be mentioned was changed or deleted.",
  "initiative.changed": "A larger goal for projects was edited.",
  "initiative.created": "A larger goal for projects was created.",
  "invitation.accepted": "Someone accepted an invitation.",
  "invitation.sent": "Someone was invited to the organization.",
  "invitation.withdrawn": "An invitation was withdrawn.",
  "machine.added": "A machine was attached to run work.",
  "machine.removed": "A machine was detached and gets no more work.",
  "member.added": "Someone joined the organization, or an agent was created.",
  "member.changed": "A member's name, description or picture changed.",
  "member.presence": "Someone changed their status, working hours, or do not disturb.",
  "member.removed": "Someone left the organization or was removed from it.",
  "member.role_changed": "A member was given another role in the organization.",
  "memory.accepted": "A person said that a fact from outside can be relied on.",
  "memory.confirmed": "Someone said that a saved fact still holds.",
  "memory.corrected": "A saved fact was corrected.",
  "memory.restored": "A retired fact holds again.",
  "memory.retired": "A saved fact no longer holds.",
  "memory.saved": "A lasting fact was saved.",
  "message.became": "Something was made from a message, such as a ticket.",
  "message.deleted": "A message was deleted.",
  "message.discussion_shown": "The discussion of an object is now followed in a channel.",
  "message.edited": "A message was edited, or a task it reports on moved on.",
  "message.expired": "Messages reached the end of the time they are kept, and were removed.",
  "message.mentioned": "A message mentioned members, by name or as part of a team, group or channel.",
  "message.pinned": "A message was pinned or unpinned.",
  "message.posted": "A message, reply or comment was posted.",
  "message.reacted": "Someone reacted to a message, or took a reaction back.",
  "organization.changed": "A setting of the whole organization changed.",
  "organization.provisioning_changed": "Whether the identity provider can add and remove members changed.",
  "organization.single_sign_on_changed": "How members sign in through the identity provider changed.",
  "project.changed": "A project was edited.",
  "project.created": "A project was created.",
  "project.ended": "A project was done or cancelled.",
  "project.update_posted": "Someone said how a project is going.",
  "proposal.asked": "Someone asked for a goal to be broken into tickets. A workflow can start an agent on this.",
  "proposal.created": "The tickets of a proposal were created.",
  "proposal.dropped": "A proposal for tickets was dropped.",
  "proposal.written": "Tickets were proposed for a goal, or the proposal was edited.",
  "provider.connected": "A model provider was connected, or its settings were changed.",
  "provider.disconnected": "A model provider was disconnected.",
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
  "queue.added": "A pull request, or a stack of them, was added to a merge queue.",
  "queue.cases_let_go": "Someone accepted that tests which failed before for a pull request can no longer be tried again.",
  "queue.changed": "Someone changed how a merge queue works.",
  "queue.explained": "It was found out which other pull request an entry did not go together with.",
  "queue.frozen": "Merging through a queue was frozen for a time. Testing goes on.",
  "queue.merged": "An entry of a merge queue reached its branch.",
  "queue.moved": "An entry's priority changed, or it was put ahead of all others.",
  "queue.paused": "A merge queue was paused. It tests and merges nothing.",
  "queue.removed": "An entry left a merge queue without merging.",
  "queue.resumed": "A paused merge queue goes on.",
  "queue.tested": "All checks passed on a combined version, or one failed for good.",
  "queue.testing": "A combined version is ready for checks to run on: exactly what would be on the branch.",
  "queue.thawed": "A freeze was ended early.",
  "queue.try_allowed": "Someone allowed one more try for a pull request that failed too often in a merge queue.",
  "queue.unreliable_check": "A check failed and then passed on exactly the same contents.",
  "repository.changed": "A repository was renamed, or its settings changed.",
  "repository.created": "A repository was created.",
  "run.changed": "A run was queued, started, or is waiting, paused or stopping.",
  "run.finished": "A run succeeded, failed, or was cancelled.",
  "secret.removed": "A secret was removed.",
  "secret.set": "A secret was added, or its value or limits were changed.",
  "secret.used": "A step of a run was given a secret.",
  "step.agent": "A run handed a step to an agent, or handed it back after a pause.",
  "step.asks": "A run asked for a decision and waits for it.",
  "step.changed": "A step of a run started, ended, or is waiting.",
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
  "test.set_aside": "Someone decided that a test's failures do not count for a while.",
  "test.taken_back": "A test's failures count again.",
  "test.unreliable": "A test passed and failed on the same contents for the first time.",
  "ticket.accepted": "A person said that a ticket's text can be relied on, although it came from outside.",
  "ticket.assigned": "A ticket was assigned to someone, or to no one.",
  "ticket.at_risk": "A ticket is close to missing a target of its team.",
  "ticket.blocker_cancelled": "Something a ticket waited on was cancelled and will not be done.",
  "ticket.changed": "Someone edited a ticket.",
  "ticket.claimed": "Someone claimed a ticket and holds it.",
  "ticket.closed": "A ticket was finished, cancelled, or closed as a duplicate.",
  "ticket.conflict": "An edit made offline could not be combined with what others did.",
  "ticket.conflict_settled": "Someone decided what to do with an edit made offline.",
  "ticket.created": "A ticket was created.",
  "ticket.hold_expired": "A hold on a ticket ran out, so others can take it.",
  "ticket.late": "A ticket missed a target of its team.",
  "ticket.linked": "A ticket was linked to another, or to something it waits on.",
  "ticket.moved": "A ticket changed status.",
  "ticket.moved_team": "A ticket moved from one team to another.",
  "ticket.must_wait": "A ticket that someone holds waits on something again.",
  "ticket.noted": "The holder wrote down where the work stands.",
  "ticket.ready": "What a ticket waited on has finished, so it can be started.",
  "ticket.released": "The holder gave a ticket back.",
  "ticket.reopened": "A closed ticket was opened again.",
  "ticket.repeat_skipped": "A ticket was not created on its schedule, and why.",
  "ticket.repeated": "A ticket was created on its schedule.",
  "ticket.review_waits": "The pull request of a ticket has waited on others for longer than its team wants.",
  "ticket.schedule_removed": "A ticket that repeated no longer does.",
  "ticket.schedule_saved": "Someone set up a ticket that repeats, or changed it.",
  "ticket.step_removed": "A temporary ticket was removed, leaving a line on its parent.",
  "ticket.submitted": "Someone outside the organization sent a ticket.",
  "ticket.submitter_told": "The team told whoever submitted a ticket something.",
  "ticket.submitter_wrote": "Whoever submitted a ticket added something.",
  "ticket.summarized": "A closed ticket was summarized, so that it costs less to read.",
  "ticket.support_changed": "The evidence for an acceptance criterion changed.",
  "ticket.taken_over": "Someone with manage access took a ticket over from its holder.",
  "ticket.unlinked": "A link of a ticket was removed.",
  "token.added": "A member created an access token.",
  "token.revoked": "An access token was revoked.",
  "view.pinned": "Someone pinned or unpinned a view.",
  "view.removed": "A view of tickets was removed.",
  "view.saved": "A view of tickets was saved or changed.",
  "workflow.accepted": "Someone accepted that a workflow can do more than before.",
  "workflow.paused": "A workflow was paused. It starts nothing until it is resumed.",
  "workflow.removed": "A workflow was removed. Its runs are kept.",
  "workflow.saved": "A workflow was created, or a new version of it was saved.",
  "workflow.taken_over": "Someone else became accountable for a workflow.",
  "workflow.turned_on": "A workflow was turned on, or resumed after a pause.",
  "workflow.waiting": "A workflow in a repository was changed to do more than before. Someone who manages the repository has to accept it.",
};
