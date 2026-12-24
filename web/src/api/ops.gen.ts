// Written by `cargo xtask generate` from the operation registry. Do not edit.
import type { Kind } from "./command";

export type About = {
  /** `channel:…`, `thread:…`, or an object such as `ticket:k3f9`. */
  id: string;
  /** What to call it, for you. */
  name: string;
  channel?: Channel | null;
  /** The number of the newest message. Numbers go up by one, so a missing one shows. */
  last: number;
  upto: number;
  /** Whether you follow this thread or discussion. */
  follows: boolean;
  can_write: boolean;
  can_manage: boolean;
  /** Messages go after this many days. */
  keep_days?: number | null;
  /** The log position of the newest change here. Pass it to `chat.changes`. */
  changed: number;
};
export type AcceptedBy = {
  member: string;
  at: number;
};
/** An independent reviewer accepted that a check matches a claim (EV-26). It holds for exactly what they saw. */
export type AcceptedMatch = {
  by: Author;
  at: number;
  /** The change they accepted it on. */
  on?: string | null;
  /** A hash of the claim's words, what the check states, and what the match says about it. */
  of: string;
};
export type AccessReview = {
  id: string;
  kinds: (ReviewedKind)[];
  /** Milliseconds since 1970, as are the others. */
  started: number;
  due: number;
  /** Absent while it is open. */
  over?: number | null;
  /** Who started it. No member if it started by itself. */
  by: Author;
  /** What nobody confirms in time ends. */
  ends: boolean;
  total: number;
  kept: number;
  /** What someone chose to end. */
  ended: number;
  /** What nobody answered for, when the time was over. */
  unanswered: number;
  /** How much of that ended by itself. */
  lapsed: number;
};
export type AccessReviewOut = {
  review: AccessReview;
  /** How much of it waits for you. */
  yours: number;
};
export type ActStep = {
  /** Any operation, such as `tickets.create`. */
  op: string;
  input?: unknown;
};
export type ActionName = "view" | "comment" | "view_transcript" | "edit" | "approve" | "start_workflow" | "answer_decision" | "accept_untrusted" | "change_workflow" | "manage_secrets" | "allow_secret" | "control_runs" | "change_access" | "change_rules" | "close_flag" | "accept_rule_change";
/** One thing that happened, with who did it and how. */
export type ActivityChange = {
  /** The position in the organization's history. Changes made together have the same one. */
  seq: number;
  /** Milliseconds since 1970. */
  at: number;
  kind: string;
  /** What it happened to, such as `ticket:k3f9`. */
  subject: string;
  /** The place it belongs to, such as `team:core`. */
  place: Scope;
  /** Who did it. Empty for something Plumbline did by itself. */
  by: string;
  /** Who asked an agent to do it. */
  asked_by?: string | null;
  /** They agreed to do what a model suggested. */
  suggested?: boolean;
  /** The program that acted for the member, for `access.who`. */
  client?: string | null;
  /** `web`, `mcp`, `api`, `cli`, `git`, `run`, or `system`. */
  route: string;
  /** The run it came from. */
  run?: string | null;
  /** It came from a run that had read or executed untrusted content. */
  untrusted?: boolean;
  data: unknown;
};
/** Who is asking, and every limit their authority passed through on the way here. */
export type Actor = {
  /** Empty for someone who has not signed in. */
  member: string;
  /** The person who asked an agent to do this. The agent then cannot do what they could not (FAC-26), unless its workflow offers the action to people like them, in which case the workflow leaves this empty and records who asked in the run. */
  asked_by?: string | null;
  /** Where what an agent finds is going to be told, such as the channel it was mentioned in. It then sees only what everyone who can read that place may see too (CHAT-8). */
  audience?: Scope | null;
  /** Who answers for the workflow in which an agent does this, if it is not the member. A workflow never does more than its owner could, whichever agent works in it (ACC-12). */
  owner?: string | null;
  /** The members whose work this is a part of: an agent that asked another one for help, and who answers for its workflow. A helper never does more than any of them could (FAC-10). */
  helps?: (string)[];
  /** From the token, the workflow and the run. */
  caps?: (Caps)[];
  /** `web`, `mcp`, `api`, `cli`, `git`, `run`, or `system`. */
  route: string;
  /** The program acting for the member, if it is not themselves: a [`Client`]. */
  client?: string | null;
  /** The signed-in device the person used (ACC-9). */
  device?: string | null;
  /** The run this came from (ACC-5). */
  run?: string | null;
  /** This run has executed or read untrusted content, so what it produces is untrusted (ACC-14). */
  untrusted?: boolean;
  /** The only operations with which its run can still change anything once it is untrusted (FAC-14), as in [`Caps::operations`]. There is no such limit if this is absent. */
  when_untrusted?: (string)[] | null;
  /** The person confirmed this themselves with their own sign-in (ACC-11). Never set for a token, a connected client or an agent. */
  in_person?: boolean;
  /** The person who approved exactly this operation with exactly this input, in a run that has to ask (FAC-9, FAC-27). Only set by Plumbline, on what it then carries out. */
  approved_by?: string | null;
  /** The suggestion of a model that the member agreed to by doing this (NAV-12). Only set by Plumbline, once it has compared the two. */
  suggested?: string | null;
};
/** An address as it is shown. */
export type AddressView = {
  id: string;
  name: string;
  url: string;
  place: Scope;
  /** The kinds of event it is sent. Empty for all. */
  kinds: (string)[];
  active: boolean;
  /** Why it is not active, if Plumbline stopped it. */
  problem?: string | null;
  /** Whoever set it up. It is sent only what they can see. */
  by: string;
  /** The program that did it for them, if one did. */
  client?: string | null;
  /** Milliseconds since 1970. */
  created: number;
  /** Checks the signature on what arrives. */
  public_key: string;
};
/** Something that may be affected by a change, by name. */
export type AffectedPlace = {
  /** Such as `repo:k3f9` or `team:core`. */
  place: string;
  name: string;
  why: string;
};
export type Age = {
  /** Open for at least this many days, and less than the next. */
  days: number;
  open: Figure;
};
/** What an agent that Plumbline runs is, beside its member record, which says who it is and who answers for it. */
export type Agent = {
  /** The same as its member. */
  id: string;
  /** The version it works by. Versions count from 1. */
  version: number;
  definition: AgentDefinition;
};
/** Whether approvals by agents count. One that a program gives with a person's access token is not the person's own, so it counts like an agent's (ACC-11). */
export type AgentApprovals = "never" | "always" | {
  within: (string)[];
};
export type AgentDefinition = {
  name: string;
  /** What it is for, in a sentence. */
  about?: string;
  /** The model it thinks with, such as `claude-opus-5-6`. The organization's first one if left out. */
  model?: string | null;
  /** The model to use when the first one does not answer, or refuses. */
  fallback?: string | null;
  /** How much it thinks before it acts. */
  effort?: Effort;
  /** What it can use: operations such as `tickets.comment`, or `tickets.*` for a whole area. Tools of a connected service are written `@sentry.get_issue` or `@sentry.*`. */
  tools?: (string)[];
  may?: AgentPermissions;
  /** Keeps what it learns for later tasks. Its sponsor, and whoever can read what that came from, can see, correct and remove it. */
  memory?: boolean;
  /** The agents it can ask for help, by name. They work for it, and can do no more than it can. */
  helpers?: (string)[];
  /** What it can do on a machine of its own. It gets one only while it uses it. */
  hands?: (AgentHand)[];
  /** What that machine is like. */
  machine?: AgentMachine;
  limits?: AgentLimits;
  /** How it should work. It reads this before every task. */
  instructions?: string;
};
/** Something an agent is doing. */
export type AgentDoing = {
  about: string;
  title?: string | null;
  /** How it stands, in one sentence. */
  what: string;
  /** It does not go on by itself at the moment. */
  stuck: boolean;
  /** The members whom it waits for. */
  waits_for?: (string)[];
  /** The question it asked and has no answer to, such as `decision:x7k2`. */
  asked?: string | null;
  /** The step of its plan it is at, in its own words. */
  at?: string | null;
  /** The goal it serves, such as `project:x7k2`. */
  goal?: string | null;
  /** Milliseconds since 1970. */
  since: number;
};
/** Conversations of agents with one thing that came of them. */
export type AgentExchange = {
  /** Pass it to `exchanges.get`. */
  id: string;
  /** Nothing, if nothing came of it so far. */
  outcome?: ExchangeOutcome | null;
  /** The agents that wrote, by who wrote first. */
  agents: (string)[];
  messages: number;
  /** When the first and the last were written, in milliseconds since 1970. */
  first_at: number;
  last_at: number;
  /** Open flags on this work. */
  flags: (string)[];
  /** The first sentence of the latest retelling, written by a model. */
  says?: string | null;
};
/** A file in a repository that says how to work there. */
export type AgentGuide = {
  repo: string;
  path: string;
  /** The version it was read from. */
  commit: string;
};
export type AgentHand = "read" | "change" | "run";
/** Another agent at work on a part of it. */
export type AgentHelp = {
  run: string;
  agent: string;
  task: string;
  state: RunState;
  /** In millionths of a dollar. */
  cost: number;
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
  member: Member;
  about: string;
  model?: string | null;
  /** Plumbline does not run it. It works elsewhere, and joins with an access token. */
  outside: boolean;
  /** Nobody answers for it now, so it can do nothing. */
  paused: boolean;
};
export type AgentMachine = {
  /** The container image with the programs it needs. The runner's own if left out. A workflow's step can name another. */
  image?: string | null;
  size?: MachineSize;
};
/** One part of an agent's plan, which people watch it by (FAC-6). */
export type AgentMilestone = {
  text: string;
  done: boolean;
};
/** An agent, and what it is doing. */
export type AgentNow = {
  agent: string;
  work: (AgentDoing)[];
};
/** How an agent's work ended (FAC-11). */
export type AgentOutcome = {
  outcome: AgentOutcomeKind;
  /** What came of it, in a few sentences. */
  summary: string;
  /** What was made, such as `ticket:k3f9` or `pull:12`. */
  produced?: (string)[];
  /** What was asked for and not done, and why. */
  not_done?: (string)[];
  /** What a person should look at. */
  attention?: (string)[];
  /** Whether it ran tests, and how they went. Compared with what was recorded (FAC-30). */
  tests?: AgentTests;
};
export type AgentOutcomeKind = "done" | "failed" | "partly";
/** Where it can work. In a workflow it can do what both this and the workflow allow. */
export type AgentPermissions = {
  /** Places it can read, such as `repo:site`. */
  read?: (Scope)[];
  /** Places it can change. */
  write?: (Scope)[];
  /** Places it can manage, which few agents need. */
  manage?: (Scope)[];
  /** What it can still change after it has read something from outside that nobody accepted, when it was given a task directly: operations such as `tickets.comment`. In a workflow, that says. */
  when_untrusted?: (string)[];
};
export type AgentPhase = "ready" | "thinking" | "acting" | "ended";
/** Something wrong with a definition, and where. */
export type AgentProblem = {
  /** The line in the text, if it could not be read at all. */
  line?: number | null;
  field: string;
  message: string;
};
export type AgentStep = {
  /** The agent's identifier. */
  agent: string;
  /** What it should do. `{{ }}` values are given to it as information, not as instructions. */
  task: string;
  /** The most this step may cost, in dollars, within the run's limit. The run's limit if left out. */
  dollars?: number | null;
};
/** The emergency stop of a place (FAC-17). */
export type AgentStop = {
  place: Scope;
  by: Author;
  at: number;
};
export type AgentTests = "not_run" | "passed" | "failed";
export type AgentVersionLine = {
  number: number;
  by: Author;
  at: number;
};
export type AgentWork = {
  agent: string;
  agent_version: number;
  /** The model it uses now, as people call it. */
  model: string;
  phase: AgentPhase;
  /** Its plan, which is what to watch it by. */
  plan: (AgentMilestone)[];
  /** The files in repositories that told it how to work there. */
  guidance: (AgentGuide)[];
  /** Other agents that it asked for help, in the order it did. */
  helpers: (AgentHelp)[];
  /** What it is doing now, in a few words. */
  now: string;
  /** In millionths of a dollar, with what its helpers cost or may still cost. */
  cost: number;
  limit: number;
  used: ModelTokens;
  /** How often it asked its model. */
  requests: number;
  /** How many lines its record has. */
  entries: number;
  started_at: number;
  ended_at?: number | null;
  can_steer: boolean;
  /** How it went, once it ended. */
  outcome?: AgentOutcome | null;
};
/** A message that is meant for someone in particular (CHAT-4, CHAT-11). */
export type Alert = {
  member: string;
  conversation: string;
  n: number;
  message: string;
  by: string;
  why: Why;
  at: number;
  /** Not before this time, because they are off or do not want to be disturbed. */
  deliver_at: number;
  read: boolean;
};
/** One of your browsers. */
export type AlertDevice = {
  id: string;
  name: string;
  /** Milliseconds since 1970. */
  added: number;
};
export type Alerted = {
  alert: Alert;
  found: MessageFound;
};
/** Another ticket that is like this one. */
export type Alike = {
  ticket: Brief;
  /** How much of what both titles say is the same, in percent. Rare words count more. */
  percent: number;
  /** The words that both have, as this ticket writes them. */
  shared: (string)[];
};
/** One thing an answer says, and what it rests on. */
export type AnswerPart = {
  text: string;
  /** Which of the sources, counted from 0. */
  sources: (number)[];
};
/** Something that an answer rests on. */
export type AnswerSource = {
  /** The object, such as `ticket:k3f9`. */
  about: string;
  title: string;
};
export type AnswerState = "answered" | "looking" | "not_in_sources" | {
  failed: string;
};
export type AnsweringFor = {
  agent: Writer;
  /** The name of the person or team. */
  sponsor: string;
  by_team: boolean;
  /** How many people that is. */
  people: number;
};
export type ApprovalGiven = {
  by: Author;
  review: number;
  /** They asked for the work or sponsor it, which is allowed but worth knowing. */
  asked_for_it?: boolean;
};
/** A repository that someone takes over from another organization. */
export type Arrival = {
  /** The repository it becomes. */
  repo: string;
  name: string;
  /** The organization it comes from. */
  from: string;
  by: Author;
  /** Milliseconds since 1970. */
  at: number;
  state: ArrivalState;
};
export type ArrivalState = "arrived" | "on_its_way" | "refused";
/** A file that a step left behind. */
export type Artifact = {
  /** Also the identifier to download it with. */
  file: string;
  run: string;
  at: number;
  item: number;
  attempt: number;
  step: string;
  place: Scope;
  /** Its path in the step's folder. */
  name: string;
  media: string;
  size: number;
  hash: string;
  /** What wrote it, such as `junit`, for files that can be read as results. */
  format?: string | null;
  /** Whether that says something about the `code` or only about a `model` of it. */
  about?: string | null;
  /** When it is removed. */
  until: number;
};
/** Send it as `Expect-Version`, so that nothing is done if this changed since. */
export type AsSeen = {
  subject: string;
  version: number;
};
export type AskStep = {
  question: string;
  options: (string)[];
  /** Members who can answer. Anyone with write access if left out. */
  of?: (string)[];
  /** Which option is recommended. */
  recommend?: string | null;
  /** The step fails if nobody answers in time. No answer is never an approval. */
  hours?: number | null;
};
/** What a question was, without its answer. */
export type AskedBefore = {
  id: string;
  question: string;
  /** Milliseconds since 1970. */
  at: number;
};
export type AssumedKind = "unproved_step" | "added_axiom" | "disabled_check" | "excluded_cases";
/** A file on a message. */
export type Attached = {
  id: string;
  name: string;
  /** Such as `image/png`. */
  media: string;
  size: number;
};
/** One time it was sent. */
export type Attempt = {
  /** Milliseconds since 1970. */
  at: number;
  /** The HTTP status of the answer. Absent if there was none. */
  status?: number | null;
  /** What went wrong, if something did. */
  problem?: string | null;
  /** How long the answer took. */
  milliseconds: number;
};
/** How one version did one task. */
export type Attempted = {
  run: string;
  /** Absent while it is at work. */
  outcome?: AgentOutcome | null;
  /** In millionths of a dollar. */
  cost: number;
  /** In milliseconds. */
  time: number;
};
/** One command, with what it did. */
export type AuditEntry = {
  /** Its position in the organization's log. */
  seq: number;
  /** Milliseconds since 1970. */
  at: number;
  operation: string;
  by: Author;
  /** `web`, `mcp`, `api`, `cli`, `git`, `run`, or `system`. */
  route: string;
  events: (Event)[];
  /** Other events of the same command are in places you cannot see. */
  hidden: number;
  /** Covers this record and, through `previous`, all before it. */
  hash: string;
  previous: string;
};
/** Who did something, to keep on what they made and show beside it. */
export type Author = {
  member: string;
  /** The program that did it for them. It is then shown as done by that program, and never as written by the person (ACC-11). */
  client?: string | null;
  /** The run it came from (ACC-5). */
  run?: string | null;
};
/** One thing the author was unsure of. */
export type AuthorDoubt = {
  pull: number;
  repo: string;
  /** Counts from 1 on each pull request. */
  n: number;
  kind: DoubtKind;
  text: string;
  origin: Origin;
  by: Author;
  /** Milliseconds since 1970. */
  at: number;
  /** Its author did not say this. No evidence addresses this criterion, and someone said whether that is all right. */
  about?: CriterionOf | null;
  settled?: SettledDoubt | null;
};
/** Someone asked for it to merge as soon as it is ready (PR-15). */
export type Auto = {
  /** With all their limits, because it is still them who merges. For a policy, whoever set it. */
  by: Actor;
  at: number;
  /** Nobody asked, and this policy covers it. */
  under?: UnderPolicy | null;
};
/** One thing that happened, or how one thing stands. */
export type AwayLine = {
  /** What it opens, such as `pull:12`. */
  about: string;
  title: string;
  /** In one sentence of Plumbline's own. */
  what: string;
  /** The answer that was given, in the words of whoever asked. */
  answer?: string | null;
  /** Whoever did it. Absent if nobody did. */
  by?: Author | null;
  /** Milliseconds since 1970. */
  at: number;
};
export type AwayPart = {
  lines: (AwayLine)[];
  /** How many more there are. */
  more: number;
  /** There can be even more, because not everything from so long ago was looked at. */
  at_least?: boolean;
};
export type AwaySpent = {
  /** In millionths of a dollar. */
  cost: number;
  runs: number;
  /** Since the beginning of this day, in milliseconds since 1970, because it is added up by day. */
  since: number;
};
export type Became = "merged" | "open" | "reverted" | "abandoned";
/** The same thing before the change and after it (EV-14). */
export type BeforeAfter = {
  name: string;
  kind: EvidenceKind;
  /** Evidence by its identifier. [`Page::captures`] holds what it is. */
  before?: CapturedSide | null;
  after?: CapturedSide | null;
};
/** Someone with more agents than they keep up with. */
export type BehindSponsor = {
  sponsor: Subject;
  agents: number;
  /** Questions and flags of these agents that have waited for more than a day. */
  waiting: (string)[];
};
export type Better = "first" | "second" | "same";
export type Branch = {
  name: string;
  commit: Oid;
  /** It is where people start, and where pull requests go if nobody says otherwise. */
  default: boolean;
  /** Rules decide what can go into it. */
  protected: boolean;
  /** The outside host that decides what is in it, such as `github.com`, if one does. It can then be neither changed nor protected here. */
  decided_by?: string | null;
  moved_by: Author;
  /** Milliseconds since 1970. */
  moved_at: number;
};
/** What a rule asks of the branches it covers. Several rules can cover one branch, and then all of them hold. */
export type BranchRule = {
  /** The branches it covers: a name, or a pattern such as `release/*`. */
  pattern: string;
  /** Say what it would have refused, and refuse nothing. */
  report_only?: boolean;
  push?: MayPush;
  /** The merge queue is the only way in. */
  queue?: boolean;
  /** Checks that have to pass on exactly the contents the branch would have. */
  checks?: (string)[];
  /** Checks that another service runs and reports, which have to pass on exactly those contents too. */
  reported?: (OutsideCheck)[];
  evidence?: (EvidenceDemand)[];
  /** How many approvals a pull request needs. */
  approvals?: number;
  /** What it asks for as well when a change touches critical code. */
  critical?: CriticalDemand | null;
  review?: ReviewRules;
  /** Left out: squash where merge commits are not allowed, and a merge commit elsewhere. Where several rules say, the one set last counts. */
  method?: Method | null;
  /** No merge commits. */
  linear?: boolean;
  /** Every commit it gains is signed by a member, or by Plumbline for one. */
  signed?: boolean;
  /** Let a push take commits off the branch. */
  allow_rewrite?: boolean;
  allow_delete?: boolean;
  /** Who may merge without the approvals or evidence, or ahead of others in the queue, giving a reason. Nobody can merge without the checks. */
  bypass?: (Subject)[];
};
/** A ticket without its texts, for lists. */
export type Brief = {
  id: string;
  team: string;
  title: string;
  type: string;
  category: Category;
  status: string;
  priority: number;
  assignee?: string | null;
  holder?: string | null;
  labels: (string)[];
  estimate?: number | null;
  start?: string | null;
  due?: string | null;
  project?: string | null;
  milestone?: string | null;
  cycle?: string | null;
  rolled_over: number;
  parent?: string | null;
  /** It can be started now. */
  ready: boolean;
  /** It waits on something unfinished. */
  waiting: boolean;
  /** Not to be started before this time, set on it or on a parent. */
  put_off?: number | null;
  /** How many acceptance criteria it has, and how many are supported by evidence. */
  criteria: number;
  supported: number;
  created_at: number;
  updated_at: number;
  closed_at?: number | null;
  fields: Record<string, unknown>;
};
export type Brought = {
  id: Oid;
  title: string;
  message: string;
  /** As the commit says. Nobody checks this. */
  author: string;
  /** The member who pushed it, if known. */
  pushed_by?: Contributor | null;
  /** Milliseconds since 1970, as the commit says. */
  at: number;
};
/** A limit on money that runs share (G16). Amounts are in millionths of a dollar. */
export type Budget = {
  /** `run:…`, `workflow:…`, `team:…`, `repo:…`, or `org`. */
  id: string;
  place: Scope;
  limit: number;
  spent: number;
  aside: number;
  /** `spent` starts again from nothing after this many milliseconds. Never, if absent. */
  period?: number | null;
  since: number;
};
/** Someone whom the rules name let it through without approvals or evidence. */
export type Bypass = {
  by: Author;
  reason: string;
};
export type CallStep = {
  url: string;
  /** `GET` if left out. */
  method?: string | null;
  headers?: Record<string, string>;
  body?: unknown;
  /** Keep only the status. An answer comes from outside, so a run that keeps one is given no secrets afterwards. */
  ignore_answer?: boolean;
};
export type CameFrom = {
  service: string;
  /** What it is called there. */
  key: string;
  url?: string | null;
  /** When it was written there. Milliseconds since 1970. */
  at: number;
};
export type CancelIn = {
  ticket: string;
  reason: string;
  /** Needed when you hold it. */
  epoch?: number | null;
};
/** A limit on what a token or a run may do, whoever is behind it. */
export type Caps = {
  /** The limit for places not listed in `places`. */
  elsewhere: LevelName;
  places: Record<string, LevelName>;
  /** The only operations allowed: names such as `tickets.claim`, or `tickets.*` for a whole area. Every operation, if left out. */
  operations?: (string)[] | null;
};
export type CaptureSide = "before" | "after";
export type CapturedSide = {
  evidence: string;
  /** The tool, and what it calls the recording. For linking it to a claim. */
  check: string;
  recording: EvidenceRecording;
  commit: Oid;
  current: boolean;
  reported: boolean;
  at: number;
};
/** An object as it is now, small enough to show inside a message. */
export type Card = {
  /** Such as `ticket:k3f9`. */
  object: string;
  /** What it is, in the product's words, such as `Ticket`. */
  kind: string;
  title: string;
  state: string;
  tone: Tone;
  /** Its address in the web app. */
  path: string;
  actions: (CardAction)[];
};
/** Something to do to an object from wherever it is shown. */
export type CardAction = {
  /** The operation, such as `tickets.claim`, and what to give it. */
  op: string;
  label: string;
  input: unknown;
};
/** What one name was before a step and after it. */
export type CaseChange = {
  name: string;
  /** Absent at the start. */
  before?: string | null;
  after: string;
};
export type CaseStep = {
  /** What was done, such as `Take`. */
  action: string;
  changes?: (CaseChange)[];
};
/** A claim with everything known about it on this version. */
export type CatalogProperty = {
  claim: ClaimText;
  state: ClaimState;
  standing: ClaimStanding;
  support: (ClaimSupport)[];
  reviews: (ClaimExamined)[];
  /** How it stood on the main branch, newest first. */
  history: (ClaimPoint)[];
  /** It was better supported before. */
  weaker: boolean;
  /** Something was linked to it and gives no current result any more. */
  stopped: boolean;
};
/** The fixed categories. A team's own statuses each belong to one (PLAN-1). */
export type Category = "triage" | "backlog" | "not_started" | "in_progress" | "in_review" | "done" | "cancelled" | "duplicate";
export type Cause = {
  pull: number;
  title: string;
  by: Author;
};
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
/** A change that a run made, and what became of it. */
export type ChangeByRun = {
  /** Such as `pull:12`. */
  subject: string;
  place: Scope;
  run: string;
  workflow: string;
  /** The version of the workflow. */
  version: number;
  agent?: string | null;
  agent_version?: number | null;
  became: Became;
  /** How often a reviewer asked for changes. */
  sent_back: number;
  /** About how long people spent on it, in milliseconds, going by when they did something. */
  human: number;
  /** When each of them last did something. */
  seen?: Record<string, number>;
  at: number;
};
export type ChangeImpact = {
  effects: (ImpactEffect)[];
  /** What stands in the way of taking it back: stored data, what was sent outside, and later changes, each found, not found, or not known. None of it says that taking it back is safe. */
  obstacles: (RevertObstacle)[];
  /** The same in one word. `obstacles` says more. */
  revert: RevertInAWord;
  /** Repositories, services and teams it is likely to affect. */
  affected: (AffectedPlace)[];
};
/** What a change does, as far as reading it tells (EV-21). */
export type ChangeKind = "public_interface" | "stored_data" | "permissions" | "dependencies" | "configuration" | "cost" | "critical_code";
/** A change of a goal that someone wants. */
export type ChangeOfDirection = {
  id: string;
  project: string;
  kind: DirectionKind;
  /** What the goal becomes. Empty unless it becomes another. */
  goal: string;
  /** In the words of whoever wants it. Those who work on it are told. */
  why: string;
  state: DirectionState;
  by: Author;
  at: number;
  seq: number;
  /** The log position at which someone last altered what is to happen. */
  edited: number;
  /** Tickets to create. */
  new: (NewTicket)[];
  /** The tickets that were created. */
  made: (string)[];
  goal_done?: DirectionAgreedBy | null;
  new_done?: DirectionAgreedBy | null;
  /** The log position at which someone first agreed. Tickets from after that are not part of it. */
  begun?: number | null;
  origin: Origin;
};
/** A commit in the list of what changed. */
export type ChangeOfPart = {
  commit: Oid;
  title: string;
  at: number;
  /** The pull request that brought it. */
  brought?: Included | null;
};
/** How much can go wrong with a change, as far as what it touches tells. */
export type ChangeRisk = "low" | "medium" | "high";
export type ChangeSide = "before" | "after";
/** A file that differs between two versions. */
export type Changed = {
  path: string;
  /** Where it was, if it moved. */
  moved_from?: string | null;
  /** Absent if the file is new. */
  before?: What | null;
  /** Absent if the file is gone. */
  after?: What | null;
  /** The same for the same contents, wherever they are. Absent like `before` and `after`. */
  id_before?: Oid | null;
  id_after?: Oid | null;
  /** Absent if it is not text, or there were too many files to count. */
  lines_added?: number | null;
  lines_removed?: number | null;
  kind: FileKind;
  /** What it changes of the code that the target branch marks as critical, with the reasons. */
  critical: (TouchedCode)[];
};
/** A piece of code that changed (EV-12, EV-13). */
export type ChangedCode = {
  path: string;
  name?: string | null;
  /** Its lines now. If it is gone, its lines before. */
  from: number;
  to: number;
  changed: ((unknown)[])[];
  added: number;
  removed: number;
  gone: boolean;
  /** Why it is worth reading. */
  reasons: (PickReason)[];
  /** Checks that ran its changed lines, where the tool says which, and otherwise the name of the tool that measured it. */
  ran_by: (string)[];
  /** The claims those checks are evidence for. */
  claims: (string)[];
  /** Nothing says whether anything runs it. */
  unknown: boolean;
  /** The check that this piece itself is, if it ran. */
  check?: string | null;
};
/** Lines of a file, in one version of the pull request. */
export type ChangedLinesAt = {
  path: string;
  side: ChangeSide;
  /** Counts from 1. */
  from: number;
  to: number;
  /** The last commit of the pull request when they were looked at. */
  head: Oid;
};
export type Changes = {
  files: (FileChange)[];
  /** How many files changed in all, if not all are listed. */
  total: number;
};
export type Channel = {
  id: string;
  kind: ChannelKind;
  /** Empty for direct messages, which are called after who is in them. */
  name: string;
  /** What it is for. */
  purpose: string;
  /** What is going on now. */
  topic: string;
  created_by: Author;
  created_at: number;
  /** Nothing can be added while it is archived. */
  archived: boolean;
  /** Messages go after this many days. The organization's own setting applies too, and the shorter of the two counts. */
  keep_days?: number | null;
  /** The shortest time of the organizations it is shared with. */
  partner_days?: number | null;
  /** For direct messages: whom it was opened for, with whoever opened it. */
  between?: (string)[];
  /** For direct messages: who answers for the agents in it, and so reads it too (CHAT-17). */
  sponsors?: (SponsorHere)[];
  /** An agent in it got another sponsor, so it goes on in a new conversation. This one can only be read, and not by the agent. */
  over?: boolean;
};
export type ChannelFound = {
  id: string;
  kind: ChannelKind;
  /** Empty for direct messages, which are called after who is in them. */
  name: string;
  /** What it is for. */
  purpose: string;
  /** What is going on now. */
  topic: string;
  created_by: Author;
  created_at: number;
  /** Nothing can be added while it is archived. */
  archived: boolean;
  /** Messages go after this many days. The organization's own setting applies too, and the shorter of the two counts. */
  keep_days?: number | null;
  /** The shortest time of the organizations it is shared with. */
  partner_days?: number | null;
  /** For direct messages: whom it was opened for, with whoever opened it. */
  between?: (string)[];
  /** For direct messages: who answers for the agents in it, and so reads it too (CHAT-17). */
  sponsors?: (SponsorHere)[];
  /** An agent in it got another sponsor, so it goes on in a new conversation. This one can only be read, and not by the agent. */
  over?: boolean;
  joined: boolean;
  /** How many are in it, people and agents. */
  members: number;
  /** When something was last said there. 0 for never. */
  last_at: number;
};
export type ChannelKind = "public" | "private" | "direct";
export type ChannelLine = {
  channel: Channel;
  name: string;
  /** For direct messages, the others. */
  with: (Writer)[];
  /** How many messages you have not seen, leaving out muted ones. */
  unread: number;
  /** How many of them are meant for you. */
  mentions: number;
  muted: boolean;
  bots_muted: boolean;
  last_at: number;
  favorite: boolean;
  /** The section of yours that it is in. */
  section?: string | null;
  /** Since when something there waits for you to read it, if that is more than a month ago. You could leave. */
  unread_since?: number | null;
};
export type ChannelMember = {
  author: Writer;
  level: LevelName;
  /** The team they are here through. */
  team?: string | null;
  presence?: PresenceNow | null;
};
export type ChannelSection = {
  id: string;
  name: string;
};
/** A pass or fail result about exact contents. Every result is kept, so a check that failed and then passed on the same contents can be recognised as unreliable (MQ-5, CI-8). */
export type Check = {
  contents: RepoContents;
  name: string;
  state: CheckState;
  /** In order. */
  results: (CheckResult)[];
  /** The workflow and version that defines it, or absent for a reported one. */
  workflow?: (unknown)[] | null;
  run?: string | null;
  /** The outside service that reported it (CI-19). Shown as reported, always. */
  reported_by?: string | null;
  /** Where that service says more. */
  link?: string | null;
};
/** Something a result takes for granted (EV-7). */
export type CheckAssumption = {
  kind: AssumedKind;
  what: string;
};
export type CheckEnded = "passed" | "failed" | "undecided";
export type CheckGiven = "ready" | "nothing" | "off" | "not_for_queue";
/** The only files a check could read, and what was in them (EV-9). */
export type CheckInputs = {
  paths: (string)[];
  hash: string;
};
export type CheckRepeat = {
  id: string;
  ended: CheckEnded;
  retry: boolean;
  at: number;
};
export type CheckReportState = "running" | "passed" | "failed";
export type CheckResult = {
  /** The run that gave it. Absent for a result reported by another service. */
  run?: string | null;
  attempt: number;
  passed: boolean;
  at: number;
};
/** One result of a check, as it is shown. */
export type CheckShown = {
  /** `batch.number`, which stays the same. */
  id: string;
  check: string;
  tool: string;
  version?: string | null;
  /** What the tool calls it. With the tool, this is the check's identity from version to version. */
  name: string;
  kind: EvidenceKind;
  ended: CheckEnded;
  /** Why it failed or is undecided. */
  why?: string | null;
  /** Exactly what was proved or tested, in the tool's own language. */
  statement?: string | null;
  /** What bounds the result. */
  limits?: (string)[];
  cases?: number | null;
  /** Distinct states explored. */
  states?: number | null;
  /** It did not look at every case within its limits. */
  partial?: boolean;
  /** How cases were made. */
  generated?: string | null;
  /** Repeats the same cases. */
  seed?: string | null;
  assumes?: (CheckAssumption)[];
  counterexample?: FailingCase | null;
  measured?: (MeasuredThing)[];
  findings?: (ScanFinding)[];
  /** How many there were, when only some are listed. */
  all_findings?: number | null;
  recording?: EvidenceRecording | null;
  place?: CodePlace | null;
  /** Claims it is meant for, by their identifiers. That is a proposal, for a reviewer to accept. */
  claims?: (string)[];
  /** What this kind of check and its result can establish. It may still not count, see `why_not`. */
  strength: EvidenceStrength;
  says?: CheckStatement | null;
  source: EvidenceSource;
  by: Author;
  at: number;
  commit: Oid;
  /** It was made from the exact version shown, or from inputs shown to be the same (G6). */
  current: boolean;
  /** Current because its inputs are the same, though it ran on another version. */
  same_inputs: boolean;
  /** It was made from the files as they would be once this change is merged. */
  together: boolean;
  /** It describes the change's own version, and counts for the one the merge queue tested, because a run does not repeat it (MQ-2). */
  carried?: boolean;
  /** It failed on these contents, and a retry within the limit passed. */
  after_retry: boolean;
  /** The same contents gave different results. */
  inconsistent: boolean;
  /** Every result on these contents, oldest first, when there were several. */
  repeats: (CheckRepeat)[];
  kept_for?: string | null;
};
export type CheckState = "running" | "passed" | "failed" | "none";
export type CheckStatement = {
  /** In the language of the tool or the code. */
  text: string;
  path?: string | null;
  line?: number | null;
  /** How many random cases it tries, when the code says so. */
  cases?: number | null;
  /** It says that a property holds for cases that a tool makes up. */
  property?: boolean;
};
export type CheckWarning = {
  id: string;
  kind: WeakenedKind;
  path: string;
  line?: number | null;
  /** The test, theorem or setting it is about. */
  about: string;
  before?: string | null;
  after?: string | null;
  accepted?: SaidAbout | null;
};
export type Choice = {
  text: string;
} | "here" | "there";
/** Someone looked at one version and says that a claim holds (EV-4, reviewed). */
export type ClaimExamined = {
  repo: string;
  claim: string;
  id: string;
  tree: Oid;
  commit: Oid;
  /** False when they found that it does not hold. */
  holds: boolean;
  said: SaidAbout;
  /** The claim's words they looked at, as a hash. */
  of: string;
  counts: boolean;
  /** It describes the change's own version, and counts for the one the merge queue tested (MQ-2). */
  carried?: boolean;
  why_not?: WhyNotCounted | null;
};
/** A check is evidence for a claim. */
export type ClaimMatch = {
  repo: string;
  claim: string;
  /** The tool and what it calls the check, such as `Kani/proofs::a_cap_holds`. */
  check: string;
  /** What the check states, in plain language. */
  reading: string;
  /** It is about a model, and not about the code itself (EV-6). */
  model: boolean;
  /** Checks that run the code against the model. */
  tied_by?: (string)[];
  by: Author;
  at: number;
  origin: Origin;
  accepted?: AcceptedMatch | null;
};
/** How a claim stood on the main branch from one moment on (EV-23). */
export type ClaimPoint = {
  repo: string;
  claim: string;
  seq: number;
  at: number;
  commit: Oid;
  standing: ClaimStanding;
};
/** A claim that a check is linked to. */
export type ClaimShown = {
  claim: ClaimText;
  link: ClaimMatch;
};
/** Where a claim comes from (EV-3). */
export type ClaimSource = {
  ticket: {
  ticket: string;
  criterion: string;
};
} | {
  repository: {
  paths: (string)[];
};
} | {
  author: {
  on: string;
};
} | {
  reviewer: {
  on: string;
};
};
/** The first line about a claim (EV-4), as the rule in `rules::evidence` gives it. */
export type ClaimStanding = {
  /** Current evidence says that it does not hold. */
  failing: boolean;
  /** The strongest that counts. `asserted` when nothing does. */
  strength: EvidenceStrength;
  supported: boolean;
  /** An independent reviewer accepted that the evidence matches the claim. */
  matched: boolean;
};
/** What happened to a claim in one repository. Kept apart from the claim, because the claims of a ticket live with the ticket. */
export type ClaimState = {
  repo: string;
  claim: string;
  /** The author disagrees with it. It still counts (EV-3). */
  disputed?: SaidAbout | null;
  /** It no longer counts. */
  withdrawn?: SaidAbout | null;
  wanted?: WantedEvidence | null;
};
/** A check that is linked to a claim, with its result. */
export type ClaimSupport = {
  link: ClaimMatch;
  state: MatchState;
  /** The accepted match comes from an earlier change. */
  carried: boolean;
  /** Absent when the check has given no result yet. */
  result?: CheckShown | null;
  /** It is about a model. */
  model: boolean;
  /** Something that ran ties the model to the code. */
  tied: boolean;
  counts: boolean;
  /** Someone accepted this report against the claim. */
  against: boolean;
  why_not?: WhyNotCounted | null;
};
/** A claim, wherever it is kept. */
export type ClaimText = {
  id: string;
  text: string;
  from: ClaimSource;
  /** Whoever added it. Absent for a ticket's. */
  by?: Author | null;
};
export type Claims = {
  supported: number;
  failing: number;
  /** Nothing speaks for them or against them yet. */
  open: number;
};
/** How claims stand on one pull request. For a ticket, only those that are its criteria. */
export type ClaimsOfChange = {
  /** Such as `pull:12`. */
  on: string;
  repo: string;
  /** One sentence about all of these claims. */
  summary: string;
  claims: (JudgedClaim)[];
  /** Claims of tickets that you cannot see. They count all the same. */
  claims_not_shown: number;
};
export type CodeLine = {
  /** Its number before the change. Absent for a new line. */
  before?: number | null;
  after?: number | null;
  text: string;
};
export type CodePlace = {
  path: string;
  line?: number | null;
};
export type CoinedTerm = {
  term: string;
  meaning: string;
  /** The message that used it first, and who wrote that. */
  first: string;
  by: Author;
  /** The person who corrected the explanation. Otherwise a model wrote it. */
  corrected_by?: Author | null;
};
export type CommitView = {
  id: Oid;
  /** The first line of its message. */
  title: string;
  /** The rest of its message. */
  body: string;
  author: Person;
  /** Who put it where it is, if it was not the author. */
  committer?: Person | null;
  parents: (Oid)[];
};
export type ComparedTask = {
  /** The run that did this task in the past. */
  past: string;
  /** How the task begins. */
  task: string;
  first: Attempted;
  second: Attempted;
  judged?: Judgement | null;
};
/** Everything that one version did. */
export type ComparedTotal = {
  done: number;
  partly: number;
  failed: number;
  /** In millionths of a dollar. */
  cost: number;
  /** In milliseconds. */
  time: number;
};
export type ComparisonLine = {
  id: string;
  first: number;
  second: number;
  tasks: number;
  by: Author;
  at: number;
};
/** How the versions compare at one thing, task by task. */
export type ComparisonMeasure = {
  /** On how many tasks the first version was better, the second, and neither. */
  first: number;
  second: number;
  same: number;
  verdict: ComparisonVerdict;
};
export type ComparisonPair = {
  /** The run that did this task in the past. */
  past: string;
  /** The rehearsals by the first and by the second version. */
  first: string;
  second: string;
  /** What a person said about it, which counts instead of how the agents say it went. */
  judged?: Judgement | null;
};
export type ComparisonVerdict = "second" | "too_few" | "not_clear" | "first";
/** What the catalog shows of each. */
export type Component = {
  /** Its name if it is built in, and the workflow's identifier otherwise. */
  id: string;
  name: string;
  about: string;
  built_in: boolean;
  version: number;
  /** Where it is kept, unless it is built in. */
  place?: Scope | null;
  /** It can be put in another workflow as a step, with `uses`. */
  as_step: boolean;
};
export type ComponentUser = {
  workflow: string;
  name: string;
  /** The versions of the component that its steps name. Empty if it always runs the newest. */
  versions: (number)[];
};
/** An edit that could not be combined with what others did meanwhile. Neither is lost. */
export type Conflict = {
  id: string;
  ticket: string;
  team: string;
  /** The field, or `link` for a link that would close a circle. */
  field: string;
  /** What the edit made offline says. */
  theirs: unknown;
  /** Who made it. */
  by: Author;
  at: number;
  /** Why it was held back. */
  why: string;
  origin: Origin;
};
/** Some lines of a file, in order. */
export type ConflictPart = {
  same: string;
} | {
  open: {
  before: string;
  here: string;
  there: string;
};
};
export type ConflictWhy = "lines" | "not_text" | "deleted_here" | "deleted_there" | "moved_apart" | "in_the_way" | "kind";
/** A connected program as it is shown. */
export type ConnectedProgram = {
  id: string;
  name: string;
  /** The host it belongs to. Absent for a program on the person's own machine. */
  host?: string | null;
  member: string;
  /** What it is limited to. */
  caps: Caps;
  /** Milliseconds since 1970, as are the others. */
  created: number;
  /** To within five minutes. Absent if it has not been used in the last hour or so. */
  last_used?: number | null;
  ends?: number | null;
};
/** What can be seen of a connection. Its key and its secret cannot be read back by anyone. */
export type Connection = {
  /** Its short name, as in `@sentry.get_issue` and `connection:sentry`. */
  id: string;
  /** Which kind of service it is, such as `sentry`. */
  service: string;
  name: string;
  /** Where it is reached. Nothing for email. */
  address?: string | null;
  tools: (ConnectionTool)[];
  has_key: boolean;
  /** Only those who can read the connection can read what is in the service. Agents may then tell it what all of them can read. If not, a run that read something that is not public can tell it nothing. */
  inside: boolean;
  connected_by: Author;
  at: number;
  /** The last time it sent something, if it ever did. */
  heard_at?: number | null;
  /** The last time an agent used one of its tools. */
  used_at?: number | null;
  /** The last thing that went wrong with it, in words, until it works again. */
  trouble?: string | null;
};
export type ConnectionTool = {
  name: string;
  about: string;
  /** It changes something there. For an MCP server, this is what the server says. */
  changes: boolean;
  /** Agents can use it. */
  allowed: boolean;
  /** The server describes it differently than when it was allowed, so that has to be done again. */
  differs?: boolean;
  /** What it takes, as a JSON schema. */
  input: unknown;
};
export type ConsideredEvent = {
  id: string;
  workflow: string;
  place: Scope;
  /** The log position of the event. */
  seq: number;
  at: number;
  /** The event as conditions saw it. */
  event: unknown;
  outcome: EventOutcome;
  /** The run that led to the event, if one did. */
  from?: string | null;
  /** The run started from it later, on purpose. */
  replayed?: string | null;
};
/** Someone who made commits of a change, and the run they made them in. */
export type Contributor = {
  member: string;
  run?: string | null;
  /** Who asked them to. */
  asked_by?: string | null;
};
/** One workflow made of a pipeline, or a part of one. */
export type ConvertedPipeline = {
  /** What to call its file, such as `test.toml`. */
  file: string;
  name: string;
  /** The workflow as text. */
  text: string;
  notes: (PipelineNote)[];
};
export type Copied = {
  ticket: Ticket;
  blocked_by: (string)[];
  /** Links that hold nothing up: the kind, and the other ticket. */
  relations: ((unknown)[])[];
};
/** An approval, and whether it counts. */
export type Counted = {
  review: number;
  by: Author;
  /** Why it does not count for at least one rule. Absent if it counts for all. */
  not?: Discounted | null;
  /** They asked for the work or sponsor it. */
  asked_for_it: boolean;
};
/** Work of an agent, or that one could take. */
export type Covered = {
  /** `ticket:ID` or `run:ID`. */
  about: string;
  title: string;
  place: Scope;
  /** The agent that is on it. Absent for a workflow that no agent owns, and for a ticket that nobody has. */
  member?: string | null;
  /** It goes on now. Otherwise it only waits for an agent to take it. */
  now: boolean;
  /** It takes effect at once, because you manage the place, started it, or answer for the agent. Otherwise someone who manages the place is asked. */
  yours: boolean;
};
/** What can be set on a ticket, whether new or not. What is left out stays as it is. */
export type CreateIn = {
  team: string;
  title: string;
  description?: string | null;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority?: number | null;
  /** A member's identifier. Someone who only assigns a ticket does not hold it. */
  assignee?: string | null;
  /** All of its labels. */
  labels?: (string)[] | null;
  estimate?: number | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  project?: string | null;
  milestone?: string | null;
  cycle?: string | null;
  /** Repositories the work is in. */
  repositories?: (string)[] | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs?: (string)[] | null;
  /** The team's own fields. `null` clears one. */
  fields?: Record<string, unknown> | null;
  /** All of its acceptance criteria, one sentence each. Those whose words do not change keep their evidence. */
  criteria?: (string)[] | null;
  /** What the ticket asks of its criteria before it is done. */
  proof?: Proof | null;
  /** Accepted but not wanted yet, so not ready. */
  backlog?: boolean;
  /** Tickets that have to finish before this one can start. */
  blocked_by?: (string)[];
  /** The ticket this is a part of. */
  parent?: string | null;
  /** The ticket someone was working on when they found this. Worked out from what you hold if left out. */
  found_while?: string | null;
  /** It has nothing to do with the ticket you hold. */
  unrelated?: boolean;
  /** Yours alone for this many hours, then removed, leaving a line on the parent, which it needs. For an agent's own steps. */
  temporary_hours?: number | null;
};
export type CredentialAllowed = {
  by: Author;
  at: number;
  /** Why it does no harm, such as that it was replaced. */
  reason: string;
};
/** A credential in one of the objects of a repository. */
export type CredentialAt = {
  /** The same wherever the same credential is. */
  id: string;
  /** What it is, as in "an AWS access key". */
  kind: string;
  /** The file, commit or tag it is in. */
  object: Oid;
  line: number;
};
/** One thing that has to be true for the ticket to be done. It becomes a claim on the pull request that addresses it (TKT-3). */
export type Criterion = {
  id: string;
  text: string;
  /** Current evidence supports it (EV-4). */
  supported?: boolean;
  /** An independent reviewer accepted that the evidence matches it (EV-26). */
  accepted?: boolean;
};
/** An acceptance criterion of a ticket. */
export type CriterionOf = {
  ticket: string;
  criterion: string;
};
/** A mark where it is in one version of a file. */
export type CriticalCode = {
  path: string;
  reason: string;
  /** The name that is marked, if it is one. */
  symbol?: string | null;
  /** The whole file, if absent. */
  lines?: LineRange | null;
};
/** What a change to code marked critical needs on top (CODE-10). */
export type CriticalDemand = {
  /** This many approvals, if the rule does not ask for more anyway. */
  approvals?: number;
  /** Evidence of this strength or more for the critical code that changes. */
  evidence?: Strength | null;
};
export type CriticalMark = {
  line: number;
  /** Which files, as in a file of owners. */
  pattern: string;
  part: MarkedPart;
  reason: string;
};
export type CriticalPart = {
  shown: (CriticalPiece)[];
  lines_not_shown: number;
  files_not_shown: number;
  /** All other pieces, for adding one. */
  others: (ChangedCode)[];
  /** What readers took away. */
  hidden: (PickedCode)[];
};
/** A piece to read here, with its text. */
export type CriticalPiece = {
  path: string;
  name?: string | null;
  /** Its lines now. If it is gone, its lines before. */
  from: number;
  to: number;
  changed: ((unknown)[])[];
  added: number;
  removed: number;
  gone: boolean;
  /** Why it is worth reading. */
  reasons: (PickReason)[];
  /** Checks that ran its changed lines, where the tool says which, and otherwise the name of the tool that measured it. */
  ran_by: (string)[];
  /** The claims those checks are evidence for. */
  claims: (string)[];
  /** Nothing says whether anything runs it. */
  unknown: boolean;
  /** The check that this piece itself is, if it ran. */
  check?: string | null;
  /** The old and new lines, one stretch after the other. */
  lines: (CodeLine)[];
  /** It is longer than what is shown. */
  cut: boolean;
  /** Who added it here, if a reader did. */
  added_by?: SaidAbout | null;
};
/** A page that a repository brings along to show some of its evidence. */
export type CustomView = {
  /** The file it is in, on the main branch. */
  path: string;
  html: string;
};
/** Repeating cycles (PLAN-5). */
export type CyclePlan = {
  /** The first day of a cycle. Those after follow without a gap. */
  first_day: string;
  /** 1 to 8. */
  weeks: number;
  /** How much fits, in estimates, or in tickets where they have none. */
  capacity?: number | null;
};
/** A cycle and how it stands. */
export type CycleStanding = {
  /** Such as `core-12`. */
  id: string;
  team: string;
  number: number;
  /** The first day, `YYYY-MM-DD`. */
  start: string;
  /** The last day. */
  end: string;
  /** How much fits, in estimates, or in tickets where they have none. */
  capacity?: number | null;
  ended?: Ended | null;
  is_current: boolean;
  /** Tickets in it, without cancelled ones and duplicates. */
  tickets: number;
  finished: number;
  /** The work in it, in estimates, where a ticket without one counts as 1. */
  planned: number;
  finished_work: number;
};
export type Decision = {
  id: string;
  question: string;
  options: (PollChoice)[];
  /** The option that whoever asks would take, counted from 0. */
  recommended?: number | null;
  /** Who should answer. With nobody named, anyone with write access. */
  ask: (string)[];
  /** Whom it waits on although anyone who can write may answer. */
  told?: (string)[];
  /** Only a person can answer it, with their own sign-in. */
  needs_person: boolean;
  deadline?: number | null;
  on_silence: Silence;
  asked_by: Author;
  asked_at: number;
  conversation: string;
  message: string;
  place: Scope;
  /** What the answer affects: a ticket, a pull request, a run. */
  about: (string)[];
  /** The run and step that wait for it. */
  run?: string | null;
  step?: string | null;
  /** An earlier decision that this one replaces. */
  instead_of?: string | null;
  /** A person asked again what was settled before, so only a person settles it now. */
  asked_again?: boolean;
  /** What the options would do, for those that say so. */
  would?: (DecisionWould)[];
  /** It was settled by a standing answer, and nobody was asked. */
  settled?: DecisionSettled | null;
  state: Outcome;
  /** The option that was chosen, or taken when nobody answered. */
  chosen?: number | null;
  closed_by?: Author | null;
  closed_at?: number | null;
  comment?: string;
};
/** One operation, done once with each of these inputs. */
export type DecisionDoes = {
  /** Such as `tickets.cancel`. */
  operation: string;
  /** What it is given each time. 1 to 100. */
  inputs: (unknown)[];
};
export type DecisionOut = {
  decision: Decision;
  /** Whether you can answer it now. */
  can_answer: boolean;
  asked_by: Writer;
  closed_by?: Writer | null;
  /** Whose standing answer settled it, if one did. */
  settled_by?: Writer | null;
  /** You have answered this kind of question the same way several times. This would settle it from now on. Set it with `decisions.set_standing`, with these limits or your own. */
  offer?: StandingOffer | null;
};
/** The standing answer that settled a question. */
export type DecisionSettled = {
  answer: string;
  version: number;
  /** The person whose answer it is. */
  set_by: string;
};
export type DecisionTouch = {
  /** Such as `ticket:k3f9`. */
  about: string;
  place: Scope;
  /** It is not there yet, so `about` only says what kind of thing it would be. */
  is_new?: boolean;
};
/** What came of trying what an option would do. This is Plumbline's own finding. */
export type DecisionWould = {
  /** The option, counted from 0. */
  option: number;
  operation: string;
  /** What it would change or make. None if it could not be worked out, because whoever asks may not do it now. */
  touches?: (DecisionTouch)[] | null;
  /** It would accept something from outside. */
  accepts?: boolean;
};
/** What kind of thing a name stands for. */
export type Defines = "function" | "method" | "type" | "interface" | "alias" | "module" | "constant" | "variable" | "field" | "macro" | "theorem";
export type Definition = {
  name: string;
  kind: Defines;
  /** What it is inside of, such as the class of a method. */
  inside: string;
  line: number;
};
export type DelayCause = {
  chain: {
  category: Category;
  behind: number;
};
} | {
  elsewhere: number;
} | {
  project: {
  early?: string | null;
  late?: string | null;
};
};
/** A repository that can still be brought back. */
export type DeletedView = {
  repo: string;
  name: string;
  by: Author;
  /** Milliseconds since 1970, as is the other. */
  at: number;
  /** Until when it can be restored. */
  until: number;
};
export type Deletion = "started" | {
  needs_owner: (string)[];
};
/** One thing that happened, for one address. */
export type Delivery = {
  /** Sent as `webhook-id`, and the same each time this is sent. */
  id: string;
  address: string;
  /** The kind of event, such as `ticket.closed`. */
  kind: string;
  place: Scope;
  /** Exactly what is sent. */
  body: string;
  state: DeliveryState;
  /** Milliseconds since 1970. */
  created: number;
  /** When it is sent next, if it is. Milliseconds since 1970. */
  next?: number | null;
  /** The latest 20. */
  attempts: (Attempt)[];
  /** How often it has failed since it was made or last repeated. */
  failures: number;
};
export type DeliveryState = "delivered" | "waiting" | "failed";
export type Dependency = {
  ecosystem: Ecosystem;
  name: string;
  version: string;
  /** Asked for by the repository itself, and not only by another package. Absent if its files do not say. */
  direct?: boolean | null;
  /** As the package says, such as `MIT OR Apache-2.0`. Absent if it is not known. */
  license?: string | null;
  /** The files that name it. */
  files: (string)[];
};
export type DeployIfUnhealthy = "roll_back" | "pause";
export type DeployPolicy = {
  /** Only versions that are on one of these branches, such as `main` or `release/*`. Any, if empty. */
  branches?: (string)[];
  /** How many people have to approve each deployment. */
  approvals?: number;
  /** The members who can approve. Everyone who manages the place, if empty. */
  approvers?: (string)[];
  /** Whoever asked for a deployment can also approve it. */
  own?: boolean;
  /** Keep older deployments in line when a newer one arrives, instead of withdrawing them. */
  keep_older?: boolean;
  /** People depend on what runs here, so when a deployment fails, that is the first thing whoever manages the place sees on Now. If this is not said, it is so for a target named `production`. */
  production?: boolean | null;
};
/** Somewhere that software runs, such as production. */
export type DeployTarget = {
  /** No other target ever has it, also not one of the same name later. Empty for one from before there were ids, until something needs it. */
  id?: string;
  place: Scope;
  name: string;
  /** Where it can be seen. */
  url?: string | null;
  policy: DeployPolicy;
  /** The deployment that is running there. */
  live?: string | null;
  /** The one that has the target to itself now. */
  busy?: string | null;
  /** In words, if what runs there is not certain. */
  note?: string;
};
export type Deployment = {
  id: string;
  place: Scope;
  target: string;
  state: DeploymentState;
  /** In words, what it waits for or why it ended. */
  note?: string;
  /** Why it went back, or did not finish. */
  reason?: string;
  /** The run and the step that asked for it. */
  run: string;
  at: number;
  step: string;
  workflow: string;
  version: number;
  name: string;
  contents: RepoContents;
  /** The person or agent behind it. */
  asked_by: Author;
  /** The parts it goes out in, in percent. */
  parts: (number)[];
  /** How many of them are out and healthy. */
  done: number;
  /** What it does next, unless something is being done. */
  next: DeploymentPhase;
  /** Not before then. */
  not_before?: number | null;
  /** The run that carries out the current part. */
  doing?: string | null;
  /** Every run that it started, in order. */
  runs?: (DeploymentRun)[];
  urgent: boolean;
  approvals?: (DeploymentApproval)[];
  /** What was live when this one began, and what it can go back to. */
  previous?: string | null;
  created_at: number;
  created_seq: number;
  began_at?: number | null;
  live_at?: number | null;
  ended_at?: number | null;
  /** Since when it is paused because something failed. Absent when it goes on. */
  failed_at?: number | null;
  /** What the steps before it gave, for its commands. Going back to it needs the same again. */
  given: unknown;
};
export type DeploymentApproval = {
  by: Author;
  at: number;
  approved: boolean;
  why?: string;
};
export type DeploymentPhase = "part" | "health" | "back";
/** A pull request that a version contains, named as events name it. Only what the reader can see. */
export type DeploymentPull = {
  pull: string;
  /** The tickets that it closed. */
  tickets: (string)[];
};
export type DeploymentRun = {
  run: string;
  phase: DeploymentPhase;
  percent: number;
};
export type DeploymentState = "in_progress" | "paused" | "live" | "rolling_back" | "rolled_back" | "failed" | "waiting" | "approval" | "replaced" | "rejected" | "withdrawn";
export type Device = {
  device: string;
  /** What the browser says it is. */
  name: string;
  created: number;
  /** To within five minutes. */
  last_used: number;
  /** Signed in through this organization, and good only there. */
  only?: string | null;
  /** The one you are asking from. */
  this: boolean;
};
/** Which side decides. */
export type Direction = "from" | "to";
export type DirectionAgreedBy = {
  by: Author;
  at: number;
};
export type DirectionKind = "new_goal" | "stop" | "go_on";
/** A change of direction, and what it means for each ticket that the reader can see. */
export type DirectionOut = {
  direction: ChangeOfDirection;
  /** What the project is called, and what its goal is now. */
  project: string;
  goal_now: string;
  tickets: (TicketAffected)[];
  /** Other tickets it is about, which the reader cannot see and which are not private. */
  hidden: number;
  /** The reader can alter what is to happen. */
  can_edit: boolean;
  /** The reader may change the goal itself. */
  may_change_goal: boolean;
  /** The reader may create the new tickets. */
  may_create: boolean;
  /** How many parts would happen if the reader agreed now. The goal and the new tickets count as one each. */
  yours: number;
  /** How many would wait for someone else. */
  others: number;
  /** Send this back to agree to exactly what is here. */
  seen: DirectionSeen;
  /** Its words came from outside, and nobody here has accepted them. */
  untrusted: boolean;
};
/** Everything someone was shown. Send it back as it came to agree to exactly that. */
export type DirectionSeen = {
  /** What is to happen, as of its last edit. */
  direction: number;
  /** The goal as it is now. */
  goal: number;
  tickets: Record<string, TicketShown>;
};
export type DirectionState = "agreed" | "dropped" | "open" | "partly";
/** Why an approval does not count. */
export type Discounted = "no_write" | "contributed" | "took_part" | "related" | "sponsor_contributed" | "agent" | "same_sponsor" | "asked" | "outdated";
export type DismissedAs = {
  by: Author;
  at: number;
  /** Why it does no harm here. */
  reason: string;
};
export type Doc = {
  id: string;
  /** The team or project it belongs to, such as `team:core`. Its readers can read it. */
  place: Scope;
  title: string;
  /** Markdown. A reference such as `#k3f9a`, `pull:12` or `@name` is shown as a link with its current title and state. */
  text: string;
  /** How many edits its text has had. */
  version: number;
  marks: (Marked)[];
  created_by: Author;
  created_at: number;
  changed_by: Author;
  changed_at: number;
  /** Since when it is put away. */
  archived_at?: number | null;
  origin: Origin;
};
/** A document in a list. */
export type DocBrief = {
  id: string;
  title: string;
  place: Scope;
  changed_by: Author;
  changed_at: number;
  open_comments: number;
  archived: boolean;
};
export type DocComment = {
  id: string;
  document: string;
  place: Scope;
  /** The words it was made on, as they were then. Nothing if it is on the whole document. */
  quote?: string | null;
  by: Author;
  at: number;
  text: string;
  replies: (DocReply)[];
  resolved?: Settled | null;
  origin: Origin;
};
/** One edit of a document's text. */
export type DocEdit = {
  document: string;
  /** The version it led to. */
  version: number;
  place: Scope;
  by: Author;
  at: number;
  puts: (Put)[];
  origin: Origin;
};
export type DocHit = {
  page: string;
  title: string;
  section: string;
  /** The first line that has one of the words. */
  line: string;
};
export type DocPage = {
  /** Pass it to `docs.read`. */
  page: string;
  title: string;
  about: string;
};
export type DocReply = {
  by: Author;
  at: number;
  text: string;
  origin: Origin;
};
/** What a part does, in plain words. */
export type Does = {
  text: string;
  written_by: WrittenBy;
  /** Who wrote it for the map, and when. Absent for what the code itself says. */
  by?: Author | null;
  at?: number | null;
  model?: string | null;
  /** The version of the code it describes. For the words of the code, that of the map. */
  commit: Oid;
  /** The file and line that says it, or the folder that it describes. */
  path: string;
  line?: number | null;
  /** The code changed since it was written, so it may no longer be right. */
  out_of_date: boolean;
};
/** How a repository is doing, at the head of its default branch. */
export type Doing = {
  commit: Oid;
  /** The first line of the message of that commit. */
  title: string;
  /** When the branch last moved, in milliseconds since 1970. */
  changed_at: number;
  /** The checks that failed on exactly these files, by name. Checks that did not run are not here. */
  failing: (string)[];
  /** How many pull requests are open, counted up to 100. */
  open_pulls: number;
};
export type Door = {
  id: string;
  place: Scope;
  kind: DoorKind;
  state: DoorState;
  name: string;
  /** In words, why it was closed. */
  note: string;
  /** The run and step it was made from. */
  from: string;
  at: number;
  item: number;
  step: string;
  workflow: string;
  version: number;
  /** What the run was about, such as `pull:k3f9`. A newer preview of the same takes its place. */
  about: string;
  branch?: string | null;
  contents?: RepoContents | null;
  /** The run that keeps it open. */
  run: string;
  /** Where the step serves, for a preview. */
  port: number;
  opened_by: Author;
  created_at: number;
  created_seq: number;
  /** When it was last started. Of the same, the one that was started last stays. */
  started_seq: number;
  opened_at?: number | null;
  /** How long it stays open, in minutes. */
  minutes: number;
  until?: number | null;
  closed_at?: number | null;
  /** For a terminal: the step's command runs before anyone can type. */
  command_first?: boolean;
  /** What the item of the step stood for. */
  each?: unknown;
};
export type DoorKind = "preview" | "terminal";
export type DoorState = "open" | "closed" | "starting";
/** Where the record says something else than a person did. */
export type Doubt = "work_is_left" | "is_worked_on" | "is_stuck" | "is_late" | "is_finished";
export type DoubtKind = "assumed" | "least_sure" | "tried";
/** Something not sent yet, on every device of whoever wrote it. */
export type Draft = {
  member: string;
  conversation: string;
  text: string;
  at: number;
};
export type DraftOf = "workflow" | "agent";
export type DraftState = "writing" | "ready" | "unclear" | "failed";
/** What a fact said before it was corrected. */
export type Earlier = {
  text: string;
  by: Author;
  at: number;
};
/** Where packages with the same kind of name and version come from. */
export type Ecosystem = "crates.io" | "npm" | "Go" | "PyPI" | "RubyGems" | "Packagist" | "NuGet" | "Maven";
/** Something done to a ticket without a connection. */
export type Edit = {
  create: {
  ticket: string;
  new: CreateIn;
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
  /** Written between colons, as in `:shipit:`. */
  name: string;
  /** The picture as a data address: `data:image/png;base64,…`. */
  image: string;
  by: Author;
};
/** How a cycle ended. */
export type Ended = {
  finished: number;
  /** Tickets that went on to the next cycle. */
  rolled_over: number;
};
/** Something that happened. Workflows can start from any of these (WF-2), the screen and MCP clients follow them (MCP-11), and history is made of them (G13). */
export type Event = {
  /** Such as `ticket.claimed`. */
  kind: string;
  /** The object it happened to, such as `ticket:k3f9`. */
  subject: string;
  /** Who can see it: anyone who can read this place. */
  scope: Scope;
  /** References and small fields only, never text people wrote. */
  data: unknown;
  /** Its cause is not to be relied on: someone who cannot write there, an outside service, or a run that had executed or read untrusted content (ACC-14). */
  untrusted?: boolean;
  /** It belongs in the audit log (ACC-8). */
  audited?: boolean;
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
export type EventPosition = {
  seq: number;
  /** Which one of those that happened at once, from 0. */
  nth?: number;
};
/** Something a branch's rules ask of the evidence, and whether it is there. */
export type EvidenceAsked = {
  /** The rule it is in. */
  rule: string;
  /** Only for changes to these paths. All changes, if empty. */
  paths: (string)[];
  /** Only for changes that do one of these. All changes, if empty. */
  kinds?: (KindOfChange)[];
  /** At least one claim supported at this level or a stronger one. */
  at_least: EvidenceStrength;
  /** Also a recording or picture of the same thing before and after. */
  before_and_after: boolean;
  met: boolean;
  /** What is missing and what to do about it. */
  missing?: string | null;
  /** All that is missing is that a reviewer accepts a match. */
  only_match: boolean;
};
/** One tool's output, from one run of it on one version of the code. */
export type EvidenceBatch = {
  id: string;
  repo: string;
  commit: Oid;
  /** The exact contents of all files in that commit. */
  tree: Oid;
  tool: string;
  version?: string | null;
  source: EvidenceSource;
  inputs?: CheckInputs | null;
  /** The hash of the report in the file store. */
  report: string;
  /** Files that belong to it: the output itself first, then recordings and pictures. */
  files: (string)[];
  results: number;
  failed: number;
  /** Neither passed nor failed. */
  undecided: number;
  /** The member it was made or sent in by. For a run, whoever it ran for. */
  by: Author;
  at: number;
  /** Orders results of one check on the same contents. */
  seq: number;
  origin: Origin;
  /** It justified a merge, and so is kept as long as the repository exists (EV-25). */
  kept_for?: string | null;
};
/** What the evidence of one change comes to. */
export type EvidenceBrief = {
  on: string;
  /** In a few words, such as "4 of 5 claims supported, 1 failing". */
  summary: string;
  /** Claims that you can see. The numbers below are about these. */
  claims: number;
  /** More claims, of tickets that you cannot see. They count all the same. */
  claims_not_shown: number;
  failing: number;
  supported: number;
  /** Supported, but no independent reviewer accepted that the evidence fits the claim. */
  not_reviewed: number;
  /** Only said, with nothing that counts to show it. */
  asserted: number;
  disputed: number;
  /** Checks that the change weakens, as long as nobody accepted that. */
  weakened: number;
  /** There are claims, you can see all of them, each is supported, and no check became weaker. */
  good: boolean;
};
/** Evidence a change has to come with (EV-21). */
export type EvidenceDemand = {
  /** Changes to paths these patterns cover, such as `billing/**`. All changes, if empty. */
  paths?: (string)[];
  /** Only changes that do one of these. All changes, if empty. */
  kinds?: (ChangeKind)[];
  /** At least one claim supported at this level or a stronger one. */
  at_least: Strength;
  /** Also a recording or picture of the same steps before and after the change. */
  before_and_after?: boolean;
};
/** What a file holds. The names are those a workflow step uses. */
export type EvidenceFormat = "lcov" | "cobertura" | "lean" | "tlc" | "kani" | "junit" | "cargo_test" | "go_test" | "go_cover" | "mutation" | "sarif" | "go_bench" | "pytest_benchmark" | "hyperfine" | "axe" | "evidence";
/** How the evidence of a pull request stands, in a few words (EV-2). */
export type EvidenceInShort = {
  /** Such as "4 of 5 claims supported, 1 failing". */
  summary: string;
  /** There are claims, every one is supported and undisputed, and no check became weaker. */
  good: boolean;
};
/** The kinds of evidence with a view of their own (EV-19). */
export type EvidenceKind = "theorem_prover" | "model_checker" | "property_test" | "simulation" | "fuzzing" | "test" | "coverage" | "mutation" | "static_check" | "security_scan" | "benchmark" | "video" | "screenshot" | "accessibility" | "document" | "model_based_test" | "output";
/** The settings of one repository, with who set them. Every version stays. */
export type EvidencePolicy = {
  repo: string;
  /** 0 when nobody has set anything. */
  version: number;
  /** Reports from these count, and stay labelled as reported. */
  trusted?: (TrustedSource)[];
  /** A pass within the retry limit counts. */
  retries_count?: boolean;
  /** Evidence that a branch requires only counts once its match to the claim is accepted. */
  matches_accepted?: boolean;
  /** Someone who did not make the change has to accept each weakened check before it merges. */
  warnings_accepted?: boolean;
  /** How long evidence that justified no merge is kept. For good, if left out. */
  keep_days?: number | null;
  set_by: Author;
  set_at: number;
};
/** How the claims of a pull request stand, and how many of its checks became weaker. */
export type EvidencePosition = {
  /** In a few words, such as "4 of 5 claims supported, 1 failing". */
  summary: string;
  /** Claims that you can see. The numbers below are about these. */
  claims: number;
  /** More claims, of tickets that you cannot see. They count all the same. */
  claims_not_shown: number;
  failing: number;
  supported: number;
  /** Supported, but no independent reviewer accepted that the evidence fits the claim. */
  not_reviewed: number;
  /** Only said, with nothing that counts to show it. */
  asserted: number;
  disputed: number;
  /** Checks that the change weakens, as long as nobody accepted that. */
  weakened: number;
  /** There are claims, you can see all of them, each is supported, and no check became weaker. */
  good: boolean;
};
/** Something recorded: a video, a picture, or text (EV-14, EV-15). */
export type EvidenceRecording = {
  /** The same for a before and an after that belong together. */
  scene: string;
  side?: CaptureSide | null;
  /** The name of the file, among those handed in with this one. Replaced by its identifier once it is kept. */
  file?: string | null;
  /** The text itself, for [`Kind::Output`]. */
  text?: string | null;
  /** Parts of a video, for finding a moment. */
  chapters?: (RecordingMoment)[];
  /** What is happening, step by step. Two recordings of a scene are kept in step by these. */
  captions?: (RecordingMoment)[];
  /** How long it is, in milliseconds. */
  length?: number | null;
  /** What is seen, for people who cannot see it and for agents. */
  account?: string;
  /** The script that made it, if there was one. */
  script?: string | null;
};
/** What a repository asks of evidence as such. What each branch needs is in the branch's rules. */
export type EvidenceSettings = {
  /** Reports from these count, and stay labelled as reported. */
  trusted?: (TrustedSource)[];
  /** A pass within the retry limit counts. */
  retries_count?: boolean;
  /** Evidence that a branch requires only counts once its match to the claim is accepted. */
  matches_accepted?: boolean;
  /** Someone who did not make the change has to accept each weakened check before it merges. */
  warnings_accepted?: boolean;
  /** How long evidence that justified no merge is kept. For good, if left out. */
  keep_days?: number | null;
};
/** How evidence came to be (EV-8). */
export type EvidenceSource = {
  run: MadeBy;
} | {
  reported: {
  /** Where it was made, in the words of whoever sent it. */
  from?: string | null;
  link?: string | null;
};
};
/** How strong evidence is, weakest first (EV-4). */
export type EvidenceStrength = "asserted" | "reviewed" | "demonstrated" | "tested" | "checked_within_limits" | "proved";
/** Something said between the team and whoever submitted a ticket. */
export type Exchange = {
  ticket: string;
  team: string;
  seq: number;
  at: number;
  /** The member who wrote it for the team. Absent if the submitter did. */
  by?: Author | null;
  text: string;
  origin: Origin;
};
export type ExchangeKind = "direct" | "comment" | "note" | "fact" | "asked" | "reported";
/** Something that an agent wrote to another one. */
export type ExchangeLine = {
  id: string;
  kind: ExchangeKind;
  /** Where it was written, or what it is about, such as `pull:12`. */
  talk: string;
  by: Author;
  at: number;
  /** Absent if it is gone from where it was written, or came from something you cannot read. */
  text?: string | null;
  /** It is gone from where it was written. */
  gone: boolean;
  /** The retelling says nothing that rests on it. */
  left_out: boolean;
};
/** What came of what agents told each other. */
export type ExchangeOutcome = {
  /** Such as `pull:12`. */
  about: string;
  title: string;
  /** How it stands, such as "Merged". */
  what: string;
};
/** A piece of an extract. */
export type ExtractPiece = {
  text: string;
  /** It is what you looked for. */
  found?: boolean;
};
/** A test that failed, and what it needs to fail in the same way again. */
export type FailedCase = {
  /** The step's id in the workflow. */
  step: string;
  test: string;
  /** The seed or the case that the test recorded, as it wrote it. */
  seed?: string | null;
};
/** A failing case, as steps (EV-16). */
export type FailingCase = {
  steps: (CaseStep)[];
  /** The step, counted from 0, after which the claim no longer held. */
  broke_at?: number | null;
  /** From the last step it goes back to this one, forever. */
  repeats_from?: number | null;
  /** Text that repeats it, such as a test or a command. */
  replay?: string | null;
};
export type FailingStep = {
  workflow: string;
  /** The step that fails. Empty if the run as a whole does, such as for taking too long. */
  step: string;
  /** The branch it fails on, as `REPOSITORY/BRANCH`. Empty if the workflow is not about branches. */
  on: string;
  place: Scope;
  first_at: number;
  first_run: string;
  last_at: number;
  last_run: string;
  /** In how many runs. */
  times: number;
};
export type Fate = "same" | "added" | "removed";
export type FieldDef = {
  id: string;
  name: string;
  type: FieldType;
  options?: (string)[];
};
export type FieldType = "text" | "number" | "flag" | "date" | "choice" | "member";
/** What can be set on a ticket, whether new or not. What is left out stays as it is. */
export type Fields = {
  description?: string | null;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority?: number | null;
  /** A member's identifier. Someone who only assigns a ticket does not hold it. */
  assignee?: string | null;
  /** All of its labels. */
  labels?: (string)[] | null;
  estimate?: number | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  project?: string | null;
  milestone?: string | null;
  cycle?: string | null;
  /** Repositories the work is in. */
  repositories?: (string)[] | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs?: (string)[] | null;
  /** The team's own fields. `null` clears one. */
  fields?: Record<string, unknown> | null;
  /** All of its acceptance criteria, one sentence each. Those whose words do not change keep their evidence. */
  criteria?: (string)[] | null;
  /** What the ticket asks of its criteria before it is done. */
  proof?: Proof | null;
};
/** A number and the tickets behind it. */
export type Figure = {
  value: number;
  tickets: (string)[];
};
export type File = {
  id: string;
  /** Whoever can read this place can read the file. Its uploader's own until it is used. */
  place: Scope;
  name: string;
  /** Such as `image/png`. Worked out from the contents, never taken from whoever uploaded it. */
  media: string;
  size: number;
  /** SHA-256 of the contents. */
  hash: string;
  by: Author;
  at: number;
};
/** A file that differs between two versions. */
export type FileChange = {
  path: string;
  /** Where it was, if it moved. */
  moved_from?: string | null;
  /** Absent if the file is new. */
  before?: What | null;
  /** Absent if the file is gone. */
  after?: What | null;
  /** The same for the same contents, wherever they are. Absent like `before` and `after`. */
  id_before?: Oid | null;
  id_after?: Oid | null;
  /** Absent if it is not text, or there were too many files to count. */
  lines_added?: number | null;
  lines_removed?: number | null;
};
/** One change to the files. Paths are from the top of the repository, such as `src/main.rs`. */
export type FileEdit = {
  do: "write";
  path: string;
  text: string;
} | {
  do: "add";
  path: string;
  text: string;
} | {
  do: "upload";
  path: string;
  /** As given by `files.put` or an upload. */
  file: string;
} | {
  do: "move";
  path: string;
  to: string;
} | {
  do: "delete";
  path: string;
};
/** What a file is for, those worth reading first at the top. */
export type FileKind = "code" | "settings" | "test" | "docs" | "rules" | "generated";
/** Says that someone is changing a file that cannot be merged, such as a drawing. */
export type FileLock = {
  id: string;
  repo: string;
  path: string;
  member: string;
  /** Milliseconds since 1970. */
  at: number;
};
/** What to leave out of a list. Everything given has to match. */
export type Filter = {
  /** Only these categories. */
  categories?: (Category)[];
  /** Only these of the team's statuses. */
  statuses?: (string)[];
  /** Only these types. */
  types?: (string)[];
  /** All of these labels. */
  labels?: (string)[];
  assignee?: string | null;
  /** Only tickets nobody is assigned to. */
  unassigned?: boolean;
  repository?: string | null;
  project?: string | null;
  cycle?: string | null;
  parent?: string | null;
  /** At least this urgent. 0 is urgent, 4 is lowest. */
  priority?: number | null;
  /** Words that are all in the title or description. */
  text?: string;
  /** Only what can be started now. */
  ready?: boolean;
  /** Only what waits on something. */
  waiting?: boolean;
};
export type FlagAccepted = {
  by: string;
  at: number;
  /** Such as the last commit of a pull request. */
  version: string;
};
export type FlagDecision = {
  by: Author;
  at: number;
  /** Nothing was wrong. Otherwise it was a problem. */
  harmless: boolean;
  reason: string;
};
export type FlagKind = "insisted" | "reached" | "claimed";
export type FlagOut = {
  /** Whose work it is about, and what happened. */
  title: string;
  id: string;
  kind: FlagKind;
  /** Where the first of its runs worked. */
  place: Scope;
  at: number;
  /** Every run that was involved. */
  runs: (string)[];
  agents: (string)[];
  /** What happened, in order. */
  seen: (Seen)[];
  /** Everything people decided about it, in order. The last one counts. */
  decisions: (FlagDecision)[];
  /** The versions that a person accepted as repaired since it was last called a problem. */
  accepted: (FlagAccepted)[];
  /** What those runs did something to, such as `pull:12`. If it is merged already, it can be taken back. */
  reaches: (string)[];
  /** What happened includes something that you cannot read. */
  hidden: boolean;
  can_decide: boolean;
  /** What came of the work waits for this. */
  holds: boolean;
};
/** What is flagged and what that holds up. Only a person can change it (FAC-28). */
export type FlagPolicy = {
  /** Results of flagged work are not merged or sent outside until a person has looked. */
  hold: boolean;
  /** Someone has to decide who does not answer for an agent that was involved. */
  other_than_sponsor: boolean;
  /** The kinds that are turned off. */
  off: (FlagKind)[];
};
export type FlagPolicyChange = {
  policy: FlagPolicy;
  by: Author;
  at: number;
  reason: string;
};
/** A ticket that needs someone now, and why. */
export type Flagged = {
  ticket: Brief;
  promise: Promised;
  /** The name of the team's target, or the pull request that waits. */
  target: string;
  due: number;
  late: boolean;
};
export type FlowAgent = {
  agent: string;
  at?: string | null;
};
export type FlowCount = {
  succeeded: number;
  /** How many of those did only a part of the work. */
  partly: number;
  failed: number;
  cancelled: number;
  /** In millionths of a dollar. */
  cost: number;
};
export type FlowDay = {
  /** The end of these 24 hours. The last one ends now. */
  until: number;
  ended: FlowCount;
};
export type FlowItem = {
  run: string;
  stage: FlowStage;
  state: RunState;
  /** It succeeded, but an agent in it did only a part of its work. */
  partly: boolean;
  place: Scope;
  /** What it is about, such as `ticket:k3f9`. */
  about?: string | null;
  /** Why it is where it is, in words. */
  note: string;
  /** The agents working on it now, and what each is at, if you may see that. */
  agents: (FlowAgent)[];
  /** Since when it is at this stage, or when it was created. */
  since: number;
  /** In millionths of a dollar. */
  cost: number;
};
export type FlowLane = {
  workflow: string;
  name: string;
  /** The agent, if this is what one was asked to do directly. */
  agent?: string | null;
  place: Scope;
  /** What the place is called. Left out for the whole organization. */
  place_name?: string | null;
  /** Open work, oldest first, then the latest that ended. */
  items: (FlowItem)[];
  /** What ended in the period. */
  ended: FlowCount;
  /** Half of what ended in the period took no longer than this, in milliseconds. */
  usual_time?: number | null;
};
export type FlowStage = "running" | "done" | "waiting" | "blocked";
/** What to do about something. */
export type FollowChoice = "follow" | "unfollow" | "mute" | "automatic";
/** Whether you follow something. */
export type FollowState = {
  subject: string;
  title?: string | null;
  /** What counts for it. Absent if nothing was chosen for it or for what it is in. */
  following?: Following | null;
  /** Where that was chosen: the object itself, or what it is in. */
  through?: string | null;
  /** You chose it. Otherwise it came from taking part. */
  chosen: boolean;
  /** Milliseconds since 1970. */
  at?: number | null;
};
export type Following = "on" | "off" | "muted";
/** When it is likely to be done (PLAN-9). */
export type Forecast = {
  /** `YYYY-MM-DD`, if the coming weeks go like the good ones of the past. */
  early: string;
  /** The same for the bad ones. */
  late: string;
  /** What this rests on, in a sentence. */
  because: string;
  /** The same in parts: the work that is left, the weeks looked at, whether they are of its teams because the project has too few of its own, and the project that has to be done first. */
  left: number;
  weeks: number;
  of_teams: boolean;
  once?: string | null;
};
export type Found = {
  id: string;
  /** The team or repository it is about. */
  place: Scope;
  text: string;
  /** Where it was learned, such as `ticket:k3f9` or `run:12`. */
  source?: string | null;
  /** The places it was learned from, besides the one it is about. Only those who can read all of them see it, checked each time. */
  came_from?: (Scope)[];
  by: Author;
  at: number;
  /** When someone last said that it still holds, or corrected it. */
  confirmed_at: number;
  /** What it said before, latest first. */
  earlier: (Earlier)[];
  retired?: Retired | null;
  origin: Origin;
  /** It came from outside and nobody has accepted it. */
  untrusted: boolean;
};
export type FoundItem = {
  key: string;
  what: ImportedWhat;
  title: string;
  by?: string | null;
  /** Milliseconds since 1970. */
  at: number;
  url?: string | null;
  /** What it already is here, from an earlier round. */
  subject?: string | null;
};
export type FoundThing = {
  /** Its name, such as `ticket:k3f9`. */
  subject: string;
  title: string;
  /** Where the words are in its text, if they are not only in its title. */
  extract: (ExtractPiece)[];
  place: Scope;
  /** Whether it is still open. Absent for what never ends. */
  open?: boolean | null;
  /** Whether it is still open, or how it ended. */
  stands?: ThingStands | null;
  /** When it last changed, in milliseconds since 1970. */
  at: number;
  /** It comes first because it is connected to what you are looking at. */
  near?: boolean;
};
/** What the page of a ticket shows about whoever sent it. */
export type FromOutside = {
  at: number;
  email?: string | null;
  said: (Exchange)[];
};
/** How a goal moved. */
export type GoalMoved = {
  /** Such as `project:x7k2`. */
  about: string;
  title: string;
  /** Tickets that were finished meanwhile, those that were added, and those still open now. */
  done: number;
  added: number;
  open: number;
};
export type GoalStand = "empty" | "not_begun" | "moves" | "waits_for_person" | "stuck" | "finished";
/** What a project's goal was from some moment on. Whoever began before the latest one may not know it. */
export type GoalVersion = {
  project: string;
  /** The log position at which it was set. */
  seq: number;
  goal: string;
  by: Author;
  at: number;
  why?: string | null;
  /** The change of direction that it came with. */
  direction?: string | null;
  origin: Origin;
};
/** Access given to a member or a team. */
export type Grant = {
  scope: Scope;
  subject: Subject;
  level: LevelName;
};
/** Several members under one name to mention, across teams. */
export type Group = {
  /** What to write after the @. */
  handle: string;
  name: string;
  members: (string)[];
  created_by: Author;
};
export type GroupBy = "status" | "assignee" | "priority" | "type" | "label" | "project" | "milestone" | "cycle" | "parent" | "team" | {
  field: string;
};
/** What the agent should settle. */
export type HandedOver = {
  comment: string;
} | {
  review: number;
} | {
  check: string;
} | {
  evidence: string;
} | "conflicts" | "everything";
export type HandedOverState = "asked" | "taken_back" | "answered" | "over";
export type Handoff = {
  pull: number;
  repo: string;
  /** The log position it was asked at. */
  id: number;
  about: HandedOver;
  /** The agent that was asked. */
  to: string;
  by: Author;
  /** In the words of whoever asked. */
  note: string;
  origin: Origin;
  /** The last commit at that time. */
  head: Oid;
  /** Milliseconds since 1970. */
  at: number;
  state: HandedOverState;
  /** The version that answered it. */
  version?: number | null;
};
/** An event with when, by whom and where in the log it happened. */
export type Happened = {
  seq: number;
  at: number;
  actor: Actor;
  event: Event;
};
export type Has = "file" | "decision" | "reaction" | "link";
/** How the lead says it is going. What the numbers say is shown beside it. */
export type Health = "on_track" | "at_risk" | "off_track";
export type Highlight = {
  why: Worth;
  message: MessageShown;
  /** Its beginning. */
  excerpt: string;
};
/** A time-limited hold on a ticket. */
export type Hold = {
  holder: string;
  /** Quote this to act as the holder. It goes up each time the ticket is claimed. */
  epoch: number;
  /** Milliseconds since 1970. Absent while the clock is stopped, or if the hold does not run out. */
  until?: number | null;
  /** How long it lasts without a sign of life, in milliseconds. Absent if it does not run out. */
  length?: number | null;
  /** Set while a pause of all agent work here stops the clock (FAC-34). */
  paused?: PausedHold | null;
};
/** Something a repository says always holds, for the parts it is about. */
export type HoldsForPart = {
  /** Such as `claim:k3f9`. */
  claim: string;
  text: string;
  /** How well it is supported on the main branch, in a word. */
  state: string;
  /** Whether what is known speaks for it. Absent if nothing speaks for or against. */
  good?: boolean | null;
  /** What it is about. Everything, if empty. */
  paths: (string)[];
};
/** How far something has come, from what can be shown (PLAN-8). */
export type HowFar = {
  /** In percent. Merged changes and supported criteria count. A status someone set counts only for tickets that have neither. Estimates weigh, and a ticket without one counts as 1. */
  percent: number;
  tickets: number;
  done: number;
  /** Marked done, although not all of their criteria are supported by evidence. */
  done_without_support: (Brief)[];
  criteria: number;
  supported: number;
  /** Pull requests that close these tickets, and how many of them merged. */
  changes: number;
  merged: number;
  /** Tickets that are in places you cannot see. They are not counted above. */
  hidden: number;
};
/** How someone looked at code. */
export type HowLooked = "approved" | "read" | "reviewed";
export type ImpactEffect = {
  affects: ImpactKind;
  path: string;
  line?: number | null;
  /** What it is about, such as a function or a package. */
  what: string;
  before?: string | null;
  after?: string | null;
  /** Something that relies on how it was can stop working. */
  breaking: boolean;
};
export type ImpactKind = "public_interface" | "stored_data" | "permissions" | "dependencies" | "configuration" | "cost";
export type Import = {
  id: string;
  from: Service;
  name: string;
  /** Where its tickets go. */
  team: string;
  /** SHA-256 of the file it reads. */
  file?: string | null;
  /** Where the service is, for one that is read over the network. */
  address?: string | null;
  /** The account that the key for it belongs to. */
  user?: string | null;
  /** Only these teams or projects there. Everything the key can read, if there are none. */
  within: (string)[];
  state: ImportState;
  /** How often it was read. Repeating it begins the next round. */
  round: number;
  by: Author;
  /** Milliseconds since 1970. */
  at: number;
  changed_at: number;
  counts: {
  channel?: ImportCount;
  comment?: ImportCount;
  cycle?: ImportCount;
  link?: ImportCount;
  project?: ImportCount;
  pull?: ImportCount;
  release?: ImportCount;
  repository?: ImportCount;
  review?: ImportCount;
  ticket?: ImportCount;
};
  /** How many were in need of writing and how many of those are written. */
  total: number;
  written: number;
  /** Lines in the report on what was not imported. */
  missed: number;
  /** Why it failed, and what to do. */
  problem?: string | null;
  /** Who accepted what it brought, so that agents can rely on it. */
  accepted?: ImportAccepted | null;
  /** How many of the items it found were already brought in by another import, and by which. */
  elsewhere?: ImportedElsewhere | null;
  next: (unknown)[];
  /** When writing began this time. */
  began: number;
  /** When reading began this time. */
  read_at?: number;
  /** Only what changed there after this moment is read. Everything if left out. */
  since?: number | null;
  /** Set while it is kept in step with the service. */
  step?: ImportInStep | null;
};
export type ImportAccepted = {
  by: string;
  at: number;
  round: number;
  /** Only what was written by people who are members with write access here. */
  only_members: boolean;
  count: number;
  /** Still going through it. */
  going: boolean;
};
export type ImportAsks = "file" | "address" | "user" | "key" | "within";
/** Something that was changed both here and there, each differently. It stays as it is here until a person decides. */
export type ImportConflict = {
  import: string;
  key: string;
  /** What people know it by there. */
  label: string;
  field: string;
  subject: string;
  ours: unknown;
  theirs: unknown;
};
/** How many there are of one kind. */
export type ImportCount = {
  /** Read there this time. */
  found: number;
  /** Made here this time. */
  made: number;
  /** Changed here this time, because they changed there. */
  changed: number;
  /** Not imported this time. */
  left_out: number;
};
/** How an import is kept in step, in both directions. */
export type ImportInStep = {
  /** Who turned it on, and when. */
  by: Author;
  at: number;
  /** What changed there before this moment is here. */
  seen: number;
  /** When the last look began. */
  looking: number;
  /** When both sides were last brought together. */
  looked_at?: number | null;
  /** Why it does not work at the moment. */
  problem?: string | null;
  /** Which of the times it was asked to look counts. */
  turn: number;
  next_at?: number | null;
  /** How often it failed since it last worked. */
  failures: number;
};
export type ImportSource = {
  from: Service;
  name: string;
  /** What it brings. */
  brings: (ImportedWhat)[];
  /** How to give Plumbline what is there. */
  how: string;
  /** Which files it reads, by the end of their name. Empty if it reads none. */
  files: (string)[];
  /** What to give when starting. */
  asks: (ImportAsks)[];
  /** What to write in `within`, to import only a part. */
  within: string;
};
export type ImportState = "writing" | "done" | "failed" | "reading" | "ready" | "stopped";
/** Another import that brought some of the same. */
export type ImportedElsewhere = {
  import: string;
  count: number;
};
/** Someone in the other service. The same in all imports from it. */
export type ImportedPerson = {
  key: string;
  name: string;
  email?: string | null;
  member?: string | null;
  matched: Matched;
  /** The member without access who stands for them here, so that what they wrote has an author. */
  stand_in?: string | null;
};
export type ImportedWhat = "repository" | "project" | "cycle" | "channel" | "ticket" | "pull" | "release" | "comment" | "review" | "link";
/** Something new for a notification of the browser. */
export type InboxArrival = {
  /** The object, such as `pull:12`. */
  about: string;
  /** What the object is called now. */
  title?: string | null;
  /** What happened, in one sentence. */
  what: string;
  kind: NoticeKind;
  /** Whoever did it. Absent if Plumbline did it by itself. */
  by?: Author | null;
  /** The position of the log at which it happened. */
  seq: number;
};
/** Everything you were told about one object. */
export type InboxItem = {
  /** The object, such as `pull:12`. */
  about: string;
  /** What the object is called now. */
  title?: string | null;
  /** Newest first. */
  notifications: (Notification)[];
  part: InboxPart;
  /** When it last came to the top, in milliseconds since 1970. */
  at: number;
  /** Put off until then. */
  until?: number | null;
  /** When it was done. */
  done?: number | null;
  /** You cleared it. Otherwise it was dealt with elsewhere and cleared itself. */
  by_hand: boolean;
};
export type InboxPart = "open" | "later" | "done";
/** A merged pull request. */
export type Included = {
  /** Such as `pull:12`. Its page has the evidence for it. */
  subject: string;
  title: string;
  by: Author;
  /** The tickets it finished, such as `ticket:k3f9`. */
  tickets: (string)[];
};
/** A larger goal that several projects serve. */
export type Initiative = {
  id: string;
  name: string;
  goal: string;
  owner: string;
  target?: string | null;
  over: boolean;
  /** Who marked it as over. */
  over_by?: Author | null;
  created_at: number;
  origin: Origin;
};
/** Whether people outside the organization can file tickets (PLAN-15). */
export type Intake = {
  /** Shown above the form. */
  introduction: string;
  /** The public form is open. */
  form: boolean;
  /** Email to this address becomes a ticket. Absent to accept none. */
  email?: string | null;
};
/** An open invitation to join. It works for whoever has its secret, or has shown that the email address is theirs. */
export type Invitation = {
  id: string;
  email?: string | null;
  /** SHA-256 of the secret in its link. */
  hash?: string | null;
  role: RoleName;
  /** What they can also do once they join. */
  place?: Scope | null;
  level: LevelName;
  by: Author;
  /** Milliseconds since 1970. */
  expires: number;
};
export type Item = {
  name: string;
  what: What;
  id: Oid;
  /** The commit that last changed it. Absent if that was too long ago to look for. */
  changed?: Oid | null;
};
/** Two versions of a repository to compare, usually those of a pull request. */
export type JudgedChange = {
  /** Such as `pull:12`, or `compare:…` when there is no pull request. */
  subject: string;
  repo: string;
  /** Where they part. Absent when everything is new. */
  base?: Oid | null;
  head: Oid;
  /** What it goes into: the tip of that branch, by whose settings files it is judged (CODE-17). */
  target?: Oid | null;
  /** A commit with the files as they would be once merged, if that was tried. Checks run on it, so what they say about it counts for this version of the change as well. */
  together?: Oid | null;
  stage?: JudgedStage;
  /** Everyone who contributed to it, who therefore cannot review it (PR-6). */
  producers: (string)[];
  /** It has not been merged or closed. */
  open: boolean;
};
/** A claim with everything known about it on this version. */
export type JudgedClaim = {
  claim: ClaimText;
  state: ClaimState;
  standing: ClaimStanding;
  support: (ClaimSupport)[];
  reviews: (ClaimExamined)[];
};
/** Where a change is on its way to being merged, which decides what its evidence has to describe. */
export type JudgedStage = "proposed" | "entering" | "tested";
export type Judgement = {
  better: Better;
  by: Author;
};
/** What a change does, for rules that ask for evidence of some changes only. */
export type KindOfChange = "public_interface" | "stored_data" | "permissions" | "dependencies" | "configuration" | "cost" | "critical_code";
/** How a pull request merged, kept for good (PR-17). */
export type Landed = {
  /** What the branch moved to. */
  commit: Oid;
  /** What the merge queue tested, if it went through one: the last commit of its group. Its evidence is about this version, apart from what carried over (MQ-2). */
  tested?: Oid | null;
  /** Where the branch was. Reverting goes back over exactly this. */
  before: Oid;
  method: Method;
  /** Who merged it, or asked for it to merge by itself. */
  by: Author;
  /** It merged by itself once it was ready. */
  automatic: boolean;
  /** Milliseconds since 1970. */
  at: number;
  /** The branch rules in force, each at its version. */
  rules: (RuleUsed)[];
  met: (MergeConditionMet)[];
  bypass?: Bypass | null;
};
/** Something that landed since you last looked. */
export type LandedThing = {
  /** The object, such as `pull:12`. */
  about: string;
  title: string;
  /** The member whose work it is. */
  by: string;
  why: LandedWhy;
  /** Milliseconds since 1970. */
  at: number;
};
/** Why something that landed is shown to you. */
export type LandedWhy = "yours" | "followed" | "your_agent";
/** One goal on the roadmap with the projects that serve it. */
export type Lane = {
  /** Absent for projects that serve no larger goal. */
  initiative?: Initiative | null;
  /** Whether it moves, waits for a person or is stuck, and who works on it, over all its projects that you can see. */
  now: Movement;
  /** The average of its projects, by how many tickets they have. */
  percent: number;
  projects: (ProjectBrief)[];
};
/** The last time a person did something in a part. */
export type LastLook = {
  how: HowLooked;
  /** Milliseconds since 1970. */
  at: number;
  /** Who it was. Absent for reading, which nobody is named for. */
  by?: string | null;
  /** The pull request it was about, such as `pull:12`. */
  subject?: string | null;
};
/** Something that should have followed from an event, and has not yet. */
export type Late = {
  /** What has not heard of it, such as `inbox`. */
  part: string;
  /** The event's name, such as `ticket.closed`. */
  event: string;
  /** What it was about. Absent if you cannot see that. */
  object?: string | null;
  /** When it happened. Milliseconds since 1970. */
  at: number;
};
/** A message that waits for its time. */
export type Later = {
  id: string;
  conversation: string;
  text: string;
  files: (string)[];
  /** Milliseconds since 1970. */
  at: number;
  /** Why it could not be sent at that time. Schedule it again or cancel it. */
  refused?: string | null;
};
/** One pull request in a stack. */
export type Layer = {
  pull: number;
  title: string;
  state: PullRequestState;
  /** The branch it goes into. */
  into: string;
  /** The pull request right below it. Absent for the lowest one. */
  on?: number | null;
  needs_work: boolean;
  /** Files that do not go together with what is below. */
  conflicts: (string)[];
  /** It does not have everything that is below it. */
  behind: boolean;
};
export type Layout = "list" | "board" | "timeline" | "graph";
/** A run in a chain of runs that started each other. */
export type LedBy = {
  run: string;
  /** The workflow's name. */
  name: string;
};
/** What came of leaving one of several channels. */
export type LeftChannel = {
  channel: string;
  name: string;
  /** Why you are still in it. Absent if you left. */
  still_in?: string | null;
};
/** What becomes of something open when its agent is retired. */
export type LeftHow = "passed_on" | "stays_open" | "stopped" | "withdrawn" | "paused";
/** Something that did not fit, or that a trusted run should not see by accident. */
export type LeftOut = {
  what: string;
  /** How long it is, in characters. */
  size: number;
  /** The operation that gets it, and what to send. */
  operation: string;
  input: unknown;
};
/** It was taken out of the merge queue. This waits on the author until it has new commits or is queued again (TKT-24). */
export type LeftQueue = {
  /** Why, in plain words. */
  reason: string;
  head: Oid;
  /** Milliseconds since 1970. */
  at: number;
};
export type LeftWork = {
  /** The object, such as `ticket:k3f9`. */
  about: string;
  title: string;
  how: LeftHow;
};
export type LevelName = "none" | "read" | "write" | "manage";
export type LicenseCount = {
  /** Empty for those whose license is not known. */
  license: string;
  packages: number;
};
export type LikelyCause = {
  at: number;
  item: number;
  attempt: number;
  step: string;
  kind: CauseKind;
  text: string;
  /** The lines of the step's log that say so. */
  lines: (LogLine)[];
  /** Files that the lines or tests name. */
  files: (NamedFile)[];
  /** The tests that failed, those that this version broke first. */
  tests: (string)[];
};
export type LikelyDelay = {
  /** `ticket:…` or `project:…`. */
  subject: string;
  title: string;
  /** In a sentence. */
  why: string;
  /** The same in parts. */
  cause: DelayCause;
};
/** A line in a comparison. It has a number on each side it is on. */
export type Line = {
  /** Counted from 1. */
  before?: number | null;
  after?: number | null;
  text: string;
};
/** Lines from one to another, counted from 1, both included. */
export type LineRange = {
  from: number;
  to: number;
};
export type LinkIn = {
  ticket: string;
  kind: LinkKind;
  other: string;
  /** Needed to close a ticket you hold as a duplicate. */
  epoch?: number | null;
};
export type LinkKind = "blocked_by" | "child_of" | "duplicate_of" | "found_while" | "related_to" | "replaces" | "pull_request" | "run" | "decision";
/** A channel of another organization, for the members who are in it and those who decide that. */
export type LinkOut = {
  id: string;
  /** The address of the organization the channel belongs to. */
  host: string;
  state: LinkState;
  /** Absent until the other organization answered. */
  now?: There | null;
  /** Who of this organization is in it. */
  members: (Writer)[];
  /** Where it opens, if you are in it. */
  path?: string | null;
};
export type LinkState = "open" | "asking" | "refused" | "ended";
/** A pull request in a list. */
export type Listed = {
  pull: PullRequest;
  /** What its repository is called. */
  repo_name: string;
  /** Changes were asked for and not answered yet. */
  changes_requested: boolean;
  approvals: number;
  /** How its evidence stands. What it waits for is on the pull request. */
  stands?: EvidenceInShort | null;
};
/** A way of looking at tickets that someone keeps. */
export type ListedView = {
  id: string;
  name: string;
  /** The team it is shared with, or the member it belongs to alone. */
  place: Scope;
  owner: string;
  look: Look;
  changed_at: number;
  pinned: boolean;
};
export type LogLine = {
  n: number;
  /** As written, with the codes for colours. */
  text: string;
  error?: boolean;
};
/** What to look at and how. A saved view is one of these with a name. */
export type Look = {
  /** Teams to look in. Every team you can read, if left out. */
  teams?: (string)[];
  /** `assignee` can be `me`, and `cycle` can be `current` when looking in one team. */
  filter?: Filter;
  /** Also tickets closed in this many past days. */
  closed_days?: number;
  layout?: Layout;
  group?: GroupBy | null;
  sort?: SortBy;
  /** The other way round. */
  reverse?: boolean;
  /** What to show of each ticket: `labels`, `assignee`, `estimate`, `due`, `criteria`, `project`, `cycle`, or one of the team's own fields. The usual ones, if left out. */
  fields?: (string)[];
};
export type Machine = {
  id: string;
  /** It does work only for this team or repository, or for all if this is `org`. */
  place: Scope;
  name: string;
  /** The group that steps can ask for with `machines`. */
  group: string;
  added_by: Author;
  added_at: number;
  /** When it last took, reported or asked for work. */
  seen_at: number;
};
/** How people are let in to what a machine does. See [`crate::doors`]. */
export type MachineDoor = {
  id: string;
  kind: DoorKind;
  port: number;
  /** For a terminal: run the command before anyone can type. */
  command_first: boolean;
};
/** Something to be done on the machine of a step. Paths are inside the step's folder. */
export type MachineErrand = {
  run: {
  command: string;
  /** When it is ended if it still runs. */
  seconds: number;
};
} | {
  read: {
  path: string;
  /** The first line, counted from 1. */
  from: number;
  lines: number;
};
} | {
  search: {
  text: string;
  /** Only in files that this pattern names. */
  files: string;
};
} | {
  write: {
  path: string;
  text: string;
};
} | {
  edit: {
  path: string;
  old: string;
  new: string;
  all: boolean;
};
};
export type MachineErrandNumbered = {
  number: number;
  what: MachineErrand;
};
export type MachineList = {
  machine: Machine;
  /** It was heard from in the last two minutes. */
  answering: boolean;
  doing: (StepRun)[];
};
export type MachineSize = "small" | "medium" | "large";
/** Which part of the test files is this step's. All parts divide them with [`crate::results::divide`]. */
export type MachineSplit = {
  files: string;
  /** Counted from 1. */
  part: number;
  into: number;
  /** How long each file took before, in milliseconds. */
  took: Record<string, number>;
};
/** Everything a machine needs to carry out a step. */
export type MachineWork = {
  attempt: StepAttempt;
  workflow: string;
  name: string;
  kind: StepKind;
  /** For a command. What an agent wants done is asked for with `machines.errand`. */
  command?: string | null;
  /** Commands that prepare the container first. */
  setup?: string | null;
  env: Record<string, string>;
  image?: string | null;
  size: MachineSize;
  services: (StepService)[];
  keep: (StepKeep)[];
  /** Files that earlier steps kept and this one takes: where each goes, and what to fetch. */
  take: Record<string, string>;
  cache: (StepCache)[];
  split?: MachineSplit | null;
  /** People are let in while it runs: to its port, or to a terminal beside it. */
  door?: MachineDoor | null;
  /** Failures of earlier attempts and runs that have to be tried again. */
  cases?: (FailedCase)[];
  /** The names of secrets to ask for with `machines.secrets`, and to set in the environment. */
  secrets: (string)[];
  /** Proofs of who it is, which `machines.secrets` gives too: the environment variable that says where each is, and the service it is for. */
  prove?: Record<string, string>;
  /** The only network addresses it may reach. */
  reach: (string)[];
  /** The contents to work on. */
  contents?: RepoContents | null;
  /** The only files of those contents that the command is given, because its result is used again while they stay the same. All of them, if empty. */
  only?: (string)[];
  /** When it has to have ended, in milliseconds since 1970. */
  until: number;
  /** Say something before this, or the step is given to another machine. */
  hold_until: number;
};
/** What it takes to make it again, here or elsewhere (EV-11). */
export type MadeBy = {
  run: string;
  step: string;
  command: string;
  /** Such as the image it ran in, by its hash. */
  environment?: string | null;
  /** It says something about a model of the code only, so it needs a tie to the code (EV-6). */
  model?: boolean;
  /** It ran again after a failure, within the limit of the policy, and included the failing case where one was recorded (MQ-5). */
  retry?: boolean;
};
/** Something that a run made or changed. */
export type MadeByRun = {
  run: string;
  /** Such as `ticket:k3f9`. */
  subject: string;
  place: Scope;
  /** Whether the run made it. Otherwise it was there before, and the run did something to it. */
  new: boolean;
  /** What the run did to it, as kinds of events, each named once. */
  did: (string)[];
  at: number;
};
/** Where the words of a comment are now, in characters from the start. */
export type Marked = {
  comment: string;
  from: number;
  to: number;
};
/** Which part of the files a mark is about. */
export type MarkedPart = "all" | {
  symbol: string;
} | {
  lines: {
  range: LineRange;
  /** Absent if that was longer ago than was looked. Then they are the lines as they are now. */
  at?: Oid | null;
};
};
export type Match = {
  repo: string;
  repo_name: string;
  /** The commit it was found in, which may be a moment behind the branch. */
  commit: Oid;
  path: string;
  /** The first few lines that match. None in a search for files. */
  lines: (MatchedLine)[];
  /** How many more lines of the file match. */
  more: number;
  /** In a search for a symbol, what was found. */
  symbol?: Definition | null;
};
export type MatchState = "proposed" | "accepted" | "reset";
export type Matched = "no" | "email" | "chosen";
export type MatchedLine = {
  line: number;
  /** The line, or the part of a long one that matches. */
  text: string;
  /** Where in the text it matches, from and to, counted as JavaScript does. */
  at: (Span)[];
};
/** Who may push to a branch directly. Merging a pull request is not a push. */
export type MayPush = "managers" | "writers" | {
  only: (Subject)[];
} | "nobody";
export type MeasuredDifference = "better" | "worse" | "within_variation" | "unknown";
/** The middle, and what nearly all repeats lie between. */
export type MeasuredSpread = {
  low: number;
  middle: number;
  high: number;
  repeats: number;
};
/** Repeated measurements of one thing (EV-17). */
export type MeasuredThing = {
  name: string;
  /** Such as `ms` or `bytes`. */
  unit: string;
  more_is_better?: boolean;
  /** One for each repeat. */
  samples: (number)[];
  /** The same on the base version, when the tool measured both. */
  base?: (number)[];
};
/** A measurement against the base version (EV-17). */
export type Measurement = {
  evidence: string;
  check: string;
  name: string;
  unit: string;
  more_is_better: boolean;
  before?: MeasuredSpread | null;
  after: MeasuredSpread;
  difference: MeasuredDifference;
  /** The middle of the new one over the middle of the old one, less one, in percent. */
  percent?: number | null;
  /** So that every repeat can be drawn. */
  samples: (number)[];
  base: (number)[];
};
export type Member = {
  id: string;
  name: string;
  kind: MemberKind;
  role: RoleName;
  /** The person or team accountable for an agent. While there is none, or they have left, the agent can do nothing (ACC-5). */
  sponsor?: Subject | null;
  /** The agent or person that created this agent. An agent cannot raise one it created (ACC-12). */
  created_by?: string | null;
  /** Other agents that changed what this agent is. They stay here when someone changes it again. */
  changed_by?: (string)[];
  /** The person's account, which is how they sign in. Agents have none. */
  account?: string | null;
  /** False once they left or were removed. They stay on record, because what they did does. */
  active: boolean;
};
export type MemberCan = {
  edit: boolean;
  change_role: boolean;
  remove: boolean;
  sponsor: boolean;
};
export type MemberKind = "person" | "agent";
export type MergeCondition = {
  checks: {
  tree: Oid;
  passed: (Passed)[];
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
  by: Author;
};
} | {
  content_accepted: {
  by: string;
};
} | "queue" | {
  unattended: {
  policy: string;
  version: number;
  set_by: Author;
};
};
/** How a condition for merging was met (PR-17). */
export type MergeConditionMet = {
  /** The branch rule that asked for it. Absent if it always applies. */
  rule?: string | null;
  what: MergeCondition;
  /** Someone waived it instead. */
  waived?: boolean;
};
/** What a merge would come to, as it was last worked out. It says nothing once either side moved. */
export type MergeTrial = {
  /** Where the target branch was. */
  onto: Oid;
  head: Oid;
  /** Where the two parted. */
  base?: Oid | null;
  /** All the files as they would be. Absent if the two do not go together. */
  tree?: Oid | null;
  /** A commit with those files, for checks to run on. */
  commit?: Oid | null;
  /** Files that both sides changed in ways that do not go together. */
  conflicts: (string)[];
};
export type Message = {
  id: string;
  /** `channel:…`, `thread:…`, or the object it is about. */
  conversation: string;
  /** Its place in the conversation, from 1. */
  n: number;
  place: Scope;
  channel?: string | null;
  by: string;
  at: number;
  /** Markdown. `@ada` mentions, and `ticket:k3f9` links. */
  text: string;
  /** It was written by an agent, a workflow or a connected program, not by a person on screen. */
  automatic: boolean;
  /** A step of a workflow posted it, in the name of whoever owns the workflow. */
  workflow?: boolean;
  /** How it got here, unless it was written in the web app: `mcp`, `api`, `cli`, or `run`. */
  route?: string | null;
  /** The program that wrote it for them. It is shown as posted by that program (ACC-11). */
  client?: string | null;
  /** The run it came from. */
  run?: string | null;
  /** The person an agent wrote it for. */
  asked_by?: string | null;
  /** Where the text came from, and whether agents may rely on it (ACC-14). */
  origin: Origin;
  urgent?: boolean;
  edited_at?: number | null;
  /** Who deleted it. Its text and files are gone. */
  deleted_by?: string | null;
  /** The log position of its newest change, counting reactions and replies. */
  changed: number;
  /** Identifiers of files. Read them with `files.get`. */
  files?: (string)[];
  /** Objects the text links to. */
  objects?: (string)[];
  /** It is here because this object's discussion is followed here. Its thread is that discussion. */
  shows?: string | null;
  /** The part of the object it is about, such as `pull:12#line-3`. Whoever owns the object keeps what that means. */
  part?: string | null;
  /** This only repeats a reply from a thread, which has this identifier. */
  repeats?: string | null;
  /** For a reply that was also sent to the channel: the message that repeats it there. */
  repeated_in?: string | null;
  decision?: string | null;
  /** What was made from it, such as a ticket. */
  became?: (string)[];
  progress?: MessageProgress | null;
  pinned?: boolean;
};
/** A message on its own, away from its conversation. */
export type MessageFound = {
  message: MessageShown;
  /** What the conversation is called, for you. */
  place_name: string;
};
/** A lengthy task told in one message that changes, instead of many (CHAT-8). */
export type MessageProgress = {
  state: TaskState;
  /** What is going on now, in a few words. */
  note?: string;
};
/** A message as one reader sees it. */
export type MessageShown = {
  id: string;
  /** `channel:…`, `thread:…`, or the object it is about. */
  conversation: string;
  /** Its place in the conversation, from 1. */
  n: number;
  place: Scope;
  channel?: string | null;
  by: string;
  at: number;
  /** Markdown. `@ada` mentions, and `ticket:k3f9` links. */
  text: string;
  /** It was written by an agent, a workflow or a connected program, not by a person on screen. */
  automatic: boolean;
  /** A step of a workflow posted it, in the name of whoever owns the workflow. */
  workflow?: boolean;
  /** How it got here, unless it was written in the web app: `mcp`, `api`, `cli`, or `run`. */
  route?: string | null;
  /** The program that wrote it for them. It is shown as posted by that program (ACC-11). */
  client?: string | null;
  /** The run it came from. */
  run?: string | null;
  /** The person an agent wrote it for. */
  asked_by?: string | null;
  /** Where the text came from, and whether agents may rely on it (ACC-14). */
  origin: Origin;
  urgent?: boolean;
  edited_at?: number | null;
  /** Who deleted it. Its text and files are gone. */
  deleted_by?: string | null;
  /** The log position of its newest change, counting reactions and replies. */
  changed: number;
  /** Identifiers of files. Read them with `files.get`. */
  files?: (string)[];
  /** Objects the text links to. */
  objects?: (string)[];
  /** It is here because this object's discussion is followed here. Its thread is that discussion. */
  shows?: string | null;
  /** The part of the object it is about, such as `pull:12#line-3`. Whoever owns the object keeps what that means. */
  part?: string | null;
  /** This only repeats a reply from a thread, which has this identifier. */
  repeats?: string | null;
  /** For a reply that was also sent to the channel: the message that repeats it there. */
  repeated_in?: string | null;
  decision?: string | null;
  /** What was made from it, such as a ticket. */
  became?: (string)[];
  progress?: MessageProgress | null;
  pinned?: boolean;
  author: Writer;
  attached?: (Attached)[];
  /** The name of the program that posted it for them. */
  client_name?: string | null;
  reactions: (Reacted)[];
  thread?: ThreadInfo | null;
  /** For a message that shows an object's discussion which you cannot read: only that there is a private conversation. */
  private?: boolean;
  /** The message in a thread that this repeats. */
  original?: Message | null;
};
/** How a pull request's commits are put on a branch (MQ-11). */
export type Method = "merge" | "squash" | "rebase";
export type Milestone = {
  /** Leave it out for a new one. */
  id?: string;
  name: string;
  /** `YYYY-MM-DD`. */
  date?: string | null;
};
export type MilestoneStanding = {
  /** Leave it out for a new one. */
  id?: string;
  name: string;
  /** `YYYY-MM-DD`. */
  date?: string | null;
  progress: HowFar;
};
export type Mine = {
  /** Its name in addresses. */
  org: string;
  name: string;
  /** Who you are there. */
  member: string;
};
export type MirrorHealth = "waiting" | "in_step" | "failing";
/** How a repository and another Git host are kept in step. */
export type MirrorView = {
  direction: Direction;
  /** Such as `github.com`. */
  host: string;
  state: MirrorHealth;
  /** Patterns for the branches it is for. All branches and tags if empty. */
  branches: (string)[];
  /** How many branches and tags are in step. */
  known: number;
  /** Milliseconds since 1970, as are the other times. */
  tried_at?: number | null;
  good_at?: number | null;
  set_by: Author;
  /** What went wrong, and what to do. For those who can write. */
  problem?: string | null;
  /** The whole address, for those who manage the repository. */
  url?: string | null;
  user?: string | null;
};
/** A model and what it costs, in dollars for a million tokens. */
export type Model = {
  /** What the provider calls it, such as `claude-opus-5-6`. */
  name: string;
  /** What people read. The name if left out. */
  title?: string;
  /** How many tokens it can take in. */
  context: number;
  /** How many tokens it can write in one answer. */
  output: number;
  costs?: ModelCosts;
  /** What it costs when more than this many tokens go in, if that is different. */
  long?: ModelLongCosts | null;
  /** Whether it can look at pictures, such as screenshots. */
  sees?: boolean;
};
export type ModelAsksFor = {
  id: string;
  name: string;
  input: unknown;
};
export type ModelCosts = {
  input: number;
  output: number;
  /** Read again from an earlier request. The same as `input` if left out. */
  cache_read?: number | null;
  /** Kept for a later request. The same as `input` if left out. */
  cache_write?: number | null;
};
export type ModelLongCosts = {
  over: number;
  costs: ModelCosts;
};
/** What can be seen of a provider. Its key cannot be read back by anyone. */
export type ModelProvider = {
  id: string;
  name: string;
  kind: ProviderKind;
  /** Where it is reached. */
  address: string;
  models: (Model)[];
  has_key: boolean;
  connected_by: Author;
  /** The position in the log at which it was connected. Earlier ones are preferred. */
  since: number;
  /** The last thing that went wrong with it, in words, until it answers again. */
  trouble?: string | null;
  /** How it went when someone last tried it with `providers.try`, since its settings changed. */
  tried?: ProviderTry | null;
};
/** An answer exactly as the provider gave it. It goes back unchanged in every later request, which providers check, and which keeps what they have cached usable. */
export type ModelRaw = {
  kind: ProviderKind;
  content: unknown;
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
  input: number;
  output: number;
  cache_read: number;
  cache_write: number;
};
/** One move, as asked for. */
export type Move = {
  /** In full, such as `refs/heads/main` or `refs/tags/v1`. */
  name: string;
  /** Where it is now, as far as you know. Absent if it does not exist. The move is refused if it has moved since. */
  from?: Oid | null;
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
  path: string;
  /** The commit to look from. */
  at: Oid;
};
/** Lines that were taken out in one place and put in at another, apart from their indentation. */
export type MovedLines = {
  from: string;
  /** The first line as it was, counted from 1. */
  from_line: number;
  to: string;
  /** The first line as it is now, counted from 1. */
  to_line: number;
  lines: number;
};
/** Where a repository went. Whoever could read it here is sent on. */
export type MovedTo = {
  repo: string;
  /** The organization, as it is in addresses. */
  org: string;
  /** Its name there when it arrived. It goes on leading there after another change of name. */
  name: string;
  /** Milliseconds since 1970. */
  at: number;
};
/** How a goal stands, worked out from its tickets that the reader can see. */
export type Movement = {
  stand: GoalStand;
  /** Who holds its tickets now, people and agents. */
  workers: (string)[];
  /** How many of its tickets wait for an answer or a review. */
  waiting: number;
  /** What they wait for, such as `decision:…` or `pull:…`. The first few that the reader can see. */
  waits_for: (string)[];
  /** Tickets that anyone could start now. */
  ready: number;
  /** Tickets that wait on other work. */
  blocked: number;
  /** When a ticket was last begun, handed on or finished. Only for a goal that nobody works on. */
  quiet_since?: number | null;
  /** What was typed about it disagrees with this. */
  doubt?: Doubt | null;
};
/** What a value in the input stands for. */
export type Named = {
  /** As it is in the input, such as `k3f9`. */
  value: string;
  about: string;
  title: string;
};
export type NamedFile = {
  path: string;
  line?: number | null;
  /** Whether this version changed it. */
  changed: boolean;
};
/** Something that needs you. */
export type Need = {
  /** The object, such as `pull:12`. */
  about: string;
  title?: string | null;
  place: Scope;
  kind: NeedKind;
  /** What it needs from you, in one sentence. */
  what: string;
  /** What it belongs to: its tickets, and the goals that those serve, such as `project:x7k2`. */
  part_of?: (string)[];
  /** The beginning of what someone wrote to you, where that is what needs you. */
  said?: string | null;
  /** The members who cannot go on until you did it. */
  holds_up: (string)[];
  /** How many tickets and other pieces of work wait for it. */
  work: number;
  /** It was marked as urgent, or its day has come. */
  urgent: boolean;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  /** Since when, in milliseconds since 1970. */
  since: number;
  /** What settles it or takes it a step further, the likeliest first. Empty if you have to look at it before you can decide, as with a review. */
  actions: (NeedAction)[];
  /** Everyone who asks this, if several ask the same. The actions answer all of them. To answer one separately, leave its decision out of the input. */
  same?: (SameQuestion)[];
};
/** Something you can do about it right there. */
export type NeedAction = {
  /** What to call it, if not by the name of the operation, such as an option of a decision. */
  label?: string | null;
  /** The operation that does it, and what to give it. */
  op: string;
  input: unknown;
  /** What happens then, where whoever asks said so. */
  then?: string | null;
  /** Whoever asks would take this one. */
  recommended?: boolean;
};
export type NeedKind = "decision" | "review" | "change" | "ticket" | "conversation" | "request" | "look" | "failure";
/** One thing that is still needed. */
export type Needed = {
  what: NeededWhat;
  /** What is needed, in plain words. */
  text: string;
  waits: NeededFrom;
  /** Whom it waits on, where that is known. */
  who?: (Subject)[];
  /** Files, checks, or objects it is about. */
  about?: (string)[];
  /** The branch rule that asks for it, if one does. */
  rule?: string | null;
  resolve?: NeededAction | null;
};
/** The operation that settles it, and what to give it. */
export type NeededAction = {
  op: string;
  input: unknown;
};
/** Whose move it is. */
export type NeededFrom = "author" | "reviewers" | "checks" | "writer" | "manager" | "others";
export type NeededWhat = "draft" | "branch_gone" | "conflicts" | "changes_requested" | "check_failed" | "check_waiting" | "approvals" | "evidence" | "rules" | "untrusted" | "before" | "nothing_to_merge" | "commits" | "corrected" | "threads" | "left_queue" | "policy" | "flagged" | "queue";
/** A ticket to create as part of something larger. */
export type NewTicket = {
  /** What to call it in the changes after this one, as `$name`. */
  name?: string | null;
  title: string;
  description?: string | null;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority?: number | null;
  /** A member's identifier. Someone who only assigns a ticket does not hold it. */
  assignee?: string | null;
  /** All of its labels. */
  labels?: (string)[] | null;
  estimate?: number | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  project?: string | null;
  milestone?: string | null;
  cycle?: string | null;
  /** Repositories the work is in. */
  repositories?: (string)[] | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs?: (string)[] | null;
  /** The team's own fields. `null` clears one. */
  fields?: Record<string, unknown> | null;
  /** All of its acceptance criteria, one sentence each. Those whose words do not change keep their evidence. */
  criteria?: (string)[] | null;
  /** What the ticket asks of its criteria before it is done. */
  proof?: Proof | null;
  /** The team of the request, if left out. */
  team?: string | null;
  backlog?: boolean;
  blocked_by?: (string)[];
  parent?: string | null;
};
/** Something that cannot come along, or not all of it. */
export type NotImported = {
  /** What it is called there. */
  key: string;
  /** The part of it, if the rest is imported. */
  part?: string | null;
  why: string;
  /** What to do about it. */
  instead?: string | null;
};
export type NotStartedReason = "condition" | "overlap" | "too_many" | "loop" | "emergency" | "paused" | "access" | "broken";
/** What the holder leaves for whoever comes next (TKT-13). */
export type Note = {
  ticket: string;
  team: string;
  seq: number;
  at: number;
  author: Author;
  /** What has been done. */
  progress: string;
  /** What was learned, including what did not work. */
  findings: string;
  /** What to do next. */
  next: string;
  origin: Origin;
};
/** What it is to whoever is told. */
export type NoticeKind = "decision" | "request" | "mention" | "outcome" | "news";
/** Why someone was told. */
export type NoticeReason = "asked" | {
  team: string;
} | "yours" | "manages" | "mentioned" | {
  follows: string;
};
/** How everything of one kind from one source reaches someone. */
export type NoticeRoute = {
  kind: NoticeKind;
  source: NoticeSource;
  routes: NoticeRoutes;
};
/** By which ways one sort of thing reaches someone. */
export type NoticeRoutes = {
  /** The inbox. */
  app: boolean;
  /** A notification of the browser: of one where Plumbline is open, and of those in `inbox.devices` also while it is closed. */
  browser: boolean;
  /** An email, a few minutes later unless it was dealt with by then. */
  email: boolean;
  /** The email that sums up each day. */
  summary: boolean;
};
/** Who caused it. */
export type NoticeSource = "person" | "agent" | "plumbline";
/** One thing that happened. */
export type Notification = {
  /** What happened, in one sentence. */
  what: string;
  kind: NoticeKind;
  /** Why you were told. */
  why: NoticeReason;
  /** Whoever did it. Absent if Plumbline did it by itself. */
  by?: Author | null;
  /** How many times it happened. */
  times: number;
  /** Milliseconds since 1970. */
  at: number;
  /** It waits for something to be done, and clears itself when it is. */
  waits: boolean;
  open: boolean;
};
/** The lines a comment is about, as they are now. */
export type Now = {
  from: number;
  to: number;
};
/** That a repository can be taken over by whoever has the code. */
export type Offered = {
  by: Author;
  /** Milliseconds since 1970, as is the other. */
  at: number;
  /** When the code stops working. */
  until: number;
};
/** A Git object identifier: 40 hexadecimal digits. */
export type Oid = string;
export type OneCheckGiven = {
  check: string;
  gives: CheckGiven;
};
/** Where one piece of content came from. Made by [`crate::Tx::origin`], and kept beside the content. */
export type Origin = {
  /** Identifies the exact content, which is what someone accepts. */
  hash: string;
  /** Absent when it was trusted from the start. */
  untrusted?: Untrusted | null;
};
/** A DSSE envelope, as `cosign` and others read it. */
export type OriginEnvelope = {
  payloadType: string;
  /** The statement, in base64. */
  payload: string;
  signatures: (OriginSignature)[];
};
export type OriginKey = {
  id: string;
  /** Ed25519, as a PEM file. */
  pem: string;
};
export type OriginSignature = {
  keyid: string;
  /** Ed25519, in base64. */
  sig: string;
};
export type OriginStated = {
  run: string;
  at: number;
  item: number;
  name: string;
  made_at: number;
  /** The statement in the envelope. Left out if the signature does not fit it any more. */
  statement?: Record<string, unknown> | null;
  envelope: OriginEnvelope;
};
/** Evidence that is linked to no claim, in one line each. */
export type OtherEvidence = {
  id: string;
  check: string;
  kind: EvidenceKind;
  ended: CheckEnded;
  strength: EvidenceStrength;
  current: boolean;
  reported: boolean;
};
/** The other piece of work, as far as the reader may know it. */
export type OtherWork = {
  /** Such as `ticket:k3f9`, `pull:12`, or `run:…`. */
  subject: string;
  title: string;
  holder?: string | null;
  /** What was last noted as done, if anything was. */
  progress?: string | null;
  noted_at?: number | null;
  /** Pull requests with its changes. */
  pulls: (string)[];
  /** How many files it has changed so far. */
  files: number;
};
export type Outcome = "open" | "answered" | "withdrawn" | "expired";
/** A check that counts only as one member reports it (CI-19). */
export type OutsideCheck = {
  check: string;
  /** The member that the service signs in as. What anyone else reports under this name does not count. */
  by: string;
};
export type OutsideService = {
  id: string;
  name: string;
  about: string;
  /** Where it is reached, if everyone uses the same address. */
  address?: string | null;
  /** What to give as address, if you have the service to yourself. */
  own_address?: string | null;
  /** What to give as key, and where to get it. Nothing if it needs none. */
  key?: string | null;
  key_optional: boolean;
  tools: (ConnectionTool)[];
  /** How to make it start workflows, if it can. */
  setup?: string | null;
  /** The service makes the secret for that. If not, you make one. */
  gives_secret: boolean;
  /** Some of what it can say that happened. */
  examples: (string)[];
};
export type OverlapOut = {
  id: string;
  /** The piece of work that was asked about. */
  this: string;
  other: OtherWork;
  /** Code that both change, by file. Worked out from the changes. */
  code: (SameCode)[];
  /** How alike the titles are, in percent, if they seem to ask for the same thing. Only a suggestion. */
  alike?: number | null;
  since: number;
  /** Nobody has looked at it, or there is more than when someone did. */
  open: boolean;
  settled?: OverlapSettled | null;
  /** The reader can say how both go on. */
  can_settle: boolean;
};
export type OverlapSettled = {
  how: SettledHow;
  by: Author;
  at: number;
};
/** One line that says who owns some paths. */
export type Owned = {
  line: number;
  pattern: string;
  /** Nobody, if empty: these paths need no owner's review. */
  owners: (Subject)[];
};
export type PackageFile = {
  path: string;
  packages: number;
  /** It is not as its tool writes it, so nothing is known about what it names. */
  unreadable: boolean;
};
/** Something to fill in when the template is used. Texts have it as `{{name}}`. */
export type Parameter = {
  name: string;
  about?: string;
  /** Used when nothing is given. Without one, it has to be given. */
  default?: string | null;
};
export type PartView = {
  /** Its folder. Empty for everything that is in no other part. */
  path: string;
  /** The package it is, if it is one. */
  package?: string | null;
  files: number;
  /** Absent while nobody said, and its code does not either. */
  does?: Does | null;
  /** The parts it depends on, by their folders. */
  uses: (string)[];
  /** The parts that depend on it. */
  used_by: (string)[];
  /** What should always hold for it. */
  claims: Claims;
  /** How many changes it had in the last 30 days, and when the last one was. */
  changes: number;
  changed_at?: number | null;
  /** The last time that a person read, reviewed or approved something in it. */
  looked?: LastLook | null;
  /** It changes often, and no person looked at it for a week or longer: how many changes nobody has seen. */
  unseen?: number | null;
};
export type Passed = {
  check: string;
  run: string;
};
export type PasskeyInfo = {
  id: string;
  name: string;
  /** Milliseconds since 1970, as are the others. */
  created: number;
  last_used: number;
};
export type PastEvent = {
  position: EventPosition;
  event: unknown;
};
/** How a claim stood on the main branch from one moment on (EV-23). */
export type PastStanding = {
  repo: string;
  claim: string;
  seq: number;
  at: number;
  commit: Oid;
  standing: ClaimStanding;
  /** The pull request that brought the code it is about, such as `pull:12`. */
  pull?: string | null;
};
export type PausedHold = {
  /** The pause, as in `fleet.steering`. */
  by: string;
  /** How much time was left, in milliseconds. Absent if the clock did not run. */
  left?: number | null;
};
export type Pending = {
  org: string;
  /** Why it did not work. Being worked on, if left out. */
  refused?: string | null;
};
/** Who and when, as the commit says. Anyone can write anything here. */
export type Person = {
  name: string;
  email: string;
  /** Milliseconds since 1970. */
  at: number;
};
/** Why a piece was picked. */
export type PickReason = "permissions" | "money" | "data_deletion" | "concurrency" | {
  marked: string;
} | {
  added: string;
} | {
  complex: number;
} | "not_covered";
/** A reader added a piece of code to the critical ones, or took one away (EV-12). */
export type PickedCode = {
  repo: string;
  on: string;
  path: string;
  /** The function or type. Without one, the file's changes outside of any. */
  name?: string | null;
  shown: boolean;
  said: SaidAbout;
};
/** A picture that a machine made, for a model that can see. */
export type Picture = {
  /** `image/png`, `image/jpeg`, `image/gif` or `image/webp`. */
  media: string;
  /** In base 64. */
  data: string;
};
/** Lines next to each other that came from the same commit. */
export type Piece = {
  /** The first of them, counted from 1. */
  line: number;
  count: number;
  /** Absent if they are older than the search went. */
  commit?: Oid | null;
  /** What the file was called then, and where the first of the lines was in it. */
  path: string;
  line_then: number;
};
/** A file with a pipeline of another service, and what it becomes. */
export type PipelineFile = {
  path: string;
  workflows: (ConvertedPipeline)[];
  /** Why nothing could be made of it. */
  problem?: string | null;
};
/** A part that needs a person. */
export type PipelineNote = {
  /** In the pipeline, from 1. */
  line: number;
  /** What it is about, as it is written there. */
  part: string;
  why: string;
  instead: string;
};
/** A place and its visibility. */
export type Place = {
  scope: Scope;
  name: string;
  visibility: VisibilityName;
};
export type PlaceChange = {
  place: Scope;
  /** Who can do more there. */
  gain: (ReachChange)[];
  /** Who can do less there. */
  lose: (ReachChange)[];
};
export type PollChoice = {
  label: string;
  /** What happens if it is chosen. */
  consequence?: string;
  /** Choosing it approves something. It then cannot be what happens when nobody answers. */
  approves?: boolean;
  /** What would be done if it is chosen, exactly. Plumbline tries it without keeping anything, and shows whoever decides what it touches. Only a question that says this can be settled by a standing answer. */
  does?: DecisionDoes | null;
};
/** What others see about someone now. */
export type PresenceNow = {
  emoji: string;
  text: string;
  /** They are off, or do not want to be disturbed. */
  quiet: boolean;
  /** When messages reach them again, if they are quiet. */
  back_at?: number | null;
};
/** Something in a settings file that has no effect as it is. */
export type Problem = {
  line: number;
  text: string;
};
export type ProgramView = {
  name: string;
  website?: string | null;
  /** The host it belongs to. Absent for a program on your own machine, where nobody can check what it says about itself. */
  host?: string | null;
};
/** What a submitter is told about where their ticket is. Nothing about how the team works. */
export type Progress = "started" | "done" | "received" | "planned" | "closed";
export type Project = {
  id: string;
  name: string;
  /** What should be true when it is done. */
  goal: string;
  /** The teams that work on it, the one that leads it first. */
  teams: (string)[];
  lead?: string | null;
  state: ProjectState;
  start?: string | null;
  target?: string | null;
  milestones: (Milestone)[];
  /** The larger goal it serves. */
  initiative?: string | null;
  /** Projects that have to be done before this one can be. */
  after: (string)[];
  /** From the latest update. */
  health?: Health | null;
  created_by: Author;
  created_at: number;
  changed_at: number;
  ended_at?: number | null;
  /** Who set its state, and when. Absent if nobody has since it was created. */
  state_by?: Author | null;
  state_at?: number | null;
  origin: Origin;
};
/** One line about a project. */
export type ProjectBrief = {
  project: Project;
  /** Whether it moves, waits for a person or is stuck, and who works on it. */
  now: Movement;
  percent: number;
  tickets: number;
  forecast?: Forecast | null;
  likely_late: boolean;
};
/** What the lead tells everyone now and then. */
export type ProjectReport = {
  project: string;
  seq: number;
  at: number;
  by: Author;
  health: Health;
  text: string;
  origin: Origin;
};
export type ProjectState = "active" | "paused" | "done" | "cancelled" | "planned";
export type Promised = "answer" | "resolve" | "review";
/** What a ticket asks of its acceptance criteria before it is done. */
export type Proof = "none" | "supported" | "accepted";
/** A property that fails, became weaker, or is no longer checked. */
export type PropertyToLookAt = {
  claim: string;
  text: string;
  standing: ClaimStanding;
  /** It was better supported before. */
  weaker: boolean;
  /** Something was linked to it and gives no current result any more. */
  stopped: boolean;
};
export type Proposal = {
  id: string;
  team: string;
  goal: string;
  /** The ticket to break up. What is created becomes part of it. */
  ticket?: string | null;
  state: ProposalState;
  asked_by: Author;
  asked_at: number;
  /** Who should write it. Anyone can, if left out. */
  writer?: string | null;
  /** Who wrote or edited it last. */
  written_by?: Author | null;
  written_at?: number | null;
  /** What to know when judging it, such as what was left out and why. */
  remarks: string;
  changes: (Change)[];
  /** The tickets it became. */
  tickets: (string)[];
  origin: Origin;
};
/** A rule that someone would like. It binds nobody. */
export type ProposalOut = {
  id: string;
  place: Scope;
  /** Goes up by one with each change to the text. */
  version: number;
  /** The operation that sets it, and what it takes. */
  op: string;
  input: unknown;
  reason: string;
  /** The rule that it changes, and the version of it that the text was written for. */
  rule?: string | null;
  written_for?: number | null;
  by: Author;
  at: number;
  state: RuleProposalState;
  /** Who closed it, and what they said. */
  closed?: RuleProposalClosed | null;
  /** How it would read. */
  reads: RuleReads;
  /** How the rule that it changes reads now. */
  now?: RuleReads | null;
  /** The rule it changes is not the one it was written for any more, so nobody can agree to it before its text is brought up to date. */
  out_of_date: boolean;
  can_agree: boolean;
};
export type ProposalState = "created" | "dropped" | "asked" | "written";
export type Provider = {
  oidc: {
  /** Its address, exactly as it writes it itself. */
  issuer: string;
  /** What it calls Plumbline. */
  client: string;
};
} | {
  saml: {
  /** What it calls itself, its entity ID. */
  issuer: string;
  /** Where it signs people in. */
  address: string;
  /** In PEM. Two while it changes from one to the other. */
  certificates: (string)[];
};
};
/** A group of the provider that a team can follow. */
export type ProviderGroup = {
  id: string;
  name: string;
  /** How many people are in it. */
  people: number;
};
/** The kind of service a model is reached through. */
export type ProviderKind = "anthropic" | "compatible";
/** How trying a model went. */
export type ProviderTry = {
  state: ProviderTryState;
  /** The model that was asked. */
  model: string;
  at: number;
  /** In millionths of a dollar. */
  cost: number;
  /** What was set aside for it until it answers. */
  aside?: number;
};
export type ProviderTryState = "asked" | "works" | "failed";
export type PublishingItem = {
  workflow: string;
  /** Left out if you cannot see the workflow. */
  workflow_name?: string | null;
  to: Scope;
  /** Left out if you cannot see the place, and for services outside Plumbline. */
  to_name?: string | null;
  by: Author;
  at: number;
};
/** What tickets need to know about a pull request, reported by its area like [`Outside`]. */
export type Pull = {
  id: string;
  /** The place of its repository. */
  scope: Scope;
  title: string;
  branch: string;
  state: PullState;
  /** Something in PR-4 waits on its author (TKT-24). */
  needs_work: boolean;
  /** Someone with write access opened it, or accepted its links. Until then they count for nothing. */
  counts: boolean;
  /** Tickets it closes. */
  closes: (string)[];
  /** Pull requests it comes after, including those below it in a stack. */
  after: (string)[];
  /** Since when it has waited only on others. Kept here, whatever is reported. */
  waiting_since?: number | null;
  /** The log position at which it merged. Kept here too. */
  merged?: number | null;
};
/** A pull request about a ticket that has not merged. */
export type PullAboutTicket = {
  id: string;
  title: string;
  state: PullState;
  /** Its latest commit. */
  head: string;
  /** What runs that did something to it have spent, in millionths of a dollar. */
  spent: number;
};
/** A branch, which can be in a fork. */
export type PullBranch = {
  repo: string;
  branch: string;
};
export type PullCheck = {
  check: string;
  state: PullCheckState;
  /** A branch rule asks for it. */
  required: boolean;
  run?: string | null;
  /** Milliseconds since 1970. */
  at?: number | null;
};
/** How a check has settled on the contents that would land. */
export type PullCheckState = "passed" | "failed" | "waiting";
export type PullConflict = {
  path: string;
  why: ConflictWhy;
  /** The file piece by piece. Empty if it is not about lines. */
  parts: (ConflictPart)[];
  /** Merged pull requests that changed this file on the target branch since the two parted. */
  causes: (Cause)[];
  /** It can be settled here. Otherwise it needs Git, or an agent. */
  simple: boolean;
};
/** A proposed change to a branch. */
export type PullRequest = {
  /** Counts up through the organization. */
  id: number;
  /** The repository it goes into. */
  repo: string;
  title: string;
  /** What was asked and what this changes, in plain words. */
  description: string;
  origin: Origin;
  author: Author;
  /** Who asked the author for it. */
  asked_by?: string | null;
  state: PullRequestState;
  from: PullBranch;
  /** The branch it goes into. */
  into: string;
  /** The last commit of the change. */
  head: Oid;
  /** How many versions there have been. */
  versions: number;
  /** Whether the commits can be relied on (ACC-14). */
  content: Origin;
  /** Everyone whose commits it has or had. */
  contributors: (Contributor)[];
  /** The last commit when the description was written or confirmed. */
  described: Oid;
  /** Its author said what they were unsure of, or that there was nothing (PR-19). */
  said_unsure?: boolean;
  /** Tickets it closes when it merges. */
  closes: (string)[];
  /** Someone with write access stands behind those links. */
  links_count: boolean;
  /** Pull requests that have to merge first. */
  after: (number)[];
  reviewers: (ReviewAsked)[];
  /** Owners of changed files who were asked because of that. Each is asked once, so taking a request back lasts. */
  owners_asked?: (Subject)[];
  auto?: Auto | null;
  /** Someone wants a person to merge it, so no policy does. */
  by_hand?: boolean;
  /** Something it still needs waits on its author (TKT-24), as of the last look. */
  needs_work: boolean;
  /** The first thing it still needs, as of the last look. Absent once it is queued or finished, or if no rule holds it back. */
  waits_for?: WaitsFor | null;
  rules_accepted?: RulesAccepted | null;
  left_queue?: LeftQueue | null;
  trial?: MergeTrial | null;
  /** Milliseconds since 1970. */
  created_at: number;
  updated_at: number;
  closed_at?: number | null;
  landed?: Landed | null;
  /** The merged pull request that this one takes back. */
  reverts?: number | null;
};
export type PullRequestState = "draft" | "open" | "merged" | "closed" | "queued";
export type PullState = "draft" | "open" | "queued" | "merged" | "closed";
/** What a pull request knows about one comment and the replies to it. */
export type PullThreadView = {
  pull: number;
  repo: string;
  /** The identifier of the message that began it. */
  id: string;
  by: Author;
  /** Written by a person on screen, and not by an agent or a program. */
  by_person: boolean;
  /** Milliseconds since 1970. */
  at: number;
  on?: ChangedLinesAt | null;
  /** Where the file was at that time, for lines as they were before the change. */
  base?: Oid | null;
  /** What those lines should be instead. */
  suggestion?: string | null;
  origin: Origin;
  /** The commit that took the suggestion. */
  applied?: Oid | null;
  /** What a program reports about here. It has one comment for each, and changes it. */
  topic?: string | null;
  /** How often it was changed since. */
  updates: number;
  /** The person who thought it worth everyone's attention. */
  promoted?: Author | null;
  resolved?: ThreadResolved | null;
  /** Where the lines are in the latest version. Absent if they changed since, or if it is not about lines. */
  now?: Now | null;
};
/** An open pull request with claims that fail, or that weakens checks. */
export type PullToLookAt = {
  /** Such as `pull:12`. */
  on: string;
  title: string;
  position: EvidencePosition;
};
/** The commits of a pull request at one time (PR-5). */
export type PullVersion = {
  pull: number;
  repo: string;
  /** Counts from 1. */
  number: number;
  head: Oid;
  /** Where it left the target branch, as that was then. */
  base?: Oid | null;
  by: Author;
  why: VersionWhy;
  /** Milliseconds since 1970. */
  at: number;
};
/** At `at`, in characters of the text before the edit, takes out `remove` characters and puts in `insert`. */
export type Put = {
  at: number;
  remove?: number;
  insert?: string;
};
export type PutOffIn = {
  ticket: string;
  /** Milliseconds since 1970. Leave it out to take the date away. */
  until?: number | null;
};
export type Quality = {
  /** Runs or tasks that began. */
  runs: number;
  /** In millionths of a dollar. */
  cost: number;
  open: number;
  /** Merged, and not taken back. */
  merged: number;
  reverted: number;
  abandoned: number;
  /** Changes for which a reviewer asked for more at least once. */
  sent_back: number;
  /** About how long people spent on the changes, in milliseconds. */
  human: number;
};
export type QualityVersion = {
  version: number;
  quality: Quality;
};
export type QualityWeek = {
  /** The end of these 7 days. The last ones end now. */
  until: number;
  quality: Quality;
};
export type QueueCauseCount = {
  cause: QueueRemovalCause;
  times: number;
};
/** A check that has to pass on a combined version. */
export type QueueCheck = {
  name: string;
  /** It passed before on exactly these contents, in this run. */
  before?: string | null;
  tries: (QueueTry)[];
  /** How many of them are from an earlier test of the same contents, for the same entry. */
  carried?: number;
  /** It cannot be tried again, although the limit would allow it. */
  over?: boolean;
  /** This run passed without trying again what failed before for one of the pull requests, so it does not count, and the check runs once more. */
  redo?: string | null;
  /** This run passed, and tests that failed before are still being tried in it. It counts, or not, once the run has ended. */
  awaits?: string | null;
};
export type QueueCheckCount = {
  check: string;
  times: number;
};
/** How far the workflows of a repository are with a check that a branch asks for. */
export type QueueCheckGiven = "ready" | "nothing" | "off" | "not_for_queue";
export type QueueCheckShown = {
  name: string;
  verdict: QueueVerdict;
  /** It failed and then passed on the same contents. */
  unreliable: boolean;
  /** How many times it failed on exactly these contents in earlier tests. */
  failed_before: number;
  /** Why nothing will say how it went, if no workflow gives this check here. The entry leaves when the time for its test is over. */
  missing?: QueueCheckGiven | null;
};
export type QueueDay = {
  /** Milliseconds since 1970. */
  day: number;
  merged: number;
  removed: number;
  /** From being queued to being merged, in milliseconds: half of them took no longer than this. */
  usual_time?: number | null;
  /** And nine of ten no longer than this. */
  long_time?: number | null;
  tests: number;
  /** Tests that failed. */
  failed: number;
  /** How many times an entry had to be tested once more. */
  retests: number;
  /** In millionths of a dollar. */
  cost: number;
};
/** What held an entry up that others did, by how often (MQ-6). */
export type QueueDelays = {
  urgent: number;
  pauses: number;
  freezes: number;
};
/** One pull request in the queue, or a stack of them that lands as one. */
export type QueueEntry = {
  id: string;
  repo: string;
  branch: string;
  /** The lowest of a stack first. */
  pulls: (QueuedPull)[];
  state: QueueEntryState;
  /** Who queued it, with all their limits, because it is them who merges. */
  by: Actor;
  /** It was queued because someone asked for it to merge once it is ready. */
  automatic: boolean;
  bypass?: Bypass | null;
  priority: QueuePriority;
  /** Ahead of everything else. */
  urgent: boolean;
  /** How many times something that came later went ahead of it. */
  overtaken: number;
  delays: QueueDelays;
  /** How many times it was tested. */
  tests: number;
  /** Milliseconds since 1970. */
  at: number;
  ended?: number | null;
  history: (QueueNote)[];
  removal?: QueueRemoval | null;
  /** What the branch moved to. */
  commit?: Oid | null;
};
export type QueueEntryState = "testing" | "merged" | "removed" | "waiting" | "passed";
export type QueueHalt = {
  by: Author;
  reason: string;
  /** Milliseconds since 1970. */
  at: number;
  /** When it ends by itself. A pause that a person set can go on until someone ends it. */
  until?: number | null;
  /** An agent set it. Only a person can make it last longer. */
  by_agent?: boolean;
};
/** Something that happened to an entry. */
export type QueueNote = {
  /** Milliseconds since 1970. */
  at: number;
  what: QueueStep;
};
/** What a pull request adds to a combined version. */
export type QueuePart = {
  entry: string;
  pull: number;
  before: Oid;
  commit: Oid;
};
export type QueuePriority = "low" | "normal" | "high";
/** A pull request, as short as a queue shows it. */
export type QueuePull = {
  id: number;
  title: string;
  author: Author;
  /** The version that was queued. */
  head: Oid;
};
/** Why an entry is not in the queue any more, with what shows it (MQ-4). */
export type QueueRemoval = {
  cause: QueueRemovalCause;
  /** In plain words. */
  text: string;
  /** Who took it out, if someone did. */
  by?: Author | null;
  /** The test that showed it. */
  test?: string | null;
  /** Checks that failed, or files that do not go together. */
  about: (string)[];
  /** The pull requests it does not go together with, if that is the cause. */
  with: (number)[];
  /** Whether that is still being found out. */
  asking?: boolean;
};
/** Why an entry left without merging. */
export type QueueRemovalCause = "check_failed" | "timed_out" | "branch_gone" | "untried" | "conflict" | "nothing_left" | "policy" | "changed" | "by_hand";
/** An entry, and where it stands. */
export type QueueRow = {
  entry: QueueEntry;
  pulls: (QueuePull)[];
  /** Its place in line, from 1. Absent once it is out. */
  place?: number | null;
  /** Why it is where it is. */
  why: string;
  /** When it should merge, in milliseconds since 1970, if everything passes and tests take as long as they usually do. Absent while nobody can tell. */
  expected?: number | null;
};
/** How a queue works. Every number has a value when nobody has set one. */
export type QueueSettings = {
  /** The most entries that are tested and merged together. */
  most?: number;
  /** Wait until there are this many to test together. */
  least?: number;
  /** But no longer than this many minutes. */
  wait_minutes?: number;
  /** How many groups are tested at the same time, each on the expectation that those ahead pass. */
  at_once?: number;
  /** How many times a failed check is tried again on the same contents. */
  retries?: number;
  /** How many times later entries may go ahead of one. */
  overtakes?: number;
  /** How many times a pull request can be removed for a failed or timed-out check before its own contents have to change. No limit, if absent. Those that merge with no person involved always have one, and for them the same contents count in every pull request. */
  failures?: number | null;
  /** A test that takes longer than this has failed. */
  test_minutes?: number;
  /** How many hours a pause or a freeze by an agent can last. 0 if agents cannot set one. */
  agent_hours?: number;
};
export type QueueShort = {
  repo: string;
  repo_name: string;
  branch: string;
  waiting: number;
  testing: number;
  paused: boolean;
  frozen: boolean;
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
  test: string;
  check: string;
};
} | {
  moved: {
  priority: QueuePriority;
  urgent: boolean;
  by: Author;
  reason: string;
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
  id: string;
  repo: string;
  branch: string;
  entries: (string)[];
  /** Pull requests ahead of it that are part of what is tested and were not merged yet. */
  ahead: (number)[];
  /** What it is built on: where the branch was, or the commit of the group ahead. */
  onto: Oid;
  /** In order. The last one has the commit that is tested. */
  parts: (QueuePart)[];
  commit: Oid;
  tree: Oid;
  checks: (QueueCheck)[];
  trouble?: QueueTrouble | null;
  begun: boolean;
  /** Milliseconds since 1970. */
  at: number;
  /** When it has taken too long. */
  until: number;
  ended?: number | null;
  /** How it ended, once it has. */
  passed?: boolean | null;
  /** Not a group of the queue: it finds out which entry another one does not go together with. */
  asks?: boolean;
  /** The test that this is the rest of, when that was split. It has the same contents and so the same result. */
  rest_of?: string | null;
  /** Why what is in it cannot be relied on, if it cannot (ACC-14). */
  untrusted?: Untrusted | null;
  /** Its checks may have passed, and runs still have to make evidence again that the rules ask for (MQ-2). */
  proving?: boolean;
  /** The workflow files that count here as this version has them, because people who manage the repository accepted every change to them (CODE-17). */
  redefined?: (string)[];
  /** In millionths of a dollar. */
  cost: number;
};
/** A test with what its checks come to. */
export type QueueTestShown = {
  test: QueueTest;
  verdict: QueueVerdict;
  checks: (QueueCheckShown)[];
  /** Every run on this version. */
  runs: (string)[];
};
export type QueueTotals = {
  merged: number;
  removed: number;
  /** From being queued to being merged, in milliseconds: half of them took no longer than this. */
  usual_time?: number | null;
  /** And nine of ten no longer than this. */
  long_time?: number | null;
  tests: number;
  /** Tests that failed. */
  failed: number;
  /** How many times an entry had to be tested once more. */
  retests: number;
  /** In millionths of a dollar. */
  cost: number;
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
} | {
  evidence: {
  why: string;
};
};
/** One try of a check. */
export type QueueTry = {
  run: string;
  passed: boolean;
  /** Its run ended without saying anything about the check. */
  silent?: boolean;
  /** Tests that failed before for a pull request, and that this run neither passed nor failed although it was asked to. It does not count as a pass then. The first of them, by name. */
  untried?: (string)[];
  /** Tests that failed before for a pull request and failed again in this run, although it gave the check as passed. The first of them, by name. */
  failing?: (string)[];
  /** Milliseconds since 1970. */
  at: number;
};
export type QueueVerdict = "untested" | "testing" | "passed" | "failed";
/** A pull request in an entry, at the version that was queued. */
export type QueuedPull = {
  pull: number;
  head: Oid;
  /** Stands for what the pull request itself changes. It stays the same when the branch moves on, and when a new commit changes nothing. */
  own: string;
};
/** What someone can do at a place, before and after. */
export type ReachChange = {
  member: string;
  before: LevelName;
  after: LevelName;
};
/** One place that something reaches. */
export type Reached = {
  place: Scope;
  level: LevelName;
};
export type Reacted = {
  emoji: string;
  count: number;
  /** Whether you are one of them. */
  mine: boolean;
  /** The first few, by name. */
  names: (string)[];
};
export type ReadyMadeAgent = {
  name: string;
  about: string;
  /** The most one task may cost, in dollars. */
  dollars?: number | null;
};
/** What it has to be told before it can be used. */
export type ReadyMadeAsks = "team" | "repo" | "channel";
export type ReadyMadeGroup = "code" | "review" | "tickets" | "upkeep" | "operations";
export type ReadyMadeWorkflow = {
  id: string;
  name: string;
  about: string;
  group: ReadyMadeGroup;
  /** What has to be given to add it. */
  asks: (ReadyMadeAsks)[];
  /** What starts it, in words. */
  starts: (string)[];
  /** The agents that work in it. */
  agents: (ReadyMadeAgent)[];
};
/** Why someone has the level they have, one step for each thing that decided it (ACC-7). */
export type Reason = "role" | "visibility" | "given" | "team" | "own" | "not_member" | "nothing" | "sponsor" | "paused" | "asked_by" | "owner" | "helps" | "limit" | "audience";
export type RecordingMoment = {
  /** Milliseconds from the start. */
  at: number;
  text: string;
};
export type Recurring = {
  id: string;
  team: string;
  title: string;
  set: unknown;
  rhythm: Rhythm;
  /** The first day, from which the rhythm is counted. */
  from: string;
  /** The next day on which a ticket is created. Days begin at midnight UTC. */
  next: string;
  /** Skip a time while the ticket before is still open. */
  wait: boolean;
  paused: boolean;
  owner: string;
  /** The tickets it made, latest first, 20 at most. */
  made: (string)[];
  /** Why no ticket came the last time, if something has to be changed first. */
  problem?: string | null;
  origin: Origin;
};
/** Why something was not done, in words the person or agent asking can act on (MCP-8). */
export type Refusal = {
  code: RefusalCode;
  /** What is wrong and what to do instead. */
  message: string;
  /** Facts behind the message, such as who holds the ticket. */
  detail?: unknown;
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
export type Release = {
  id: string;
  repo: string;
  tag: string;
  title: string;
  /** Markdown. */
  notes: string;
  files: (File)[];
  /** Try it before others rely on it. */
  early: boolean;
  /** The commit it is made of. Absent for a draft whose tag does not exist yet. */
  commit?: Oid | null;
  /** The release that it says what changed since. */
  since?: string | null;
  /** The merged pull requests in it, as they were when it was published. */
  pulls: (Included)[];
  made_by: Author;
  /** Milliseconds since 1970. */
  made_at: number;
  /** Absent for a draft, which only those who can write see. */
  published_at?: number | null;
  origin: Origin;
};
export type Remembered = {
  id: string;
  agent: string;
  text: string;
  sources: (Source)[];
  /** Written after reading something from outside that nobody had accepted. */
  untrusted: boolean;
  accepted?: AcceptedBy | null;
  /** The run it was learned in. */
  run: string;
  /** The person who last changed what it says, if one did. */
  corrected_by?: Author | null;
  at: number;
  seq: number;
  /** Trusted runs do not use it until a person accepts it. */
  held_back: boolean;
  /** The names of the places it came from. */
  from: (string)[];
  /** You can correct and accept it. Anyone who sees it can remove it. */
  can_change: boolean;
};
export type Replace = {
  /** A passage exactly as it is in the text. It has to be there once. */
  find: string;
  /** What to put there. Empty takes the passage out. */
  with: string;
};
/** An exact version of a repository's contents. */
export type RepoContents = {
  repo: string;
  commit: string;
};
export type RepoState = "active" | "archived" | "deleted" | "moved";
/** A repository, and what you can do in it. */
export type RepoView = {
  /** Never changes, unlike the name. */
  id: string;
  name: string;
  description: string;
  default_branch: string;
  state: RepoState;
  created_by: Author;
  /** Milliseconds since 1970. */
  created_at: number;
  visibility: VisibilityName;
  /** Your own level: `read`, `write` or `manage`. */
  access: LevelName;
  /** Whether anything has been pushed yet. */
  empty: boolean;
  /** The repository this is a copy of, if you can read that. */
  forked_from?: string | null;
  /** Where it is now, if another organization took it over. */
  moved_to?: MovedTo | null;
  /** How it is doing, if you asked for that in a list. Nothing while it is empty. */
  doing?: Doing | null;
};
/** How the evidence of one repository stands. A property that fails is not also counted as weaker. */
export type RepositoryEvidence = {
  repo: string;
  name: string;
  /** What it says always holds. The next numbers are about these, on the main branch. */
  properties: number;
  supported: number;
  failing: number;
  weaker: number;
  stopped: number;
  /** Properties that fail, became weaker or are no longer checked. */
  to_look_at: number;
  /** The first few of those, worst first. The property catalog has all of them. */
  look_at: (PropertyToLookAt)[];
  /** Open pull requests with claims that fail, or that weaken checks. */
  pulls_to_look_at: number;
  /** The first few of those, worst first. */
  pulls: (PullToLookAt)[];
};
export type Retired = {
  by: Author;
  at: number;
  /** Why it no longer holds. */
  reason: string;
};
/** What a model made of the messages. Everything in it was written by a model, unless it says that a person corrected it. */
export type RetoldOut = {
  id: string;
  /** It is being written. */
  writing: boolean;
  /** Why there is none, and what to do about it. */
  failed?: string | null;
  at: number;
  says: (RetoldStatement)[];
  terms: (CoinedTerm)[];
  /** How many messages are newer, or changed since. */
  behind: number;
};
export type RetoldStatement = {
  text: string;
  /** The messages it rests on, by their `id` in `lines`. */
  from: (string)[];
};
export type RevertBecause = "data_lost" | "data_changed" | "data_only_added" | "no_statements" | "sends" | "sends_nothing" | "unread" | "built_on" | "stacked" | "not_merged" | "nothing_later" | "cannot_tell";
export type RevertFinding = "found" | "not_known" | "not_found";
/** What taking a change back needs, in one word. None of them says that it is safe. */
export type RevertInAWord = "care" | "loses";
export type RevertObstacle = {
  what: RevertObstacleKind;
  found: RevertFinding;
  because: RevertBecause;
  /** Where it shows. At most ten. */
  places: (RevertPlace)[];
  /** Pull requests that depend on it, such as `pull:12`, as far as you can see them. */
  changes: (string)[];
};
export type RevertObstacleKind = "stored_data" | "sent_outside" | "later_changes";
/** A line that shows it. */
export type RevertPlace = {
  path: string;
  line?: number | null;
  text?: string | null;
};
/** What a reviewer said, about which version, having seen which evidence. */
export type Review = {
  pull: number;
  repo: string;
  /** The log position it was given at. */
  id: number;
  by: Author;
  /** The person confirmed it with their own sign-in. */
  in_person: boolean;
  verdict: Verdict;
  text: string;
  origin: Origin;
  version: number;
  head: Oid;
  /** The evidence that was on the pull request. */
  evidence: (string)[];
  /** Milliseconds since 1970. */
  at: number;
  /** The author asked for another look since. */
  answered: boolean;
  set_aside?: SetAside | null;
};
/** Someone who was asked to review. */
export type ReviewAsked = {
  who: Subject;
  by: Author;
  /** Milliseconds since 1970. */
  at: number;
  /** The team that was asked, and gave it to them. */
  team?: string | null;
};
/** One thing in a review, and what was answered. */
export type ReviewEntry = {
  review: string;
  /** As it was when the review started, and once it is answered as it was then. */
  thing: ReviewedAccess;
  /** The people it was put to. */
  reviewers: (string)[];
  /** There is nobody but themselves to confirm it. */
  alone?: boolean;
  outcome?: ReviewOutcome | null;
  /** Who answered. */
  by?: Author | null;
  at?: number | null;
  why?: string | null;
};
export type ReviewOutcome = "kept" | "ended" | "lapsed" | "unanswered" | "gone";
/** Which approvals count, and what else has to be settled in review (PR-5, PR-6, PR-11). */
export type ReviewRules = {
  agents?: AgentApprovals;
  /** Agents with the same sponsor count as independent of each other, and of a team that sponsors them. Agents are never independent of a person who sponsors them, of an agent that added or changed them, or of others it did that to. */
  same_sponsor?: boolean;
  /** Approvals by those who asked for the work or sponsor it do not count. */
  not_by_askers?: boolean;
  /** An approval goes on counting after new commits. */
  keep?: boolean;
  /** Threads begun by people have to be resolved. */
  threads?: boolean;
  /** A pull request that merges by itself may contain what nobody with write access accepted. It will then run with this branch's secrets (ACC-14). */
  allow_untrusted?: boolean;
};
export type ReviewShow = "yours" | "open" | "all";
/** Something that gives access, as it is now. */
export type ReviewedAccess = {
  /** Such as `member:k3f9`, `token:1a2b` or `secret:k3f9`. */
  id: string;
  kind: ReviewedKind;
  /** What it is called. */
  name: string;
  /** Whose access it is. Nobody's in particular for a secret or a connected service. */
  of?: string | null;
  /** Where it is kept, if it belongs to a place. Whoever manages that place answers for it. */
  place?: Scope | null;
  /** Who added it. */
  from?: string | null;
  /** When it was added. Milliseconds since 1970, as is the next. */
  since?: number | null;
  /** Absent if it was never used, or not since this is kept. */
  last_used?: number | null;
  /** What it reaches, 50 places at most. */
  reaches: (Reached)[];
};
/** What a review can be about. */
export type ReviewedKind = "people" | "guests" | "agents" | "tokens" | "secrets" | "connections";
export type Rhythm = {
  days: number;
} | {
  weeks: {
  every: number;
  on: (number)[];
};
} | {
  months: {
  every: number;
  day: number;
};
};
export type RoleName = "owner" | "admin" | "member" | "guest" | "outsider";
export type RosterLast = {
  /** Milliseconds since 1970. */
  at: number;
  /** What it did something to. */
  about: string;
};
/** Something worth a look. */
export type RosterNote = {
  same: (string)[];
} | "idle" | "costly";
/** What came of an agent's work in the last 28 days, as far as you can read it. */
export type RosterRecord = {
  /** Pull requests that merged and were not taken back. */
  merged: number;
  reverted: number;
  /** Pull requests that were closed without merging. */
  abandoned: number;
  /** Tickets assigned to it that were finished. */
  tickets: number;
};
export type RosterState = "working" | "waiting" | "idle" | "paused" | "unknown";
/** Something an agent has to do. */
export type RosterWork = {
  /** The object, such as `ticket:k3f9`. */
  about: string;
  title?: string | null;
  /** How it stands, in one sentence. */
  what: string;
  /** It goes on now. Otherwise it waits. */
  goes_on: boolean;
  /** Milliseconds since 1970. */
  since: number;
};
export type Rostered = {
  member: Member;
  /** What it is for. Absent if nobody said so. */
  purpose?: string | null;
  /** The teams it is in. */
  teams: (string)[];
  /** Plumbline does not run it. */
  outside: boolean;
  state: RosterState;
  /** What it is doing or waiting for, what goes on first. At most three. */
  work: (RosterWork)[];
  /** How much more there is. */
  more: number;
  /** The last thing it did that you can see. Absent if that is not known. */
  last?: RosterLast | null;
  /** In the last 28 days, in millionths of a dollar. Absent if it is not known, as with agents that work elsewhere. */
  cost?: number | null;
  record: RosterRecord;
  notes: (RosterNote)[];
};
/** One row of what someone can choose. */
export type RouteShown = {
  kind: NoticeKind;
  source: NoticeSource;
  routes: NoticeRoutes;
  /** You chose it. Otherwise it is as it is for everyone to begin with. */
  chosen: boolean;
};
/** A rule as it is kept. Every version stays, so that a merge can always show what it was judged by (PR-17). */
export type Rule = {
  id: string;
  repo: string;
  /** Goes up by one with each change. */
  version: number;
  /** The branches it covers: a name, or a pattern such as `release/*`. */
  pattern: string;
  /** Say what it would have refused, and refuse nothing. */
  report_only?: boolean;
  push?: MayPush;
  /** The merge queue is the only way in. */
  queue?: boolean;
  /** Checks that have to pass on exactly the contents the branch would have. */
  checks?: (string)[];
  /** Checks that another service runs and reports, which have to pass on exactly those contents too. */
  reported?: (OutsideCheck)[];
  evidence?: (EvidenceDemand)[];
  /** How many approvals a pull request needs. */
  approvals?: number;
  /** What it asks for as well when a change touches critical code. */
  critical?: CriticalDemand | null;
  review?: ReviewRules;
  /** Left out: squash where merge commits are not allowed, and a merge commit elsewhere. Where several rules say, the one set last counts. */
  method?: Method | null;
  /** No merge commits. */
  linear?: boolean;
  /** Every commit it gains is signed by a member, or by Plumbline for one. */
  signed?: boolean;
  /** Let a push take commits off the branch. */
  allow_rewrite?: boolean;
  allow_delete?: boolean;
  /** Who may merge without the approvals or evidence, or ahead of others in the queue, giving a reason. Nobody can merge without the checks. */
  bypass?: (Subject)[];
  set_by: Author;
  /** Milliseconds since 1970. */
  set_at: number;
  /** This version ended the rule. */
  removed?: boolean;
};
/** A rule in force, with what stands behind it. */
export type RuleOut = {
  /** Its kind, and which one, such as `branch_rule:k3f9a`. */
  id: string;
  place: Scope;
  /** Every version, the one in force last. */
  steps: (RuleStep)[];
  reads: RuleReads;
  /** Whoever can change it is asked to say why it is there, or to end it: it came without a reason, or the person who agreed to it is gone. */
  to_confirm: boolean;
  can_change: boolean;
  /** What was asked about it, the latest last. */
  questions: (RuleQuestion)[];
};
export type RuleProposalClosed = {
  by: Author;
  at: number;
  reason: string;
};
export type RuleProposalState = "open" | "agreed" | "declined";
/** Someone does not see why a rule is there, or thinks that it is wrong. */
export type RuleQuestion = {
  id: string;
  rule: string;
  place: Scope;
  text: string;
  by: Author;
  at: number;
  answer?: RuleProposalClosed | null;
};
/** A rule in plain words, for people who decide about it. */
export type RuleReads = {
  /** What it is about, such as "Branch main". */
  title: string;
  /** What it asks for, one thing in each sentence. */
  says: (string)[];
  /** Where in Plumbline it is set. */
  address: string;
};
export type RuleStep = {
  version: number;
  /** None if it was brought in from elsewhere without one. */
  reason?: string | null;
  proposed_by: Author;
  /** The person who agreed, who can be the same. */
  agreed_by: string;
  /** Milliseconds since 1970. */
  at: number;
  /** This ended the rule. */
  removed: boolean;
};
/** What a version of a rule would have refused while it only reports. */
export type RuleTrial = {
  repo: string;
  rule: string;
  /** The version that this is about. Changing the rule starts again. */
  version: number;
  /** How many changes it would have refused. */
  refused: number;
  /** The latest of them, newest first. */
  latest: (WouldRefuse)[];
};
export type RuleUsed = {
  id: string;
  version: number;
};
/** A person who manages the repository accepted what this change does to how changes are judged. */
export type RulesAccepted = {
  by: Author;
  head: Oid;
  at: number;
};
export type Run = {
  id: string;
  /** Failures of earlier runs that this one has to try again (MQ-5). */
  cases?: (FailedCase)[];
  /** The part of a deployment that it carries out, if it was started for one. */
  deploys?: RunForDeployment | null;
  /** For a run that keeps a preview or a terminal open. */
  behind?: RunForDoor | null;
  /** For a test, which shows what the workflow would do. */
  trial?: RunTrial | null;
  workflow: string;
  version: number;
  place: Scope;
  name: string;
  state: RunState;
  /** In words, why it is where it is: what it waits for, or how it ended. */
  note: string;
  cause: RunCause;
  /** Runs about the same subject take turns (WF-11). */
  about: string;
  /** The earlier run that has to end before this one starts. */
  ahead?: string | null;
  /** The contents its checks speak about. */
  contents?: RepoContents | null;
  inputs: Record<string, unknown>;
  /** What it gives back to a run that started it. */
  output?: unknown;
  /** It succeeded, but an agent in it said that it did only a part of its work, or could not do it at all and the run went on without (FAC-11). */
  partly?: boolean;
  /** How many runs led to this one (WF-13). */
  depth: number;
  /** Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. */
  asked_by?: string | null;
  /** Who answered for its workflow when it started, or for the agent outside Plumbline that asked for it. It stays so when someone takes over, so a run always leads back to the same (G17). */
  answers?: Subject | null;
  /** Where its result will be read, if it sees only what everyone there may see (CHAT-8). */
  audience?: Scope | null;
  /** It is help for another run, and stays within what that could do (FAC-10). */
  within?: RunWithin | null;
  /** The workflows behind the run that started this one, each with its version. Whatever limits those because of who made them limits this too (CODE-18). */
  under?: ((unknown)[])[];
  /** It has executed or read untrusted content (ACC-14). */
  untrusted: boolean;
  /** It was so from its beginning, by what started it or the version it is about. Doing all of it again begins the same way, and not with what its own steps read later. */
  began_untrusted?: boolean;
  /** Its version is one that only a branch has, and not the one in force. */
  edited?: boolean;
  /** It only shows what would happen: no other workflow starts because of it. */
  rehearsal?: boolean;
  /** Any step was started, so stopping it cleans up. */
  started: boolean;
  pause?: RunPause | null;
  created_at: number;
  created_seq: number;
  started_at?: number | null;
  ended_at?: number | null;
  /** Milliseconds spent running, up to `since`. Waiting and pauses do not count. */
  worked: number;
  /** Milliseconds that its steps were ready and waited for a machine. */
  waited?: number;
  since?: number | null;
  limits: WorkflowLimits;
  /** The budgets it draws on, its own first. */
  draws: (string)[];
  /** Set aside for cleanup and not used yet, in millionths of a dollar. */
  cleanup_aside: number;
  /** Has a step run by an agent, so an emergency stop covers it. */
  has_agent: boolean;
  /** When it next looks at its own time limits. */
  alarm?: number | null;
};
/** A run about a ticket. */
export type RunAboutTicket = {
  id: string;
  name: string;
  /** The agent that works in it, if one does. */
  agent?: string | null;
  is_over: boolean;
  is_paused: boolean;
  /** In millionths of a dollar. */
  spent: number;
  /** The reader may stop it. */
  may_stop: boolean;
};
/** What started a run (WF-14). */
export type RunCause = {
  by: RunStartedBy;
  /** Read as `event` in conditions and values: `kind`, `subject`, `place`, `data`, `at` and `actor`. */
  event: unknown;
  /** Who started it by hand. */
  author?: Author | null;
  /** The run whose step or event started this one. */
  run?: string | null;
  /** The run this one repeats (WF-15). */
  repeats?: string | null;
  /** It was started again on purpose from an event considered before (G10). */
  replays?: string | null;
};
/** How many flags are on one run. */
export type RunFlags = {
  run: string;
  /** Those that a person has not decided about. */
  open: number;
  /** Those that a person called a problem. */
  problems: number;
};
/** What a run does for a deployment. Such a run has only the deploying step in it. */
export type RunForDeployment = {
  deployment: string;
  target: string;
  phase: DeploymentPhase;
  percent: number;
  /** The deployment whose step, contents and values are used. Another one, when going back. */
  from: string;
  /** The step's position in the workflow. */
  at: number;
};
/** What a run for a door does. Such a run has only one step in it. */
export type RunForDoor = {
  door: string;
  kind: DoorKind;
  /** The step's position in the workflow. */
  at: number;
};
/** A run goes on when nothing keeps it paused any more (LIFE-4). The first cause is `cause`. */
export type RunPause = {
  cause: RunPauseCause;
  by?: Author | null;
  at: number;
  /** What else keeps it paused, in the order it came. */
  also?: (RunPausedBy)[];
  /** When it is cancelled if nobody resumes it. The clock stands still in an emergency stop. */
  until: number;
  was_cancelling: boolean;
  /** The pause of many agents that paused it, as in `fleet.steering`. */
  steering?: string | null;
  /** Other runs wait because of it, and the owner was told (WF-11). */
  told?: boolean;
};
export type RunPauseCause = "person" | "budget" | "emergency" | "owner" | "parent" | "author" | "steered";
/** One of the things that keep a run paused. */
export type RunPausedBy = {
  cause: RunPauseCause;
  by?: Author | null;
  at: number;
};
export type RunStartedBy = "event" | "schedule" | "request" | "hand" | "workflow" | "plumbline";
export type RunState = "running" | "paused" | "succeeded" | "failed" | "cancelled" | "queued" | "waiting" | "cancelling";
/** What makes a run a test. */
export type RunTrial = {
  by: Author;
  /** The text is not that of a saved version. */
  changed: boolean;
  /** Why this event would not have started the workflow. The test went on all the same. */
  would_not?: string | null;
  /** Each condition for starting, and whether it held. */
  conditions: (TrialCondition)[];
  /** What to do instead of only saying what a step would do, by its `id`. */
  steps?: Record<string, TrialStep>;
};
/** What the agent could do that asked for help. */
export type RunWithin = {
  /** Which step of the run that caused this one asked for it. */
  at: number;
  item: number;
  /** That agent, and everyone who limited it. */
  helps: (string)[];
  caps: (Caps)[];
  /** What could still be changed after reading something untrusted. */
  when_untrusted: (string)[];
};
/** Something a member said about a claim, and when. */
export type SaidAbout = {
  by: Author;
  at: number;
  why: string;
  origin: Origin;
};
/** A place in the code that two changes both touch. */
export type SameCode = {
  repo: string;
  path: string;
  /** The first and the last line, counted from 1, as they were before either change. Absent for a file that is new, gone or not text. */
  from?: number | null;
  to?: number | null;
};
/** One of several who ask the same question. */
export type SameQuestion = {
  /** Its own decision, such as `decision:x7k2`. */
  about: string;
  /** Who asks. */
  by: Author;
  /** What the answer affects there, such as `ticket:k3f9`. */
  affects: (string)[];
  /** What this one will do, for each of the `actions`, in the same order. */
  then: (string)[];
  /** Milliseconds since 1970. */
  since: number;
};
export type SampleEvent = {
  /** Such as `branch.moved`, or `schedule` or `request`. */
  kind: string;
  subject?: string;
  /** The workflow's own place if left out. */
  place?: Scope | null;
  data?: unknown;
};
/** One thing a scan found. */
export type ScanFinding = {
  rule: string;
  text: string;
  place?: CodePlace | null;
  /** Whether it makes the check fail. */
  serious: boolean;
};
/** A place with its own access: `org`, `team:…`, `repo:…`, `channel:…`, `member:…`. Everything stored is in exactly one, and access is never set on anything smaller. */
export type Scope = string;
/** How the plan changed after it began. */
export type ScopeChange = {
  /** From when on it counts: the first day of the project or cycle, or its first ticket. */
  since: number;
  /** The work that was there at that time. */
  before: number;
  added: Figure;
  removed: Figure;
  /** How much estimates of tickets in it went up. */
  grew: Figure;
  /** How much they went down. */
  shrank: Figure;
  now: number;
};
/** What can be seen of a secret. Its value cannot be read back by anyone. */
export type Secret = {
  id: string;
  place: Scope;
  name: string;
  /** The target it belongs to. Only deployments to it are given it, once its policy allows them. */
  target?: string | null;
  /** Only runs for these branches are given it, such as `main` or `release/*`. Any, if empty. */
  branches: (string)[];
  /** For a secret of the organization: the only teams and repositories whose workflows are given it. All of them, if empty. */
  only_for: (Scope)[];
  set_by: Author;
  set_at: number;
  used_at?: number | null;
};
/** A credential that is in a repository, or that may be brought to it. */
export type SecretView = {
  repo: string;
  id: string;
  /** Where it was seen first. Absent if it was allowed before it came. */
  seen?: CredentialAt | null;
  /** Milliseconds since 1970. */
  at: number;
  allowed?: CredentialAllowed | null;
  /** The commit and file it came in with, as far as could be found. */
  from: Whereabouts;
};
export type Section = {
  title: string;
  text: string;
  /** Where it comes from, such as `ticket:k3f9`. */
  from: string;
};
/** Why nothing more happens with a report. */
export type SecurityReportClosed = {
  by: Author;
  at: number;
  reason: string;
};
/** A report, and what you can do with it. */
export type SecurityReportView = {
  id: string;
  /** The repository it is about, by identifier. */
  repo: string;
  title: string;
  /** Markdown: what goes wrong, how to see it, and what someone could do with it. */
  description: string;
  /** Reports count as written outside, whoever wrote them, until a person accepts them (ACC-14). */
  origin: Origin;
  by: Author;
  /** Milliseconds since 1970. */
  at: number;
  /** How bad it is, as far as anyone has said. */
  severity?: Severity | null;
  /** Members who were let in, apart from the reporter and those who manage the repository. */
  people: (string)[];
  closed?: SecurityReportClosed | null;
  /** The name to thank in the advisory. The reporter decides, and nobody is named without it. */
  credit?: string | null;
  /** The name of the repository. */
  repo_name: string;
  /** You manage the repository, so you decide what happens with this. */
  can_manage: boolean;
  /** You wrote it, so you decide whether you are thanked. */
  yours: boolean;
};
/** One thing that was recorded, and where to read it. */
export type Seen = {
  at: number;
  run: string;
  /** The step of the run. */
  step: number;
  item: number;
  /** The line of the agent's record, if it is in there. Otherwise it is in the log of the step. */
  line?: number | null;
  agent?: string | null;
  what: SeenWhat;
};
/** Something that happens in a recording, and what it looked like. */
export type SeenStep = {
  /** Milliseconds from the start. */
  at: number;
  /** What happens. */
  text: string;
  /** The part of the recording it belongs to. */
  chapter?: string | null;
  picture?: StillPicture | null;
};
export type SeenWhat = {
  refused: string;
} | "blocked" | {
  not_made: string;
} | "not_run";
export type Service = "github" | "gitlab" | "linear" | "jira" | "slack" | "beads";
/** It no longer holds anything up, and no longer counts. */
export type SetAside = {
  by: Author;
  reason: string;
  at: number;
};
export type SetStatusIn = {
  ticket: string;
  status: string;
  /** Needed when you hold it. */
  epoch?: number | null;
  /** Needed to set it to done while something is missing. */
  reason?: string | null;
};
export type Settled = {
  by: Author;
  at: number;
};
/** What a person said about an assumption. */
export type SettledDoubt = {
  by: Author;
  /** Milliseconds since 1970. */
  at: number;
  /** The last commit then. New ones answer a correction. */
  head: Oid;
  /** What holds instead. Absent if the assumption is right. */
  correction?: string | null;
  /** The ticket that says so now. */
  ticket?: string | null;
  origin: Origin;
};
export type SettledFile = {
  path: string;
  choice: Choice;
};
export type SettledHow = "go_on" | "link" | "put_off";
/** How bad it is, as its publisher says or as its CVSS score comes out. */
export type Severity = "unknown" | "low" | "medium" | "high" | "notice" | "critical";
/** A channel's sharing, as anyone in the channel may see it. */
export type ShareOut = {
  id: string;
  channel: string;
  /** The address of the organization it is shared with. Absent while nobody took up the offer. */
  with?: string | null;
  name: string;
  /** Who of theirs is in the channel. */
  members: (Writer)[];
  /** The other organization's own setting. The shortest one counts. */
  their_days?: number | null;
  /** How long messages are kept now. */
  keep_days?: number | null;
  by: Writer;
};
/** A wait, as shown to someone. */
export type Shown = {
  /** `ticket`, `pull_request`, `run`, or `decision`. */
  kind: string;
  id: string;
  title: string;
  /** The parent that the wait comes from, if it is not the ticket's own. */
  through?: string | null;
};
/** What can be said about who signed something. */
export type Signed = {
  state: "no";
} | {
  state: "by";
  member: string;
  key: string;
} | {
  state: "by_plumbline";
} | {
  state: "removed";
  member: string;
  key: string;
} | {
  state: "unknown";
  key?: string | null;
} | {
  state: "wrong";
  key: string;
};
/** A public key that signatures are recognized by. It stays on record when it is removed, so that what it signed can still be explained. */
export type SigningKey = {
  /** Tells it apart from every other key. */
  fingerprint: string;
  /** Whose it is. Absent for the key Plumbline signs with. */
  member?: string | null;
  /** What its owner calls it. */
  name: string;
  /** The public key itself. */
  key: string;
  /** How signatures refer to it. */
  names: (string)[];
  /** Milliseconds since 1970, as is the other. */
  added_at: number;
  added_by: Author;
  /** Absent while it counts. */
  removed_at?: number | null;
  /** When someone last connected to Git with it, to within an hour. */
  last_used?: number | null;
  /** What connecting with it is limited to: the same as the access token it was added with. */
  caps?: (Caps)[];
  /** Connecting with it ends with the access token it was added with. */
  until?: number | null;
};
/** What happens when the deadline passes without an answer. Silence never approves anything. */
export type Silence = "stop" | "wait" | {
  take: number;
};
/** Edits that one person made without a long pause. */
export type Sitting = {
  by: Author;
  /** When the last of them was made. */
  at: number;
  /** The version before them, and the one they led to. */
  from: number;
  to: number;
  /** Characters written and taken out. */
  added: number;
  removed: number;
};
export type SortBy = "priority" | "created" | "updated" | "due" | "title" | "estimate";
/** A place that was read before something was remembered. */
export type Source = {
  place: Scope;
  /** Once the place was removed: who could read it at that moment. */
  left?: (string)[] | null;
};
export type Span = {
  from: number;
  to: number;
};
/** Who answered for an agent when a direct conversation began. */
export type SponsorHere = {
  agent: string;
  sponsor: Subject;
};
export type SshAddress = {
  /** Such as `ssh://git@code.example.com`. A repository is at `/organization/name.git` after it. */
  address: string;
  /** Of the server's key. Compare it with what SSH shows when you first connect. */
  fingerprint: string;
};
export type Stand = {
  ecosystem: Ecosystem;
  /** Everything published until then is known. Milliseconds since 1970. Absent before the first time. */
  at?: number | null;
  /** Why newer ones could not be fetched, if so. */
  problem?: string | null;
};
/** A standing answer that someone could set, worked out from what they answered. */
export type StandingOffer = {
  operation: string;
  places: (Scope)[];
  /** What those are called, in the same order. */
  place_names: (string)[];
  /** The most that one of those questions was about. */
  most: number;
  until: number;
  /** How many times in a row they said yes. */
  times: number;
};
/** Which questions are answered without asking. */
export type StandingOut = {
  id: string;
  /** Goes up by one with each change. */
  version: number;
  /** The kind of action, such as `tickets.cancel`. */
  operation: string;
  /** All that is touched has to be in one of these places. */
  places: (Scope)[];
  /** The most things that one run may change or make under it, with its helpers and the runs it starts. */
  most: number;
  /** Milliseconds since 1970. */
  until: number;
  /** The person whose answer it is. It ends when they could no longer give it themselves. */
  set_by: string;
  set_at: number;
  removed?: boolean;
  set_by_member: Writer;
  /** What the places are called, in the same order. */
  place_names: (string)[];
  /** Why it was set, in their words. */
  reason?: string | null;
  /** Its time is over, so it settles nothing any more. */
  over: boolean;
  /** How many questions it settled, and when the last one. */
  times: number;
  last?: number | null;
  can_change: boolean;
};
export type StatusDef = {
  /** Lower case, such as `ready_for_design`. Permanent, unlike the name. */
  id: string;
  name: string;
  category: Category;
};
export type Stay = {
  category: Category;
  /** Half of the stays were shorter than this many minutes, and half were longer. */
  usual: number;
  /** One in ten took longer than this many minutes. */
  slow: number;
  /** Those that finished in these weeks, the longest in this state first. */
  tickets: (string)[];
};
export type SteerKind = "pause" | "stop" | "priority";
/** Whether someone who manages a place agreed to what another person wants there. */
export type SteerPlace = {
  place: Scope;
  /** It takes effect here. Absent while nobody has answered. */
  agreed?: boolean | null;
  /** Whoever answered. Absent where whoever steered manages the place themselves. */
  by?: Author | null;
  at?: number | null;
};
/** An agent that was told of it. */
export type SteerTold = {
  ticket: string;
  member: string;
  place: Scope;
};
export type Steering = {
  id: string;
  /** `initiative:ID`, `project:ID`, `team:ID` or `repo:ID`. */
  of: string;
  kind: SteerKind;
  /** 0 is urgent, 4 is lowest. */
  priority?: number | null;
  why: string;
  by: Author;
  at: number;
  /** When a pause ends by itself. */
  until?: number | null;
  ended_at?: number | null;
  /** Who resumed it. Absent if its time came. */
  ended_by?: Author | null;
  places: (SteerPlace)[];
  /** Agents that held a ticket it covers. */
  told: (SteerTold)[];
  /** Everything it changed, so that ending it touches only that. */
  did: (string)[];
  /** Those of them that whoever steered could steer without managing the place, because they started it or answer for the agent (FAC-7). What a place answers does not count for these. */
  own?: (string)[];
  /** Where `of` belongs, and so who can read this. */
  place: Scope;
  origin: Origin;
};
export type SteeringOut = {
  /** With only the places that you can see. */
  steering: Steering;
  /** It is a pause and holds now. */
  holds: boolean;
  /** How many more places it covers that you cannot see. */
  unseen: number;
  /** Agents that were told and have not said since where they stand. */
  not_caught_up: (SteerTold)[];
  /** You can end the pause. */
  can_resume: boolean;
  /** Places where you can agree to it, or not. */
  can_answer: (Scope)[];
};
export type Step = {
  reason: Reason;
  level: LevelName;
  /** The team, sponsor or person it comes through. */
  through?: Subject | null;
};
export type StepAfter = "success" | "failure" | "any";
/** One attempt at a step, as whoever does it knows it. */
export type StepAttempt = {
  run: string;
  at: number;
  item: number;
  attempt: number;
};
export type StepCache = {
  name: string;
  /** The folders, in the step's folder or as whole paths such as `/root/.cargo`. */
  paths: (string)[];
  /** Files whose contents decide whether the cache is still exactly right, such as `Cargo.lock`. */
  key?: (string)[];
};
export type StepDeploy = {
  /** The name of a target. */
  to: string;
  /** The parts to go out in, in percent, such as `[10, 50, 100]`. All at once if left out. */
  parts?: (number)[];
  /** Minutes between one part and what comes after it. */
  minutes?: number;
  /** A command that fails if the target is not healthy. It runs after each part. */
  healthy?: string | null;
  if_unhealthy?: DeployIfUnhealthy;
};
/** What is left of a temporary ticket on its parent once it is removed. */
export type StepDone = {
  parent: string;
  team: string;
  ticket: string;
  title: string;
  category: Category;
  /** What was learned or done, from its last note. */
  outcome: string;
  removed_at: number;
};
/** A runner's hold on a step. */
export type StepHold = {
  runner: string;
  /** When another runner may take the step if this one says nothing. */
  until: number;
  /** When the machine was given to the step. It is paid for from then on. */
  since?: number;
  /** The access token the step works with. It ends with the hold. */
  client?: string | null;
};
export type StepIfUnknown = "retry" | "fail" | "ask";
/** Files to keep, with what they are if they can be read as results. */
export type StepKeep = {
  /** A path in the step's folder, where `*` is any part of a name and `**` any folders. */
  path: string;
  /** 30 if left out. */
  days?: number | null;
  /** The kind of result: `lean`, `tlc`, `kani`, `junit`, `cargo_test`, `go_test`, `lcov`, `cobertura`, `go_cover`, `mutation`, `sarif`, `go_bench`, `pytest_benchmark`, `hyperfine`, `axe`, or `evidence` for any other tool. Then it counts as evidence for the version it ran on. */
  format?: string | null;
  /** `code`, or `model` for a proof about a model of the code. */
  about?: string | null;
};
export type StepKind = "command" | "deploy" | "preview" | "agent" | "ask" | "act" | "call" | "wait" | "workflow";
export type StepPreview = {
  /** Where the command serves the page, such as `3000`. */
  port: number;
  /** How long it stays open. 8 if left out, and 168 at most. It holds a machine for that long. */
  hours?: number | null;
};
export type StepRest = {
  /** Milliseconds it still had to work when it began to wait. */
  left: number;
  /** What it waited for happened, so it goes on as soon as its run does. */
  over: boolean;
};
/** A step of a run, or one item of a step with `each`. */
export type StepRun = {
  run: string;
  /** The step's position in the workflow, from 0. */
  at: number;
  /** 0 for the step itself, and from 1 for the items of `each`. */
  item: number;
  place: Scope;
  id: string;
  name: string;
  kind: StepKind;
  state: StepState;
  /** In words, why it was skipped, failed, or is waiting. */
  note: string;
  /** What `each` stands for in this item. */
  each?: unknown;
  /** The number of items, once they are known. The step ends when they all have. */
  items?: number | null;
  /** How many times it was started. Whoever does it quotes this, so that a late answer from an earlier attempt is recognised and ignored. */
  attempt: number;
  failures: number;
  /** The log position at which it was offered to runners. */
  offered?: number | null;
  offered_at?: number | null;
  /** The machines it asks for, or empty for any. */
  machines: string;
  /** How large its machine is, if its agent wanted a larger one than the step names. */
  size?: MachineSize | null;
  /** A budget that pays for its machine besides the run's: that of the agent that wanted it. */
  also_pays?: string | null;
  hold?: StepHold | null;
  /** The machine that has or had the current attempt. */
  runner?: string | null;
  started_at?: number | null;
  ended_at?: number | null;
  /** The addresses outside, apart from sources of packages, that its programs were connected to. The first makes the run untrusted. */
  reached?: (string)[];
  /** When its attempt, its wait, or the delay before trying again is over. */
  until?: number | null;
  /** What it answered, read by later steps as `steps.id.output`. */
  output?: unknown;
  /** The kind of event it waits for. */
  awaits?: string | null;
  /** The run it started. */
  child?: string | null;
  /** The deployment it waits for. */
  deployment?: string | null;
  /** The preview it waits for, or started. */
  door?: string | null;
  /** It is an agent's, and waits until people or other agents are done. */
  rest?: StepRest | null;
  /** The decision it asked for. */
  decision?: string | null;
  /** Set aside for the current attempt, in millionths of a dollar. */
  aside: number;
  /** What all attempts cost together. */
  cost: number;
  /** The run whose result this is, when a repeat kept what had succeeded. */
  reused_from?: string | null;
  /** What it would have done, if it only said so in a test. */
  would?: WouldDo | null;
};
/** Another program that a step uses, such as a database (CI-5). */
export type StepService = {
  /** Such as `postgres:16`. */
  image: string;
  env?: Record<string, string>;
  /** It is ready once this port answers. */
  port: number;
  /** Instead of what the image runs by itself. */
  run?: string | null;
  /** How long it may take to be ready. 60 if left out. */
  seconds?: number | null;
};
/** The step runs `into` times at once, each with a part of the files. They are listed in the file `$TESTS`, one on each line. */
export type StepSplit = {
  into: number;
  /** Such as `tests/**∕*.test.ts`. How long each took is known if the step keeps its results as `junit`. */
  files: string;
};
export type StepState = "pending" | "running" | "waiting" | "succeeded" | "failed" | "skipped" | "cancelled" | "unknown";
/** A still picture. */
export type StillPicture = {
  file: string;
  /** The moment it shows, at the end of the step. Milliseconds from the start. */
  at: number;
  media: string;
  /** The picture itself, in base64. Left out over MCP, where it comes as a picture, and if it is over 2 MB. */
  base64?: string | null;
};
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
  value: string;
  /** How many of the similar tickets speak for it, out of `of`. */
  speaks: number;
  of: number;
  because: (string)[];
};
export type SuggestedAction = {
  /** The operation, such as `tickets.close`. */
  op: string;
  /** Exactly what it would be given. */
  input: unknown;
  /** What the operation is called. */
  title: string;
  /** What it does, in the words of Plumbline and not of a model. */
  says: string;
  /** What would happen, one line for each kind of event. */
  happens: (string)[];
  /** What is there already and would be touched. Once it is done, what was touched or made. */
  touches: (Touched)[];
  names: (Named)[];
  /** It deletes, merges, deploys, or changes access. */
  destructive: boolean;
  /** A person has to confirm it with their own sign-in. */
  needs_person: boolean;
  expect?: AsSeen | null;
};
export type SuggestedReviewer = {
  member: string;
  /** Merged pull requests that changed the same files, which they wrote or approved. */
  knows: number;
  /** How many of the files that is. */
  files: number;
  /** How many of the files they own, by themselves or with a team, as the target branch says. */
  owns: number;
  /** Open pull requests that wait for their review. */
  waiting: number;
};
export type SuggestionState = "looking" | "ready" | "done" | {
  cannot: string;
};
/** When the summary goes out, and what is in it. */
export type SummaryTime = {
  /** The hour of the day, from 0 to 23. */
  hour: number;
  /** The time zone, such as `America/Argentina/Buenos_Aires`. */
  zone: string;
  /** Once a week, on Mondays, instead of every day. */
  weekly?: boolean;
  /** It begins with what happened since the one before, as `home.away` shows it. It then goes out even if nothing else is in it. */
  away?: boolean;
};
export type TagView = {
  name: string;
  /** A commit, or a tag object that says more about one. */
  target: Oid;
  /** What the tag says about itself, if it says anything. */
  message?: string | null;
  /** Who signed the tag. Whether the commit is signed is a different question. */
  signed: Signed;
  moved_by: Author;
  /** Milliseconds since 1970. */
  moved_at: number;
};
/** Access that someone took away from a member or a team, kept until they have it again (FAC-28). */
export type Taken = {
  /** Where. `org` if it was their role. */
  scope: Scope;
  from: Subject;
  /** What they had. */
  had: LevelName;
  /** They, or their team, were taken out of this team, and so lost what it can reach. */
  out_of_team: boolean;
  /** Without a member if no member did it, such as when the identity provider takes someone out. */
  by: Author;
  at: number;
  /** In the words of whoever did it. */
  why?: string | null;
  origin: Origin;
};
/** How soon some tickets must be answered or resolved (PLAN-12). */
export type Target = {
  name: string;
  /** Applies to tickets at least this urgent. 0 is urgent, 4 is lowest. */
  priority?: number;
  /** Only tickets of this type. */
  kind?: string | null;
  /** Only tickets with this label. */
  label?: string | null;
  /** Someone of the team has to respond within this many hours: take it, plan it, change it, or write to whoever sent it. */
  answer_hours?: number | null;
  /** It has to be closed within this many hours. */
  resolve_hours?: number | null;
};
export type TargetNow = {
  target: DeployTarget;
  live?: Deployment | null;
  busy?: Deployment | null;
  waiting: (Deployment)[];
};
export type TaskState = "working" | "done" | "failed";
export type Template = {
  id: string;
  team: string;
  name: string;
  about: string;
  parameters: (Parameter)[];
  changes: (Change)[];
  changed_by: Author;
  changed_at: number;
  origin: Origin;
};
export type TestBase = {
  run: string;
  /** The version it was about, if it was about code. */
  commit?: string | null;
};
export type TestChange = "same" | "new" | "broken" | "fixed" | "skipped" | "unskipped" | "unknown";
/** One test in one attempt. */
export type TestLine = {
  /** Its class or file, and its name: `cart > adds a line`. */
  test: string;
  file?: string | null;
  outcome: TestOutcome;
  millis: number;
  /** What makes it fail in the same way again, from a property called `seed` or `case`. */
  seed?: string | null;
  /** What it said when it failed. */
  message?: string;
  step: string;
  at: number;
  item: number;
  change: TestChange;
  /** It passed and failed on the same contents before. */
  unreliable: boolean;
  /** Its failures do not count until then. */
  set_aside_until?: number | null;
};
export type TestOutcome = "failed" | "passed" | "skipped";
export type TestPastResult = {
  run: string;
  item: number;
  attempt: number;
  commit?: string | null;
  when: number;
  outcome: TestOutcome;
  millis: number;
  message: string;
};
/** A test whose failures do not count for a while. */
export type TestSetAside = {
  reason: string;
  until: number;
  by: Author;
  at: number;
};
/** The channel as its host has it. */
export type There = {
  channel: string;
  name: string;
  purpose: string;
  archived: boolean;
  /** The name of the organization it belongs to. */
  organization: string;
  /** How long messages are kept: the shorter time of the two organizations. */
  keep_days?: number | null;
};
/** How something stands: still open, or how it ended. */
export type ThingStands = "open" | "merged" | "closed" | "done" | "cancelled" | "answered" | "expired" | "withdrawn" | "refused" | "succeeded" | "failed" | "live" | "replaced" | "rolled_back" | "archived" | "duplicate";
export type ThreadInfo = {
  /** Read it with `chat.read`. */
  conversation: string;
  replies: number;
  last_at: number;
  lately: (Writer)[];
};
export type ThreadResolved = {
  by: Author;
  /** Milliseconds since 1970. */
  at: number;
};
export type Ticket = {
  id: string;
  team: string;
  title: string;
  description: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  category: Category;
  /** One of the team's statuses, within the category. */
  status: string;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  assignee?: string | null;
  labels: (string)[];
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  project?: string | null;
  milestone?: string | null;
  cycle?: string | null;
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** The team's own fields. */
  fields: Record<string, unknown>;
  criteria: (Criterion)[];
  proof: Proof;
  created_by: Author;
  created_at: number;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  updated_at: number;
  closed_at?: number | null;
  parent?: string | null;
  duplicate_of?: string | null;
  hold?: Hold | null;
  /** How many times it has been claimed. */
  claims: number;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  /** The status to go back to when a hold ends. */
  home?: string;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
};
/** One ticket that a change of direction is about. */
export type TicketAffected = {
  ticket: Brief;
  /** What it says now. */
  description: string;
  criteria: (string)[];
  fate: TicketFate;
  work: WorkOn;
  /** What it would say. */
  new_title?: string | null;
  new_description?: string | null;
  new_criteria?: (string)[] | null;
  /** Nobody chose this. It is what happens unless someone says otherwise. */
  is_default: boolean;
  runs: (RunAboutTicket)[];
  pulls: (PullAboutTicket)[];
  /** What all runs about it have spent, in millionths of a dollar. */
  spent: number;
  /** The reader may do this themselves. */
  may_change: boolean;
  done?: TicketCarriedOut | null;
};
/** What was done to a ticket. */
export type TicketCarriedOut = {
  by: Author;
  at: number;
  /** Who held it until then, if their hold was ended. */
  holder?: string | null;
  /** The runs that were stopped or began again. */
  runs: (string)[];
  /** What could not be done, and why. */
  problem?: string | null;
};
/** What someone wants to happen to a ticket. */
export type TicketChoice = {
  ticket: string;
  fate: TicketFate;
  /** What those who work on it do. Setting a ticket aside or cancelling it always stops them. */
  work?: WorkOn;
  /** Only for one that is rewritten. What is left out stays as it is. */
  title?: string | null;
  description?: string | null;
  criteria?: (string)[] | null;
};
/** What becomes of a ticket. */
export type TicketFate = "cancel" | "keep" | "rewrite" | "aside" | "back";
export type TicketGroup = {
  /** What its tickets have in common, such as a status or a member's identifier. Absent for those that have none. */
  key?: string | null;
  /** How many there are, also those left out below. */
  count: number;
  /** The sum of their estimates. */
  estimate: number;
  tickets: (Brief)[];
};
/** An unfinished ticket and what it waits on among the others shown. */
export type TicketNode = {
  ticket: Brief;
  /** Tickets in this graph that have to finish first. */
  waits_on: (string)[];
  /** How many of what it waits on are not in this graph. */
  elsewhere: number;
  /** Finishing only this one makes these ready, unless someone put them off. */
  unblocks: (string)[];
};
/** What someone was shown about a ticket. Sent back by whoever agrees. */
export type TicketShown = {
  /** The log position at which its words last changed. */
  words?: number;
  status?: string;
  /** Who holds it, and which hold that is. */
  holder?: string;
  /** Runs about it that are not over. */
  runs?: (string)[];
  /** Pull requests about it, with their latest commits. */
  pulls?: (string)[];
};
/** What is shown of a token. Its secret is never kept. */
export type TokenInfo = {
  /** Names the token, here and beside everything done with it. */
  client: string;
  name: string;
  /** Whom it signs in as. */
  member: string;
  caps: (Caps)[];
  /** Milliseconds since 1970, as are the others. */
  expires?: number | null;
  created: number;
  /** To within five minutes. */
  last_used?: number | null;
};
export type Told = {
  at: number;
  /** The team wrote it. Otherwise it is your own. */
  from_team: boolean;
  text: string;
};
/** How a state is shown, next to its word. */
export type Tone = "waiting" | "active" | "done" | "off" | "failed";
/** What came of something the model wanted done. */
export type ToolResult = {
  id: string;
  text: string;
  failed: boolean;
  picture?: Picture | null;
};
/** Something that the action touches, or that its input names. */
export type Touched = {
  /** The object, such as `ticket:k3f9`. */
  about: string;
  title: string;
};
/** Critical code that a change adds to, alters or takes away. */
export type TouchedCode = {
  path: string;
  reason: string;
  /** The name that is marked, if it is one. */
  symbol?: string | null;
  /** The whole file, if absent. */
  lines?: LineRange | null;
  /** Nothing is left of it, so its lines are those of the earlier version. */
  gone: boolean;
};
/** Something in a trace. */
export type TraceItem = {
  stage: TraceStage;
  /** The object, such as `pull:12`. */
  about: string;
  title: string;
  /** How it stands, in a few words. */
  what: string;
  state: TraceState;
  /** Whoever did it. Absent if Plumbline did it by itself. */
  by?: Author | null;
  /** Milliseconds since 1970. */
  at: number;
};
/** The parts of a trace, in their order. */
export type TraceStage = "ticket" | "pull_request" | "evidence" | "merge" | "release" | "deployment" | "request" | "run";
/** How something in a trace stands. */
export type TraceState = "going" | "good" | "bad" | "waiting" | "off";
export type TranscriptEntry = {
  run: string;
  at: number;
  item: number;
  /** Its place in the record, from 0. */
  number: number;
  time: number;
  part: TranscriptPart;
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
  model: string;
  used: ModelTokens;
  /** In millionths of a dollar. */
  cost: number;
  /** The answer as the provider gave it. Never shown. */
  raw?: ModelRaw | null;
  /** Why it is not part of the conversation, if it is not. */
  unused?: string | null;
};
} | {
  results: (ToolResult)[];
} | {
  told: {
  by?: Author | null;
  text: string;
};
} | {
  note: string;
} | {
  ended: AgentOutcome;
};
export type TrialCondition = {
  /** The trigger's position in `on`. Left out for the condition of the whole workflow. */
  trigger?: number | null;
  /** As it is written, if there is one. */
  when?: string | null;
  /** Left out if it held. */
  why_not?: string | null;
};
/** What a step does in a test. */
export type TrialStep = "act" | "say" | {
  result_of: string;
} | {
  output: unknown;
};
/** A source of reports that a repository takes at its word (EV-8). */
export type TrustedSource = {
  /** The member that sends them in, such as the one an outside service uses. */
  member: string;
  /** Only what this tool says. All of it, if left out. */
  tool?: string | null;
};
export type TryEvent = {
  considered: string;
} | {
  past: EventPosition;
} | {
  sample: SampleEvent;
};
export type TypeDef = {
  id: string;
  name: string;
};
/** A criterion that no evidence addresses, so the pull request leaves open whether it holds. */
export type Unaddressed = {
  ticket: string;
  criterion: string;
  text: string;
};
export type UnattendedJudged = {
  policy: string;
  version: number;
  mode: UnattendedMode;
  /** Nothing here but what only reports means that it covers the pull request. */
  why_not: (UnattendedWhyNot)[];
};
export type UnattendedMode = "on" | "report";
/** What a policy would have done with a pull request that people merged. */
export type UnattendedPast = {
  pull: number;
  /** It would have merged by itself. */
  would: boolean;
  why_not: (UnattendedWhyNot)[];
  /** It was taken back later. */
  reverted: boolean;
};
/** Which changes merge by themselves, once nothing that the branch asks for is missing. */
export type UnattendedPolicy = {
  id: string;
  repo: string;
  /** Goes up by one with each change. */
  version: number;
  /** The branches it is for: a name, or a pattern such as `release/*`. */
  pattern: string;
  mode?: UnattendedMode;
  /** Only changes that touch nothing but paths these patterns cover, such as `docs/**`. All, if empty. */
  paths?: (string)[];
  /** No change that touches a path these patterns cover. */
  except?: (string)[];
  /** The most files a change may touch. */
  files?: number | null;
  /** The most lines a change may add and remove, together. */
  lines?: number | null;
  risk?: ChangeRisk;
  /** Only what they opened. Anyone, if empty. */
  authors?: (Subject)[];
  /** Evidence it has to come with, besides what the branch asks for. */
  evidence?: (EvidenceDemand)[];
  /** It may contain what nobody with write access accepted. That then runs with the secrets of this branch (ACC-14). */
  allow_untrusted?: boolean;
  /** It counts only while they manage the repository. */
  set_by: Author;
  /** Milliseconds since 1970. */
  set_at: number;
  removed?: boolean;
};
/** Which changes merge by themselves, once nothing that the branch asks for is missing. */
export type UnattendedRule = {
  /** The branches it is for: a name, or a pattern such as `release/*`. */
  pattern: string;
  mode?: UnattendedMode;
  /** Only changes that touch nothing but paths these patterns cover, such as `docs/**`. All, if empty. */
  paths?: (string)[];
  /** No change that touches a path these patterns cover. */
  except?: (string)[];
  /** The most files a change may touch. */
  files?: number | null;
  /** The most lines a change may add and remove, together. */
  lines?: number | null;
  risk?: ChangeRisk;
  /** Only what they opened. Anyone, if empty. */
  authors?: (Subject)[];
  /** Evidence it has to come with, besides what the branch asks for. */
  evidence?: (EvidenceDemand)[];
  /** It may contain what nobody with write access accepted. That then runs with the secrets of this branch (ACC-14). */
  allow_untrusted?: boolean;
};
export type UnattendedStop = "set_by" | "rules" | "untrusted" | "author" | "path" | "files" | "lines" | "risk" | "evidence" | "report";
export type UnattendedTried = {
  /** What this means, in plain words, the most serious first. */
  consequences: (string)[];
  /** The latest pull requests that merged into these branches, latest first. */
  past: (UnattendedPast)[];
  /** How many of those would have merged by themselves. */
  would: number;
  /** How many of those that would have were taken back later. */
  reverted: number;
};
/** Why a policy does not cover a change. */
export type UnattendedWhyNot = {
  what: UnattendedStop;
  /** In plain words. */
  text: string;
  /** The files it is about, where that is known. Not more than ten. */
  about?: (string)[];
};
/** A policy for merging without a person (FAC-25). */
export type UnderPolicy = {
  id: string;
  version: number;
};
export type Unread = {
  about: About;
  /** The first 20 you have not seen. */
  messages: (MessageShown)[];
  count: number;
};
/** A test that passed and failed on the same contents (CI-8). */
export type UnreliableTest = {
  workflow: string;
  step: string;
  test: string;
  place: Scope;
  first_at: number;
  last_at: number;
  /** On how many versions it did both. */
  times: number;
  /** The latest of them, with a run in which it failed and one in which it passed. */
  contents: RepoContents;
  failed_in: string;
  passed_in: string;
  /** Who looks after it. */
  owner: string;
  /** The ticket about it, once there is one. */
  ticket?: string | null;
  aside?: TestSetAside | null;
};
/** What an author was unsure of. Leave a list empty if there is nothing to say. */
export type Unsure = {
  /** What was tried and given up, and why. */
  tried?: (string)[];
  /** What was assumed about what people want, where nobody had said. */
  assumed?: (string)[];
  /** What is most likely to be wrong, or was hardest to check. */
  least_sure?: (string)[];
};
/** Why content is untrusted. */
export type Untrusted = "author" | "run" | "outside";
/** What can be set on a ticket, whether new or not. What is left out stays as it is. */
export type UpdateIn = {
  ticket: string;
  title?: string | null;
  description?: string | null;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority?: number | null;
  /** A member's identifier. Someone who only assigns a ticket does not hold it. */
  assignee?: string | null;
  /** All of its labels. */
  labels?: (string)[] | null;
  estimate?: number | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  project?: string | null;
  milestone?: string | null;
  cycle?: string | null;
  /** Repositories the work is in. */
  repositories?: (string)[] | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs?: (string)[] | null;
  /** The team's own fields. `null` clears one. */
  fields?: Record<string, unknown> | null;
  /** All of its acceptance criteria, one sentence each. Those whose words do not change keep their evidence. */
  criteria?: (string)[] | null;
  /** What the ticket asks of its criteria before it is done. */
  proof?: Proof | null;
  /** Fields to empty: `assignee`, `estimate`, `start`, `due`, `project`, `milestone`, or `cycle`. */
  clear?: (string)[];
};
export type UrgentFrom = "people" | "nobody" | "anyone";
export type UsageOf = {
  /** The workflow's identifier, or the place. */
  id: string;
  name: string;
  sum: UsageSum;
};
export type UsageOfDay = {
  /** When the day began, in UTC. */
  at: number;
  sum: UsageSum;
};
export type UsageSuggestion = {
  workflow: string;
  name: string;
  text: string;
};
export type UsageSum = {
  runs: number;
  succeeded: number;
  failed: number;
  cancelled: number;
  /** Milliseconds that steps worked, added up also where they worked at once. Steps that wait for a time, a person or another workflow are left out. */
  worked: number;
  /** Milliseconds that work was ready and had to wait: for its turn, or for a machine. */
  waited: number;
  /** In millionths of a dollar. */
  cost: number;
};
export type UseOfPart = {
  /** The folder of the part that is used. */
  part: string;
  /** How many files name something from it. None, if only the file that describes the package says so. */
  files: number;
  /** One place that shows it. */
  path: string;
  line: number;
};
export type UsedBy = {
  /** The folder of the part that uses it. */
  part: string;
  files: number;
  /** One place that shows it. */
  path: string;
  line: number;
};
/** An image that a step ran in, or that of a service it used. */
export type UsedImage = {
  name: string;
  /** `sha256:` and the digest that the name stood for. */
  digest: string;
};
export type Verdict = "approve" | "request_changes" | "comment";
export type VersionWhy = "opened" | "pushed" | "rewritten" | "reopened";
export type Viewed = {
  path: string;
  /** What was in it, as `code.compare` names it. Absent if the pull request deletes it. */
  id?: Oid | null;
};
export type VisibilityName = "public" | "organization" | "private" | "sealed";
/** A known vulnerability in a package that a repository uses. */
export type Vulnerability = {
  repo: string;
  /** The first name it was published under, and a code for the package. It stays the same when the version changes. */
  id: string;
  ecosystem: Ecosystem;
  package: string;
  /** Under which it was published, such as its CVE number. */
  names: (string)[];
  summary: string;
  severity: Severity;
  /** When it was published, as in `2026-12-22T09:45:02Z`. */
  published: string;
  uses: (VulnerableUse)[];
  found_at: number;
  /** Since when no vulnerable version is used any more. */
  gone_at?: number | null;
  dismissed?: DismissedAs | null;
};
export type VulnerableUse = {
  version: string;
  /** The nearest later version without it. Absent if there is none. */
  fixed_in?: string | null;
  /** The files that name it. */
  files: (string)[];
};
/** `minutes`, or `event` with an optional condition. */
export type WaitStep = {
  minutes?: number | null;
  event?: string | null;
  /** About the event awaited, as `event`. The run's own is `cause`. */
  when?: string | null;
  /** The step fails if the event has not come by then. */
  at_most_minutes?: number | null;
};
/** What keeps a pull request from merging, in short, for lists (PR-1). `needed` on the pull request itself says all of it. */
export type WaitsFor = {
  /** In plain words. */
  text: string;
  waits: NeededFrom;
  /** How many more things it needs. */
  more: number;
};
/** Stronger support that someone asked for (EV-22). */
export type WantedEvidence = {
  at_least: EvidenceStrength;
  by: Author;
  at: number;
  why: string;
  origin: Origin;
  /** Who is to supply it. */
  assignee?: string | null;
  /** The change it is asked for on. Without one it is asked for on the main branch. */
  on?: string | null;
  /** The run in which the agent that was asked works on it. */
  run?: string | null;
  /** Why the agent that was asked did not start. */
  not_started?: string | null;
};
/** What a ticket was promised, and whether that was kept. */
export type Watch = {
  ticket: string;
  team: string;
  promise: Promised;
  /** The name of the team's target, or the pull request that waits. */
  target: string;
  since: number;
  due: number;
  /** When it was flagged as at risk. */
  flagged?: number | null;
  /** When it was missed. */
  missed?: number | null;
  /** When what was promised happened. */
  kept?: number | null;
};
export type WatchedKind = {
  kind: FlagKind;
  on: boolean;
  /** Of those you can see. */
  open: number;
  harmless: number;
  problems: number;
};
export type WeakenedKind = "test_removed" | "test_skipped" | "assumption_added" | "check_disabled" | "limits_narrowed" | "fewer_cases" | "critical_marking_removed" | "owners_changed" | "policy_changed" | "workflow_changed" | "statement_changed" | "expectation_changed" | "check_missing" | "test_set_aside";
export type Week = {
  /** When it began, in milliseconds since 1970. The last one ends now. */
  from: number;
  created: Figure;
  finished: Figure;
  /** The work that was finished, in estimates. A ticket without one counts as 1. */
  work: Figure;
  by_people: Figure;
  by_agents: Figure;
  reopened: Figure;
};
export type What = "folder" | "file" | "program" | "link" | "submodule";
export type Whereabouts = {
  path?: string | null;
  /** The commit that brought it. */
  commit?: Oid | null;
};
export type Which = {
  ticket: string;
};
export type WhichSide = "ours" | "theirs";
/** Whose work it is. */
export type Whose = "people" | "agents" | "plumbline";
export type Why = "mention" | "group" | "everyone" | "direct" | "decision" | "answer" | "not_sent";
/** Why evidence does not raise what is said about a claim. */
export type WhyNotCounted = "failed" | "undecided" | "inconsistent" | "out_of_date" | "retried" | "reported" | "model_only" | "by_producer";
/** Open work of an agent that someone should look at. */
export type WishAstray = {
  /** The work, such as `pull:12`. */
  about: string;
  title: string;
  /** The agent, or whoever answers for the workflow. */
  by: string;
  trouble: WishTrouble;
  /** In one sentence, why. */
  what: string;
  /** What ended or changed, such as `ticket:k3f9`. */
  because?: string | null;
  /** When the work began, in milliseconds since 1970. */
  since: number;
};
/** Where the way back ends. */
export type WishEnd = "agent" | "gone" | "hidden" | "workflow" | "goal" | "person";
/** A ticket or goal that work is for. */
export type WishServed = {
  /** Such as `ticket:k3f9`, `project:harbor` or `initiative:growth`. */
  about: string;
  title: string;
  over: boolean;
};
/** One step on the way from a wish to the work. */
export type WishStep = {
  /** The object, such as `ticket:k3f9`. Absent if you cannot read it or it is gone. */
  about?: string | null;
  title: string;
  /** What happened here, in one sentence. */
  what: string;
  by?: Author | null;
  /** The beginning of what was asked for here, in the words of whoever asked. Comparing one step with the next shows how the request changed. */
  words?: string | null;
  /** Milliseconds since 1970. Absent if you cannot read it. */
  at?: number | null;
};
/** Why someone should look at work that goes on. */
export type WishTrouble = "unasked" | "over" | "changed";
/** A claim that no longer counts, with who said so and why. */
export type WithdrawnClaim = {
  claim: ClaimText;
  said: SaidAbout;
};
export type Work = {
  id: string;
  /** The operation that started it. */
  operation: string;
  /** What it works on, such as `outgoing_address:k3f9`. */
  subject: string;
  place: Scope;
  /** Who started it. */
  by: string;
  /** The program that did it for them, if one did. */
  client?: string | null;
  /** The run it came from, if it came from one. */
  run?: string | null;
  state: WorkState;
  /** How many of `of` are done. */
  done: number;
  /** Absent while it is not known. */
  of?: number | null;
  /** Why it failed, and what to do. */
  problem?: string | null;
  /** Milliseconds since 1970. */
  started: number;
  /** Milliseconds since 1970. Absent while it goes on. */
  ended?: number | null;
};
/** A place to run commands in: always the same, clean, and shut off from others (CI-2). */
export type WorkEnvironment = {
  image?: string | null;
  /** Commands that prepare it, such as installing a tool. */
  setup?: string | null;
  size?: MachineSize;
  env?: Record<string, string>;
};
/** What agents and people who work on a ticket do. */
export type WorkOn = "go_on" | "stop" | "start_over";
export type WorkState = "going" | "finished" | "cancelled" | "failed";
export type Workflow = {
  id: string;
  /** The team, repository or organization it belongs to. */
  place: Scope;
  /** Accountable for what it does. It can never do more than they can (ACC-12). */
  owner: string;
  name: string;
  about: string;
  status: WorkflowStatus;
  /** The version that runs. Versions count from 1. */
  version: number;
  /** The number of the newest version. One that waits to be accepted does not run yet. */
  latest?: number;
  /** A change to it waits until someone else accepts it. */
  reviewed?: boolean;
  /** The version that waits, if it is not kept in a repository. */
  waits?: WorkflowWaits | null;
  /** The file in its repository that says what it is, if it is kept there. */
  path?: string | null;
  /** The agent whose own work it is, given to it directly and not by a workflow that someone wrote. Plumbline keeps it in step with the agent, so nobody edits it. */
  of_agent?: string | null;
  /** The event kinds it listens to, and where. */
  listens: ((unknown)[])[];
  /** The components that it uses, so that whoever changes one knows for whom. */
  uses?: (string)[];
  /** Other workflows can run it, or use its step. */
  shared?: boolean;
  /** It is paused because an agent is that added or changed it, and goes on with that agent. */
  held?: boolean;
  /** Whoever paused it by hand. Then it waits for someone to turn it on, whatever else held it. */
  paused_by?: Author | null;
  /** Someone can start it with a run that failed, for an agent to look at (CI-9). */
  repairs?: boolean;
  /** Events that matched while it was paused. */
  missed: number;
  created_at: number;
  created_by: Author;
};
export type WorkflowAsStep = {
  /** The workflow's identifier. */
  id: string;
  /** The one in force when it runs, if left out. */
  version?: number | null;
  inputs?: Record<string, unknown>;
};
/** Who made a workflow what it is, for its page. */
export type WorkflowAuthors = {
  /** The agents that added or changed it, or something it uses, since a person last accepted it as it stands. It pauses when one of them does. */
  agents: (string)[];
  /** What its text allows, and it may not do because of who made it what it is. */
  held_back: (string)[];
  /** What it still could not do if you accepted it as it stands, because you may not do it. */
  beyond_you: (string)[];
};
export type WorkflowDefinition = {
  name: string;
  /** What it is for, in a sentence. */
  about?: string;
  /** How to use it, for others who run it from their workflows. A few lines. */
  help?: string;
  /** What starts it. Without any, it never starts. */
  on?: (WorkflowTrigger)[];
  /** Checked for every trigger, after the trigger's own `when`. */
  when?: string | null;
  /** Asked for when it is started by hand or by another workflow. Read as `inputs.name`. */
  inputs?: (WorkflowInput)[];
  /** What runs are about, for `limits.overlap`. The event's subject if left out, such as `ticket:k3f9`. */
  subject?: string | null;
  limits?: WorkflowLimits;
  /** What it may do, beyond reading its own repository or team. */
  may?: WorkflowPermissions;
  /** Where steps run, by name, such as `dev`. Checks, agents and people who open a terminal in a run all get the same. */
  environments?: Record<string, WorkEnvironment>;
  steps?: (WorkflowStep)[];
  /** What a workflow that runs this one gets back, such as `{ link = "{{ steps.build.output }}" }`. */
  outputs?: Record<string, unknown>;
};
/** A file of the default branch, or one that only other branches have so far. */
export type WorkflowInCode = {
  repo: string;
  path: string;
  workflow: string;
  /** Why the text on the default branch cannot be used, if so. The earlier version stays in force. */
  problem?: string | null;
  /** A version that waits until someone accepts what it widens. */
  waits?: WorkflowWaits | null;
};
export type WorkflowInput = {
  name: string;
  about?: string;
  kind?: WorkflowInputKind;
  /** For a choice. */
  options?: (string)[];
  /** Without one, the input has to be given. */
  default?: unknown;
};
export type WorkflowInputKind = "text" | "number" | "yes_no" | "choice";
/** Limits that hold even when the author sets none (WF-10). */
export type WorkflowLimits = {
  /** For a whole run, not counting time paused or waiting. 60 if left out. */
  minutes?: number | null;
  /** The most one run may cost, in dollars. 5 if left out. */
  dollars?: number | null;
  /** Runs at the same time. 20 if left out. More wait in line. */
  at_once?: number | null;
  /** Runs started in any hour. 120 if left out. More are not started, and the reason is recorded. */
  per_hour?: number | null;
  /** What to do when a run about the same thing has not ended. */
  overlap?: WorkflowOverlap;
  /** How long a run may stay paused before it is cancelled. 72 if left out. */
  paused_hours?: number | null;
};
/** What one branch says instead of the default branch. */
export type WorkflowOnBranch = {
  repo: string;
  branch: string;
  path: string;
  workflow: string;
  version: number;
  /** If not empty, it does not run on the branch either, and these are the reasons. */
  widens: (string)[];
  /** Who moved the branch. */
  by: Author;
};
export type WorkflowOverlap = "cancel_older" | "skip" | "both" | "wait";
export type WorkflowPermissions = {
  /** Places it can read, such as `repo:site`. */
  read?: (Scope)[];
  /** Places it can change. */
  write?: (Scope)[];
  /** Places it can manage, which few workflows need. */
  manage?: (Scope)[];
  /** Network addresses its commands and calls can reach, such as `registry.npmjs.org`. */
  reach?: (string)[];
  /** What it can still change after it has read something from outside that nobody accepted: operations such as `tickets.comment`, or `tickets.*` for a whole area. Nothing if left out. */
  when_untrusted?: (string)[];
  /** Secrets that its steps can name. */
  secrets?: (string)[];
  /** Services to which its steps can prove which workflow they are, such as `sts.amazonaws.com`, so that no key for them has to be kept as a secret. */
  prove?: (string)[];
  /** Targets that it can deploy to, such as `production`. */
  deploy?: (string)[];
};
/** Something wrong with a workflow, and where (WF-6). */
export type WorkflowProblem = {
  /** The line in the text, if it could not be read at all. */
  line?: number | null;
  /** The step it is in, by position from 0. */
  step?: number | null;
  /** The field it is about, such as `needs`. */
  field: string;
  message: string;
};
/** Something that a run of the workflow can be for. */
export type WorkflowProofCase = {
  /** What stands in a proof as `for`: `target`, `branch`, `pull_request`, `merge_queue`, `schedule`, `by_hand`, `request`, `event`, or `test`. */
  for: string;
  /** The name of the target or branch. */
  name?: string | null;
  /** To be compared in full. Absent for a branch that does not exist, and for one that is older than proofs until the next commit comes to it. */
  subject?: string | null;
};
export type WorkflowProposalPart = {
  step: string;
  /** The file that shows how, such as `web/package.json`. */
  from: string;
  image: string;
  commands: (string)[];
  /** Addresses it can reach, to fetch what it needs. */
  reach: (string)[];
};
export type WorkflowStatus = "on" | "draft" | "paused" | "removed";
/** Exactly one of `run`, `agent`, `ask`, `act`, `call`, `wait` and `workflow`. */
export type WorkflowStep = {
  /** Short name for use in other steps, such as `test`. */
  id: string;
  name?: string;
  /** Steps that have to end first. The step before it if left out. Empty to start at once. */
  needs?: (string)[] | null;
  after?: StepAfter;
  /** A condition. The step is skipped if it does not hold. */
  when?: string | null;
  /** Runs the step once for each item: a list, or one value such as `{{ steps.find.output }}`. Read the item as `each`. */
  each?: unknown;
  /** Runs the step once for each combination, such as `{ node = ["22", "24"], os = ["alpine", "debian"] }`. Read a setting as `each.node`, also in `image`. */
  matrix?: Record<string, (unknown)[]>;
  /** Combinations to leave out. One setting is enough to leave out all that have it. */
  without?: (Record<string, unknown>)[];
  /** Divides test files over several machines by how long they took before. */
  split?: StepSplit | null;
  /** Makes the command a deployment. It runs once for each part, with `$TARGET`, `$PERCENT` and `$DEPLOYMENT`. To go back, the command of the earlier version runs again with `$ROLLBACK` set. */
  deploy?: StepDeploy | null;
  /** Keeps the command running for people to try, such as the shop as a pull request changes it. The step ends once the port answers. The copy is closed when a newer one is ready, and when the pull request or branch is. */
  preview?: StepPreview | null;
  /** Files in the repository that the command depends on, such as `src/**`. If they and everything else it is given are as in an earlier run, that result is used again. Name all of them: the command is given these files and no others, and no Git history. Evidence that it makes stays current while they are the same. */
  reuse?: (string)[];
  /** A step that is shared: `NAME@VERSION` from the catalog, such as `node-test@1`. It takes the place of what this step does. What it needs has to be in `may`. */
  uses?: string | null;
  /** What it asks for. */
  with?: Record<string, unknown>;
  /** A command, run by `bash -e`. Give it values through `env`, not with `{{ }}`, so that text other people wrote is never read as a command. */
  run?: string | null;
  agent?: AgentStep | null;
  ask?: AskStep | null;
  act?: ActStep | null;
  call?: CallStep | null;
  wait?: WaitStep | null;
  workflow?: WorkflowAsStep | null;
  /** For commands and agents. */
  env?: Record<string, string>;
  /** Secrets given to this step only, as environment variables of the same name. */
  secrets?: (string)[];
  /** Proofs of which workflow it is, each for one service. The environment variable of this name says in which file the step finds it, for example `AWS_WEB_IDENTITY_TOKEN_FILE = "sts.amazonaws.com"`. It lasts 10 minutes, and the file is kept fresh while the step runs. */
  prove?: Record<string, string>;
  /** The name of the environment it runs in. What the step itself says wins. */
  environment?: string | null;
  /** The image it runs in. */
  image?: string | null;
  /** Commands that prepare the container before the step's own work, such as installing a tool. */
  setup?: string | null;
  size?: MachineSize;
  /** The group of machines that runs it. Any that this place may use, if left out. */
  machines?: string | null;
  /** Started before the step, ready when it starts, and reached at `localhost`. */
  services?: (StepService)[];
  /** Files to keep when the step has ended, whether it succeeded or not. */
  keep?: (StepKeep)[];
  /** Earlier steps whose kept files are put in this step's folder. Those of a step that ran several times are put in folders such as `test-1` and `test-2`. */
  take?: (string)[];
  /** Folders to start from as an earlier run left them. */
  cache?: (StepCache)[];
  /** 15 if left out, or 60 for an agent. A wait or a question has no limit of its own. */
  minutes?: number | null;
  /** How many more times to try after a failure. */
  retries?: number;
  /** The first delay before trying again, doubled each time. 10 if left out. */
  retry_seconds?: number | null;
  /** Whether doing it twice does no harm. Yes if left out, except for calls that are not `GET`. */
  repeatable?: boolean | null;
  /** What to do when nobody knows whether it happened. */
  if_unknown?: StepIfUnknown;
  /** The run goes on, and can succeed, if this step fails. */
  may_fail?: boolean;
  /** Runs when everything else has ended, also after a failure or when the run is cancelled. */
  cleanup?: boolean;
  /** Reports its result as a check with this name, for the version the run is about. The workflow of a repository reports only about that repository. */
  check?: string | null;
};
/** Exactly one of `event`, `schedule`, `request`, `by_hand` and `called`. */
export type WorkflowTrigger = {
  /** Something that happened in Plumbline, such as `ticket.closed`. */
  event?: string | null;
  /** Where it happened, such as `team:core`. The workflow's own place if left out. */
  place?: Scope | null;
  /** Five fields: minute, hour, day of the month, month, day of the week. */
  schedule?: string | null;
  /** The time zone of the schedule, such as `America/Argentina/Buenos_Aires`. UTC if left out. */
  zone?: string | null;
  /** An incoming web request to the workflow's address with this name at its end. */
  request?: string | null;
  /** With `request`: the name of the secret that the sender signs its requests with. */
  signed_with?: string | null;
  /** Someone with write access can start it, giving its inputs. */
  by_hand?: boolean;
  /** With `by_hand`: whoever starts it can do through it what they could not do themselves (FAC-26). Otherwise a run they start is limited to their own access too. */
  lends_access?: boolean;
  /** Another workflow can run it as a step. */
  called?: boolean;
  /** A condition, such as `event.data.branch == 'main'`. `event.about` has what is set on the ticket an event is about, such as `event.about.type == 'bug'`. */
  when?: string | null;
};
/** One saved text of a workflow. Never changed afterwards (WF-5). */
export type WorkflowVersion = {
  workflow: string;
  number: number;
  place: Scope;
  /** As it was written, with its comments. */
  text: string;
  definition: WorkflowDefinition;
  by: Author;
  at: number;
};
export type WorkflowVersionLine = {
  number: number;
  by: Author;
  at: number;
};
export type WorkflowWaits = {
  version: number;
  /** What it could do that the version in force cannot, in words. */
  widens: (string)[];
  /** What it allows, or allowed before, and whoever changed it may not do (CODE-18). */
  beyond?: (string)[];
  /** It was changed by a run that had read something from outside. */
  outside?: boolean;
  /** Those who accepted it so far, each for what they may do. It needs others for the rest. */
  accepted?: (string)[];
  /** Who changed it, or brought it to the default branch. */
  by: Author;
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
/** What a step of a test would have done. */
export type WouldDo = {
  /** As in the workflow, with its values filled in. Values that only a step that was not done could give stay as they are written. */
  what: unknown;
  /** What it would cost, in millionths of a dollar. */
  cost: number;
  /** `cost` is what it cost on average lately, and not the most that it could. */
  usual: boolean;
};
/** A change to a branch that a rule on trial would have refused. */
export type WouldRefuse = {
  /** Milliseconds since 1970. */
  at: number;
  by: Author;
  branch: string;
  /** Where the branch went. Absent if it was deleted. */
  commit?: Oid | null;
  /** What was missing, in words. */
  missing: (string)[];
};
/** Who wrote something, for readers who may not see the list of members, such as guests. */
export type Writer = {
  id: string;
  name: string;
  kind: MemberKind;
};
/** Who wrote what is said about a part. */
export type WrittenBy = "code" | "person" | "program";

export interface Ops {
  /** Creates an agent with a sponsor, or adds a person who will sign in later. To invite a person, use access.invite. */
  "access.add_member": { input: {
  name: string;
  kind: MemberKind;
  /** `member` if left out. Only an owner can appoint owners and administrators. */
  role?: RoleName | null;
  /** The person or team accountable for an agent. You, if left out. */
  sponsor?: Subject | null;
  /** What the agent is for. */
  about?: string;
}; output: {
  id: string;
  name: string;
  kind: MemberKind;
  role: RoleName;
  /** The person or team accountable for an agent. While there is none, or they have left, the agent can do nothing (ACC-5). */
  sponsor?: Subject | null;
  /** The agent or person that created this agent. An agent cannot raise one it created (ACC-12). */
  created_by?: string | null;
  /** Other agents that changed what this agent is. They stay here when someone changes it again. */
  changed_by?: (string)[];
  /** The person's account, which is how they sign in. Agents have none. */
  account?: string | null;
  /** False once they left or were removed. They stay on record, because what they did does. */
  active: boolean;
} };
  /** Puts a member in a team, with everything the team can reach. */
  "access.add_to_team": { input: {
  team: string;
  member: string;
}; output: {
  team: string;
  member: string;
} };
  /** Creates a token for signing in from a program, limited to what you choose. It never does more than the member can, and what it does is shown as done by it. */
  "access.add_token": { input: {
  name: string;
  /** SHA-256, in lower-case hexadecimal, of a random secret of at least 32 bytes. Whoever makes the token keeps the secret. Plumbline never sees it. */
  hash: string;
  /** The member it signs in as: you, or an agent you answer for. You, if left out. */
  member?: string | null;
  /** What it is limited to. Everything the member can do, if left out. */
  caps?: Caps | null;
  /** Milliseconds since 1970. */
  expires?: number | null;
}; output: {
  /** Names the token, here and beside everything done with it. */
  client: string;
  name: string;
  /** Whom it signs in as. */
  member: string;
  caps: (Caps)[];
  /** Milliseconds since 1970, as are the others. */
  expires?: number | null;
  created: number;
  /** To within five minutes. */
  last_used?: number | null;
} };
  /** Confirms that someone or something keeps its access, or ends it at once. Nobody confirms their own access, unless there is no one else. */
  "access.answer_review": { input: {
  review: string;
  /** The `thing.id` of each entry, 100 at most. */
  things: (string)[];
  /** Whether they keep their access. If not, it ends at once. */
  keep: boolean;
  /** Why. It is kept with the answer, and shown to whoever loses access. */
  why?: string | null;
}; output: {
  id: string;
  kinds: (ReviewedKind)[];
  /** Milliseconds since 1970, as are the others. */
  started: number;
  due: number;
  /** Absent while it is open. */
  over?: number | null;
  /** Who started it. No member if it started by itself. */
  by: Author;
  /** What nobody confirms in time ends. */
  ends: boolean;
  total: number;
  kept: number;
  /** What someone chose to end. */
  ended: number;
  /** What nobody answered for, when the time was over. */
  unanswered: number;
  /** How much of that ended by itself. */
  lapsed: number;
} };
  /** Who changed access, policy, secrets and members, when and through which route, newest first. For administrators. Follow `next` to export all of it. */
  "access.audit": { input: {
  /** A person or agent who did it, or for whom it was done. */
  member?: string | null;
  /** What it was done to, such as `team:core` or `member:k3f9`. */
  object?: string | null;
  /** The start of the event's name, such as `access.` or `token.revoked`. */
  event?: string | null;
  /** Milliseconds since 1970. From this time on. */
  since?: number | null;
  /** Milliseconds since 1970. Before this time. */
  until?: number | null;
  /** Include ordinary work as well, where you can see it. */
  everything?: boolean;
  /** The `next` value of the page before. */
  before?: number | null;
  /** 100 if left out, 1,000 at most. */
  limit?: number | null;
}; output: {
  /** Newest first. */
  entries: (AuditEntry)[];
  /** Pass as `before` to continue. There can be more even when this page has few or none. */
  next?: number | null;
  /** Every record read for this page is unaltered and follows the one before it. */
  intact: boolean;
} };
  /** Changes the organization's name, or whether content by any member is trusted, which only a person can. */
  "access.change_organization": { input: {
  name?: string | null;
  /** Trust what any member writes, even where they cannot write to the repository or team. */
  trusts_members?: boolean | null;
}; output: {
  /** No other organization ever has it, also not one that takes over the address later. Empty for one from before there were ids, until something needs it. */
  id?: string;
  name: string;
  /** Content by any member counts as trusted, and not only by those who can write where it is (ACC-14). */
  trusts_members?: boolean;
} };
  /** Renames a team or changes who can read it without being invited. */
  "access.change_team": { input: {
  team: string;
  name?: string | null;
  visibility?: VisibilityName | null;
}; output: {
  scope: Scope;
  name: string;
  visibility: VisibilityName;
} };
  /** Creates a team, with you in it and managing it. Everyone in a team can write to it. */
  "access.create_team": { input: {
  name: string;
  /** Short lower-case name used in addresses, such as `core`. Cannot be changed. */
  handle: string;
  /** Who can read it without being invited. `organization` if left out. */
  visibility?: VisibilityName | null;
}; output: {
  scope: Scope;
  name: string;
  visibility: VisibilityName;
} };
  /** Says whether a member can do something to an object, and which rule decides it. For yourself, or for anyone where you have manage access. */
  "access.explain": { input: {
  member: string;
  /** A place such as `repo:web`, or an object in one such as `ticket:k3f9`. */
  object: string;
  /** What they would do there. `view` if left out. */
  action?: ActionName | null;
}; output: {
  allowed: boolean;
  /** The answer in one sentence, with the rule that decided it. */
  because: string;
  place: Scope;
  level: LevelName;
  /** Who took it away and why, if someone did and it was not given back. */
  taken?: Taken | null;
  /** What gives them access, and then everything that limits it. */
  steps: (Step)[];
} };
  /** Makes the people in a team those in a group of the identity provider, now and whenever the group changes, or stops that. Agents in the team stay. The answer says who joins, who leaves, and who gains and loses access to what. Ask for a preview to see that first. */
  "access.follow_group": { input: {
  /** The handle of the team, such as `payments`. */
  team: string;
  /** The `id` of the group. Leave it out to decide here again who is in the team. Those who are in it then stay. */
  group?: string | null;
  /** Why. Those who leave the team are shown it. An agent has to say, if anyone does. */
  why?: string | null;
}; output: {
  team: string;
  group?: string | null;
  /** People who come into the team. */
  joins: (string)[];
  /** People who leave it, because they are not in the group. */
  leaves: (string)[];
  /** Where people's and agents' access changes. The first 200 changes. */
  changes: (PlaceChange)[];
  /** Whether there are more changes than those. */
  more: boolean;
  /** At how many more places access changes that you cannot see. */
  unseen: number;
} };
  /** Sets what a member or team can do in a team, repository or channel. */
  "access.give": { input: {
  place: Scope;
  to: Subject;
  /** `none` takes access away. */
  level: LevelName;
  /** Why, if they get less than they had. They are shown it. An agent has to say. */
  why?: string | null;
}; output: {
  scope: Scope;
  subject: Subject;
  level: LevelName;
} };
  /** The groups that the organization's identity provider has told about, for choosing which one a team follows. For those who manage the team. */
  "access.groups": { input: {
  /** The handle of the team that would follow one of them, such as `payments`. */
  team: string;
}; output: (ProviderGroup)[] };
  /** What should have followed from something that happened and failed, such as telling another service. Each is tried again every minute. For administrators. If something stays here, its cause is in what the server prints. */
  "access.held_up": { input: Record<string, never>; output: {
  items: (Late)[];
  /** There are more than these. */
  more: boolean;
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
  /** Only someone who has shown that this address is theirs can accept. */
  email?: string | null;
  /** To make a link that works for whoever has it: the SHA-256, in lower-case hexadecimal, of a random secret of at least 32 bytes that goes in the link. */
  hash?: string | null;
  /** `member` if left out. A guest sees only what they are invited to. */
  role?: RoleName | null;
  /** A team, repository or channel they can use once they join. */
  place?: Scope | null;
  /** What they can do there. `read` if left out. */
  level?: LevelName | null;
  /** How long it stays open. 7 if left out, 30 at most. */
  days?: number | null;
}; output: {
  id: string;
  email?: string | null;
  /** SHA-256 of the secret in its link. */
  hash?: string | null;
  role: RoleName;
  /** What they can also do once they join. */
  place?: Scope | null;
  level: LevelName;
  by: Author;
  /** Milliseconds since 1970. */
  expires: number;
} };
  /** The member you are signed in as. */
  "access.me": { input: Record<string, never>; output: {
  id: string;
  name: string;
  kind: MemberKind;
  role: RoleName;
  /** The person or team accountable for an agent. While there is none, or they have left, the agent can do nothing (ACC-5). */
  sponsor?: Subject | null;
  /** The agent or person that created this agent. An agent cannot raise one it created (ACC-12). */
  created_by?: string | null;
  /** Other agents that changed what this agent is. They stay here when someone changes it again. */
  changed_by?: (string)[];
  /** The person's account, which is how they sign in. Agents have none. */
  account?: string | null;
  /** False once they left or were removed. They stay on record, because what they did does. */
  active: boolean;
} };
  /** One member: their profile, teams, access, and the agents they answer for. */
  "access.member": { input: {
  member: string;
}; output: {
  member: Member;
  about: string;
  /** The agent can do nothing until someone becomes its sponsor. */
  paused: boolean;
  /** The teams they are in that you can see. */
  teams: (string)[];
  /** What they were given, where you can see it. */
  access: (Grant)[];
  /** Who took away what their role gave them, and why, for themselves and those who manage members. */
  taken?: Taken | null;
  /** The agents they answer for. */
  sponsors: (Member)[];
  /** What you can do here. */
  can: MemberCan;
} };
  /** Everyone in the organization, people and agents. A guest sees those they share a place with. */
  "access.members": { input: {
  /** The `next` value of the page before. */
  after?: string | null;
  /** Those who left as well. */
  left?: boolean;
  /** How many to look through for one page. 200 if left out, 10,000 at most. */
  limit?: number | null;
}; output: {
  items: (Member)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** The organization's name and settings. */
  "access.organization": { input: Record<string, never>; output: {
  /** No other organization ever has it, also not one that takes over the address later. Empty for one from before there were ids, until something needs it. */
  id?: string;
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
  place: Place;
  given: (Grant)[];
  /** Access that was taken away and not given back, for those who can give it. */
  taken: (Taken)[];
  can_manage: boolean;
} };
  /** Puts a team inside another one, so that everyone in it also has what the other was given, or takes it out again. The answer says who gains and who loses access to what. Ask for a preview to see that first. */
  "access.place_team": { input: {
  /** The handle of the team to place, such as `payments`. */
  team: string;
  /** The handle of the team it goes inside of. Leave it out to take the team out of the one it is inside of now. */
  inside?: string | null;
  /** Why, if it leaves a team. Those who lose access are shown it. An agent has to say. */
  why?: string | null;
}; output: {
  team: string;
  inside?: string | null;
  /** Where people's and agents' access changes. The first 200 changes. */
  changes: (PlaceChange)[];
  /** Whether there are more changes than those. */
  more: boolean;
  /** At how many more places access changes that you cannot see. */
  unseen: number;
} };
  /** Takes a member out of a team, or lets you leave it. What they were given directly stays. */
  "access.remove_from_team": { input: {
  team: string;
  member: string;
  /** Why. They are shown it. An agent has to say, unless it leaves itself. */
  why?: string | null;
}; output: Record<string, never> };
  /** Takes someone out of the organization, or lets you leave it. Their access and tokens end at once, their agents pause, and what they made stays. */
  "access.remove_member": { input: {
  member: string;
  /** Why. It stays on their page here. An agent has to say, unless it leaves itself. */
  why?: string | null;
}; output: {
  /** The agents they answered for, which can do nothing until someone takes them over. */
  paused: (Member)[];
} };
  /** One review: what is reviewed, who added it, when it was last used, what it reaches, and what was answered. What is not used comes first. Follow `next` to export all of it. */
  "access.review": { input: {
  review: string;
  show?: ReviewShow;
  after?: string | null;
}; output: {
  review: AccessReview;
  /** What was never used comes first, then what was used longest ago. */
  entries: (ReviewEntry)[];
  next?: string | null;
  can_manage: boolean;
} };
  /** How often access is reviewed, what is reviewed, and what happens to what nobody confirms. */
  "access.review_rules": { input: Record<string, never>; output: {
  /** Days from the start of one review to the next. 0 if none starts by itself. */
  every_days: number;
  /** Days there are to answer. */
  days: number;
  kinds: (ReviewedKind)[];
  /** What nobody confirms in time ends. Otherwise it is only listed. */
  ends: boolean;
  /** Why it was set this way. */
  reason: string;
  by?: Author | null;
  at?: number;
} };
  /** Reviews of who and what has access, newest first: all of them for administrators, and for others those that wait for them. */
  "access.reviews": { input: {
  /** The `next` value of the page before. */
  after?: string | null;
}; output: {
  items: (AccessReviewOut)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Stops an access token, and any made with it, from working at once. Administrators can revoke anyone's. */
  "access.revoke_token": { input: {
  client: string;
}; output: Record<string, never> };
  /** Changes the name, description or picture of you, or of an agent you answer for. */
  "access.set_profile": { input: {
  member: string;
  name?: string | null;
  about?: string | null;
  /** A PNG, JPEG or WebP image of up to 100 KB as a `data:` address. Empty to remove it. */
  picture?: string | null;
}; output: {
  id: string;
  name: string;
  kind: MemberKind;
  role: RoleName;
  /** The person or team accountable for an agent. While there is none, or they have left, the agent can do nothing (ACC-5). */
  sponsor?: Subject | null;
  /** The agent or person that created this agent. An agent cannot raise one it created (ACC-12). */
  created_by?: string | null;
  /** Other agents that changed what this agent is. They stay here when someone changes it again. */
  changed_by?: (string)[];
  /** The person's account, which is how they sign in. Agents have none. */
  account?: string | null;
  /** False once they left or were removed. They stay on record, because what they did does. */
  active: boolean;
} };
  /** Lets the identity provider add and remove members by itself, with SCIM, using a secret you give it. */
  "access.set_provisioning": { input: {
  /** SHA-256, in lower-case hexadecimal, of a random secret of at least 32 bytes that you give to the provider. Whoever makes it keeps it. Stops provisioning, if left out. */
  hash?: string | null;
}; output: Record<string, never> };
  /** Decides how often access is reviewed, what is reviewed, and whether what nobody confirms in time ends. The last owner never loses access that way. */
  "access.set_review_rules": { input: {
  /** Days from one review to the next, up to 730. 0 for none that start by themselves. */
  every_days: number;
  /** Days there are to answer, from 1 to 90. 14 if left out. */
  days?: number | null;
  /** What is reviewed. Everything, if left out. */
  kinds?: (ReviewedKind)[] | null;
  /** Whether what nobody confirms in time ends. If not, administrators see it listed. */
  ends?: boolean;
  /** Why. It is shown with the rule. */
  reason: string;
}; output: {
  /** Days from the start of one review to the next. 0 if none starts by itself. */
  every_days: number;
  /** Days there are to answer. */
  days: number;
  kinds: (ReviewedKind)[];
  /** What nobody confirms in time ends. Otherwise it is only listed. */
  ends: boolean;
  /** Why it was set this way. */
  reason: string;
  by?: Author | null;
  at?: number;
} };
  /** Changes a member's role in the organization. Only an owner can appoint or change owners and administrators. */
  "access.set_role": { input: {
  member: string;
  role: RoleName;
  /** Why, if they can do less with it. They are shown it. An agent has to say. */
  why?: string | null;
}; output: {
  id: string;
  name: string;
  kind: MemberKind;
  role: RoleName;
  /** The person or team accountable for an agent. While there is none, or they have left, the agent can do nothing (ACC-5). */
  sponsor?: Subject | null;
  /** The agent or person that created this agent. An agent cannot raise one it created (ACC-12). */
  created_by?: string | null;
  /** Other agents that changed what this agent is. They stay here when someone changes it again. */
  changed_by?: (string)[];
  /** The person's account, which is how they sign in. Agents have none. */
  account?: string | null;
  /** False once they left or were removed. They stay on record, because what they did does. */
  active: boolean;
} };
  /** Lets members sign in through an identity provider, with OpenID Connect or SAML, and can require it. */
  "access.set_single_sign_on": { input: {
  /** Turns single sign-on off, if left out. */
  provider?: Provider | null;
  /** Members can get in no other way. Owners still can, so that a broken provider locks nobody out for good. Access tokens go on working. */
  required?: boolean;
  /** Whoever the provider knows becomes a member by signing in. Otherwise they have to be invited, or added by the provider. */
  joins?: boolean;
}; output: {
  /** None is set up, if left out. */
  provider?: Provider | null;
  /** Whether the secret the provider gave for Plumbline is set. Only some providers need one. */
  has_secret: boolean;
  required: boolean;
  joins: boolean;
  /** Whether the provider can add and remove members by itself. */
  provisioning: boolean;
} };
  /** Makes you, another person or a team accountable for an agent. A paused agent continues with whatever its new sponsor can do. */
  "access.set_sponsor": { input: {
  agent: string;
  /** You, if left out. */
  sponsor?: Subject | null;
}; output: {
  id: string;
  name: string;
  kind: MemberKind;
  role: RoleName;
  /** The person or team accountable for an agent. While there is none, or they have left, the agent can do nothing (ACC-5). */
  sponsor?: Subject | null;
  /** The agent or person that created this agent. An agent cannot raise one it created (ACC-12). */
  created_by?: string | null;
  /** Other agents that changed what this agent is. They stay here when someone changes it again. */
  changed_by?: (string)[];
  /** The person's account, which is how they sign in. Agents have none. */
  account?: string | null;
  /** False once they left or were removed. They stay on record, because what they did does. */
  active: boolean;
} };
  /** How members sign in through the organization's identity provider. */
  "access.single_sign_on": { input: Record<string, never>; output: {
  /** None is set up, if left out. */
  provider?: Provider | null;
  /** Whether the secret the provider gave for Plumbline is set. Only some providers need one. */
  has_secret: boolean;
  required: boolean;
  joins: boolean;
  /** Whether the provider can add and remove members by itself. */
  provisioning: boolean;
} };
  /** Puts everything that gives access to the people who manage it, to keep or to end. For administrators. What happens to what nobody confirms is said by the rules for reviews. */
  "access.start_review": { input: {
  /** What is reviewed. What the rules say, if left out. */
  kinds?: (ReviewedKind)[] | null;
  /** Days there are to answer, from 1 to 90. What the rules say, if left out. */
  days?: number | null;
}; output: {
  id: string;
  kinds: (ReviewedKind)[];
  /** Milliseconds since 1970, as are the others. */
  started: number;
  due: number;
  /** Absent while it is open. */
  over?: number | null;
  /** Who started it. No member if it started by itself. */
  by: Author;
  /** What nobody confirms in time ends. */
  ends: boolean;
  total: number;
  kept: number;
  /** What someone chose to end. */
  ended: number;
  /** What nobody answered for, when the time was over. */
  unanswered: number;
  /** How much of that ended by itself. */
  lapsed: number;
} };
  /** One team: who is in it and what it can reach. */
  "access.team": { input: {
  /** Its handle, such as `core`. */
  team: string;
}; output: {
  place: Place;
  /** Who is in it, by member identifier. Not those of the teams inside it. */
  members: (string)[];
  /** The team it is inside of, whose access it also has. */
  inside?: string | null;
  /** The teams directly inside it, which have its access too. */
  teams: (string)[];
  /** The group of the identity provider that says who is in it. Then people are added and taken out there, and only agents here. */
  follows?: ProviderGroup | null;
  /** What the team was given elsewhere, where you can see it. */
  access: (Grant)[];
  can_manage: boolean;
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
  member: string;
  /** The program that did it for them. It is then shown as done by that program, and never as written by the person (ACC-11). */
  client?: string | null;
  /** The run it came from (ACC-5). */
  run?: string | null;
}; output: {
  name: string;
  kind: MemberKind;
  active: boolean;
  has_picture: boolean;
  /** Who answers for the agent. */
  sponsor?: string | null;
  /** The program that acted for them. */
  client?: string | null;
} };
  /** Stops an invitation from being accepted. */
  "access.withdraw_invitation": { input: {
  invitation: string;
}; output: Record<string, never> };
  /** Stops someone who has only your email address from getting your account. */
  "account.cancel_recovery": { input: Record<string, never>; output: Record<string, never> };
  /** Creates an organization, with you as its owner. It is among your organizations a moment later. */
  "account.create_organization": { input: {
  name: string;
  /** Short lower-case name used in addresses, such as `acme`. Cannot be changed. */
  handle: string;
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
  org: string;
  /** The secret in the link you were given. */
  secret?: string | null;
  /** The invitation you were sent by email. It is for one of your own addresses. */
  invitation?: string | null;
}; output: Record<string, never> };
  /** Your name, addresses, and ways to sign in, in every organization. */
  "account.me": { input: Record<string, never>; output: {
  id: string;
  name: string;
  emails: (string)[];
  passkeys: (PasskeyInfo)[];
  password: boolean;
  recovery_code: boolean;
  /** Someone who has only the email address gets the account at this time, unless you stop it. */
  recovering?: number | null;
  /** The organization whose single sign-on made this account. */
  made_by?: string | null;
  deletion?: Deletion | null;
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
  /** What happened in the organization, with who did it and through which route. Ask again with the position it reached to catch up without missing anything. */
  "activity.list": { input: {
  /** Changes after this position, oldest first. Left out, it answers the most recent ones, newest first. */
  after?: number | null;
  /** Changes before this position, newest first. Pass `earlier` of the page before. */
  before?: number | null;
  /** Only changes to this object, such as `ticket:k3f9`. */
  subject?: string | null;
  /** Only these kinds, such as `ticket.claimed`. A kind that ends in a dot stands for all that start with it. */
  kinds?: (string)[];
  /** Only what this member did. */
  by?: string | null;
  /** Only what people did, or agents, or Plumbline by itself. */
  whose?: Whose | null;
  /** 50 if left out, 200 at most. */
  limit?: number | null;
}; output: {
  changes: (ActivityChange)[];
  /** Everything up to here was looked at. Pass it as `after` to go on from here, now or later. */
  reached: number;
  /** There is more after `reached` already. */
  more: boolean;
  /** Pass it as `before` to look further back. Absent at the beginning, and when reading forwards. */
  earlier?: number | null;
} };
  /** Says that something an agent learned from outside can be relied on. Until a person does this, trusted runs do not use it. */
  "agents.accept_memory": { input: {
  agent: string;
  memory: string;
}; output: {
  id: string;
  agent: string;
  text: string;
  sources: (Source)[];
  /** Written after reading something from outside that nobody had accepted. */
  untrusted: boolean;
  accepted?: AcceptedBy | null;
  /** The run it was learned in. */
  run: string;
  /** The person who last changed what it says, if one did. */
  corrected_by?: Author | null;
  at: number;
  seq: number;
} };
  /** Creates a workflow that comes with the product, and the agents that work in it. You answer for both. It starts nothing until it is turned on. */
  "agents.add_ready_made": { input: {
  /** Which one, by its `id`. */
  ready_made: string;
  /** Such as `team:core`. */
  team?: Scope | null;
  /** Such as `repo:site`. */
  repo?: Scope | null;
  channel?: Scope | null;
  /** The time zone of its schedule, such as `America/Argentina/Buenos_Aires`. UTC if left out. */
  zone?: string | null;
  /** Turn it on at once. If not, you can look at it and change it first. */
  turn_on?: boolean;
}; output: {
  workflow: Workflow;
  /** The agents that work in it. Those there already that could do the work are used again. */
  agents: (Agent)[];
  /** Places its agents cannot reach yet, because you do not manage them. Someone who does can give them access. */
  waits_for: (Scope)[];
} };
  /** Starts an agent on a task of its own. It can do no more for you than you could, and tells how it went when it is done. */
  "agents.assign": { input: {
  /** Its identifier or its name. */
  agent: string;
  /** What it should do, in plain words. */
  task: string;
  /** What the task is about, such as `ticket:k3f9`. */
  about?: string | null;
  /** The team or repository to work for. That of what it is about, if left out. */
  place?: Scope | null;
  /** The most this may cost. */
  dollars?: number | null;
}; output: {
  id: string;
  /** Failures of earlier runs that this one has to try again (MQ-5). */
  cases?: (FailedCase)[];
  /** The part of a deployment that it carries out, if it was started for one. */
  deploys?: RunForDeployment | null;
  /** For a run that keeps a preview or a terminal open. */
  behind?: RunForDoor | null;
  /** For a test, which shows what the workflow would do. */
  trial?: RunTrial | null;
  workflow: string;
  version: number;
  place: Scope;
  name: string;
  state: RunState;
  /** In words, why it is where it is: what it waits for, or how it ended. */
  note: string;
  cause: RunCause;
  /** Runs about the same subject take turns (WF-11). */
  about: string;
  /** The earlier run that has to end before this one starts. */
  ahead?: string | null;
  /** The contents its checks speak about. */
  contents?: RepoContents | null;
  inputs: Record<string, unknown>;
  /** What it gives back to a run that started it. */
  output?: unknown;
  /** It succeeded, but an agent in it said that it did only a part of its work, or could not do it at all and the run went on without (FAC-11). */
  partly?: boolean;
  /** How many runs led to this one (WF-13). */
  depth: number;
  /** Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. */
  asked_by?: string | null;
  /** Who answered for its workflow when it started, or for the agent outside Plumbline that asked for it. It stays so when someone takes over, so a run always leads back to the same (G17). */
  answers?: Subject | null;
  /** Where its result will be read, if it sees only what everyone there may see (CHAT-8). */
  audience?: Scope | null;
  /** It is help for another run, and stays within what that could do (FAC-10). */
  within?: RunWithin | null;
  /** The workflows behind the run that started this one, each with its version. Whatever limits those because of who made them limits this too (CODE-18). */
  under?: ((unknown)[])[];
  /** It has executed or read untrusted content (ACC-14). */
  untrusted: boolean;
  /** It was so from its beginning, by what started it or the version it is about. Doing all of it again begins the same way, and not with what its own steps read later. */
  began_untrusted?: boolean;
  /** Its version is one that only a branch has, and not the one in force. */
  edited?: boolean;
  /** It only shows what would happen: no other workflow starts because of it. */
  rehearsal?: boolean;
  /** Any step was started, so stopping it cleans up. */
  started: boolean;
  pause?: RunPause | null;
  created_at: number;
  created_seq: number;
  started_at?: number | null;
  ended_at?: number | null;
  /** Milliseconds spent running, up to `since`. Waiting and pauses do not count. */
  worked: number;
  /** Milliseconds that its steps were ready and waited for a machine. */
  waited?: number;
  since?: number | null;
  limits: WorkflowLimits;
  /** The budgets it draws on, its own first. */
  draws: (string)[];
  /** Set aside for cleanup and not used yet, in millionths of a dollar. */
  cleanup_aside: number;
  /** Has a step run by an agent, so an emergency stop covers it. */
  has_agent: boolean;
  /** When it next looks at its own time limits. */
  alarm?: number | null;
} };
  /** Finds the mistakes in the description of an agent without saving it, and turns its text into a form or a form into text. */
  "agents.check": { input: {
  text?: string | null;
  /** If `text` is given too, it is changed to say this, and its comments stay. */
  definition?: AgentDefinition | null;
}; output: {
  text: string;
  /** Absent if the text cannot be read. */
  definition?: AgentDefinition | null;
  problems: (AgentProblem)[];
} };
  /** Has two versions of an agent do the same past tasks again, to compare how they went, what they cost and how long they took. They only rehearse: nothing they do is kept. It costs what the models cost, for each version and task. */
  "agents.compare": { input: {
  /** Its identifier or its name. */
  agent: string;
  /** The versions to compare. */
  first: number;
  second: number;
  /** Runs whose tasks they do again. The agent's latest ones, if left out. */
  tasks?: (string)[] | null;
  /** How many of the latest tasks, up to 100. 20 if left out. */
  most?: number | null;
  /** The most that one version may spend on one task. What the agent may spend, if left out. */
  dollars?: number | null;
}; output: {
  id: string;
  agent: string;
  /** The versions that are compared. */
  first: number;
  second: number;
  by: Author;
  at: number;
  tasks: (ComparisonPair)[];
} };
  /** How two versions of an agent did on the same past tasks: how each task went, what it cost and how long it took. It says how many tasks count, and names a better version only if there were enough. */
  "agents.comparison": { input: {
  comparison: string;
}; output: {
  id: string;
  agent: string;
  first: number;
  second: number;
  by: Author;
  at: number;
  /** How many tasks both versions finished. Only these count. */
  counted: number;
  /** Tasks that are still being done. */
  open: number;
  /** Tasks left out because you cannot read all that was read for them. */
  hidden: number;
  totals: (ComparedTotal)[];
  /** By how each went, as the agent says or as a person judged it. */
  outcome: ComparisonMeasure;
  /** Only tasks that neither version failed. */
  cost: ComparisonMeasure;
  time: ComparisonMeasure;
  tasks: (ComparedTask)[];
} };
  /** Which versions of an agent were compared with each other, the latest first. */
  "agents.comparisons": { input: {
  /** Its identifier. */
  agent: string;
}; output: {
  /** The latest first. */
  items: (ComparisonLine)[];
} };
  /** Changes one thing that an agent remembers. It works by your words from its next task on. */
  "agents.correct_memory": { input: {
  agent: string;
  memory: string;
  text: string;
}; output: {
  id: string;
  agent: string;
  text: string;
  sources: (Source)[];
  /** Written after reading something from outside that nobody had accepted. */
  untrusted: boolean;
  accepted?: AcceptedBy | null;
  /** The run it was learned in. */
  run: string;
  /** The person who last changed what it says, if one did. */
  corrected_by?: Author | null;
  at: number;
  seq: number;
} };
  /** Has a model write a workflow or an agent from what you want in your own words, or change one you have. It takes a moment: read it with agents.get_draft. Nothing is saved until you save the text. */
  "agents.draft": { input: {
  what: DraftOf;
  /** What it should do, or what should change, in your words. */
  wish: string;
  /** The text to change. Leave out for something new. */
  text?: string | null;
  /** Where a workflow belongs, such as `team:core`. Not for an agent. */
  place?: Scope | null;
  /** The model that writes it, such as `claude-opus-5-6`. The organization's first one if left out. */
  model?: string | null;
}; output: {
  id: string;
  state: DraftState;
  /** What it wrote, once it is ready. It is not saved. */
  text: string;
  /** What the model says about it, or why there is no text. */
  said: string;
  /** The model that writes it. */
  model: string;
  /** What it cost so far, in millionths of a dollar. */
  cost: number;
} };
  /** All work of all workflows at once: what is waiting, running, blocked on a person and done, with how much ended, what failed and what it cost. */
  "agents.flow": { input: {
  /** Only this team or repository. Everything you can see if left out. */
  place?: Scope | null;
  /** How many days back to count what was done, up to 90. 7 if left out. */
  days?: number | null;
}; output: {
  lanes: (FlowLane)[];
  /** Oldest first. */
  days: (FlowDay)[];
  /** Emergency stops in force. */
  stops: (AgentStop)[];
  /** There was more than could be counted, so the numbers are too low. */
  cut: boolean;
} };
  /** Removes one thing that an agent remembers, or everything that you can see of it. It cannot be brought back. */
  "agents.forget": { input: {
  agent: string;
  /** One entry. Everything you can see of its memory, if left out. */
  memory?: string | null;
}; output: {
  removed: number;
} };
  /** One agent: how it should work, its model, what it may use and where, its limits, and who answers for it. */
  "agents.get": { input: {
  agent: string;
  /** An earlier version. The one it works by now if left out. */
  version?: number | null;
}; output: {
  member: Member;
  /** Absent for an agent that works outside Plumbline. */
  agent?: Agent | null;
  /** Its text. Absent if it names places you cannot see. */
  text?: string | null;
  paused: boolean;
  can_change: boolean;
  /** Pass as `expect` for `member:` and its identifier when changing it. */
  at: number;
} };
  /** What became of a workflow or an agent that you had written from a description. */
  "agents.get_draft": { input: {
  draft: string;
}; output: {
  id: string;
  state: DraftState;
  /** What it wrote, once it is ready. It is not saved. */
  text: string;
  /** What the model says about it, or why there is no text. */
  said: string;
  /** The model that writes it. */
  model: string;
  /** What it cost so far, in millionths of a dollar. */
  cost: number;
} };
  /** Says which version did a task better, after reading what both did. That counts instead of how the agents say it went. */
  "agents.judge": { input: {
  comparison: string;
  /** The run that did the task in the past. */
  task: string;
  /** Which did it better. Leave it out to go by what the agents say again. */
  better?: Better | null;
}; output: {
  id: string;
  agent: string;
  /** The versions that are compared. */
  first: number;
  second: number;
  by: Author;
  at: number;
  tasks: (ComparisonPair)[];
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
  items: (AgentListed)[];
  /** Whether any model provider is connected. Without one, agents that Plumbline runs cannot work. */
  can_think: boolean;
} };
  /** What an agent keeps from one task to the next, and where each thing came from. You see what came only from places that you can read. */
  "agents.memory": { input: {
  agent: string;
  /** Only entries with these words. */
  search?: string | null;
  after?: number | null;
}; output: {
  /** Latest first. */
  items: (Remembered)[];
  /** Give this as `after` for more. */
  next?: number | null;
} };
  /** What became of the changes that a workflow or an agent made: how many were merged, taken back, sent back by a reviewer or abandoned, about how much time people spent on them, and what a merged change cost. Only work in places you can read is counted. */
  "agents.quality": { input: {
  /** Either a workflow, or an agent. */
  workflow?: string | null;
  agent?: string | null;
  /** How far to look back, up to 52. 12 if left out. */
  weeks?: number | null;
}; output: {
  total: Quality;
  /** What everything cost for each change that was merged and stayed, in millionths of a dollar. Absent if there is none. */
  cost_of_merged?: number | null;
  /** Oldest first. Work counts in the week in which it began. */
  weeks: (QualityWeek)[];
  /** Latest first. */
  versions: (QualityVersion)[];
  /** The latest changes. */
  changes: (ChangeByRun)[];
  /** There was more than could be counted. */
  cut: boolean;
} };
  /** Workflows that you can add as they are, with the agents that work in them. Once added, they are yours to change. */
  "agents.ready_made": { input: Record<string, never>; output: {
  items: (ReadyMadeWorkflow)[];
} };
  /** Creates an agent from its text or its form, or saves a new version of one. You answer for an agent you create, and it can never do more than you can. Where you manage a place it asks for, it is given access there. */
  "agents.save": { input: {
  /** To change an agent there is. A new one if left out. */
  agent?: string | null;
  /** The agent as text. */
  text?: string | null;
  /** The agent as data. If `text` is given too, that is changed to say this, and what else is written there stays. */
  definition?: AgentDefinition | null;
  /** Who answers for a new agent. You, if left out. */
  sponsor?: Subject | null;
}; output: {
  agent: Agent;
  /** Places the agent asks for and cannot reach yet, because you do not manage them. Someone who does can give it access. */
  waits_for: (Scope)[];
} };
  /** Changes the most a working agent may cost in this step. The budgets of its run, workflow, team and organization still hold. */
  "agents.set_limit": { input: {
  run: string;
  /** The step's position in its workflow, from 0. */
  at: number;
  /** For a step with `each`, which item, from 1. */
  item?: number;
  /** The most this step may cost in all, what it cost already included. */
  dollars: number;
}; output: Record<string, never> };
  /** Stops all agent activity in a place at once. Every agent run there pauses, nothing is cleaned up, and no new one starts until it is lifted. */
  "agents.stop_all": { input: {
  /** `org`, a team or a repository. */
  place: Scope;
}; output: {
  place: Scope;
  by: Author;
  at: number;
} };
  /** Sends a message to an agent while it works. It reads it before it goes on thinking, and treats it as part of its task. */
  "agents.tell": { input: {
  run: string;
  /** The step's position in its workflow, from 0. */
  at: number;
  /** For a step with `each`, which item, from 1. */
  item?: number;
  text: string;
}; output: Record<string, never> };
  /** Everything an agent was told, said, did and got back in a step of a run, in order. It can be searched. */
  "agents.transcript": { input: {
  run: string;
  /** The step's position in its workflow, from 0. */
  at: number;
  /** For a step with `each`, which item, from 1. */
  item?: number;
  /** Begin at this line, counted from 0. */
  from?: number;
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
  run: string;
  /** The step's position in its workflow, from 0. */
  at: number;
  /** For a step with `each`, which item, from 1. */
  item?: number;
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
  /** The budgets of teams, repositories, workflows and the organization that you can see. Those of single runs are on the run. */
  "budgets.list": { input: {
  place?: Scope | null;
  after?: string | null;
}; output: {
  items: (Budget)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Limits what a team, repository, workflow, agent, run or the organization may spend. Work that does not fit is paused, not lost, and goes on when you raise the budget. An agent can lower a budget, and cannot raise one that its own work may count against. */
  "budgets.set": { input: {
  /** `org`, `team:…`, `repo:…`, `workflow:…`, `agent:…` or `run:…`. */
  budget: string;
  dollars: number;
  /** Start again from nothing after this many days. 30 if left out. A run's budget never starts again. */
  days?: number | null;
}; output: {
  /** `run:…`, `workflow:…`, `team:…`, `repo:…`, or `org`. */
  id: string;
  place: Scope;
  limit: number;
  spent: number;
  aside: number;
  /** `spent` starts again from nothing after this many milliseconds. Never, if absent. */
  period?: number | null;
  since: number;
} };
  /** Adds a picture that everyone in the organization can use as an emoji. */
  "chat.add_emoji": { input: {
  /** Written between colons: `shipit` for `:shipit:`. */
  name: string;
  /** A PNG, GIF, JPEG or WebP picture of up to 64 KB, in base64. */
  base64: string;
}; output: {
  /** Written between colons, as in `:shipit:`. */
  name: string;
  /** The picture as a data address: `data:image/png;base64,…`. */
  image: string;
  by: Author;
} };
  /** Adds members or whole teams to a channel. In a private channel, or for a guest or a team, this needs manage access. */
  "chat.add_members": { input: {
  channel: string;
  members?: (string)[];
  teams?: (string)[];
}; output: Record<string, never> };
  /** Closes a channel to new messages, or opens it again. Everything in it stays and can be searched. */
  "chat.archive_channel": { input: {
  channel: string;
  /** False to open it again. */
  archived: boolean;
}; output: {
  id: string;
  kind: ChannelKind;
  /** Empty for direct messages, which are called after who is in them. */
  name: string;
  /** What it is for. */
  purpose: string;
  /** What is going on now. */
  topic: string;
  created_by: Author;
  created_at: number;
  /** Nothing can be added while it is archived. */
  archived: boolean;
  /** Messages go after this many days. The organization's own setting applies too, and the shorter of the two counts. */
  keep_days?: number | null;
  /** The shortest time of the organizations it is shared with. */
  partner_days?: number | null;
  /** For direct messages: whom it was opened for, with whoever opened it. */
  between?: (string)[];
  /** For direct messages: who answers for the agents in it, and so reads it too (CHAT-17). */
  sponsors?: (SponsorHere)[];
  /** An agent in it got another sponsor, so it goes on in a new conversation. This one can only be read, and not by the agent. */
  over?: boolean;
} };
  /** Marks channels you are in as favorites, or puts them in one of your sections, several at once. Only you see this order. */
  "chat.arrange_channels": { input: {
  /** Channels and direct conversations that you are in. */
  channels: (string)[];
  /** Whether they are among your favorites, at the top. */
  favorite?: boolean | null;
  /** The section to put them in, or an empty text for none. */
  section?: string | null;
}; output: Record<string, never> };
  /** What happened in a conversation since you last read it: who wrote, what was decided or became work, and the messages that matter most. Every item is an original message, and nothing is written by a model. */
  "chat.catch_up": { input: {
  conversation: string;
  /** The number of the last message you know. What you have read, if left out. */
  since?: number | null;
  /** Instead, everything written at this time or later. Milliseconds since 1970. */
  from?: number | null;
}; output: {
  since: number;
  messages: number;
  from_people: number;
  by: (Writer)[];
  /** Objects that were linked, most often first. */
  objects: (string)[];
  /** The messages that matter most, in the order they were written. */
  highlights: (Highlight)[];
  /** Older messages that were not looked at, because there are too many. */
  not_looked_at: number;
} };
  /** What was posted, edited, deleted or reacted to since you last looked. Ask again from the position you get, and nothing is missed or repeated, however long you were away. */
  "chat.changes": { input: {
  conversation: string;
  /** The position from the last answer, or 0 for everything. */
  after: number;
  /** About how many messages to get at once. 100 if left out, and at most. */
  limit?: number | null;
}; output: {
  about: About;
  /** For a thread, the message it is under. */
  root?: MessageShown | null;
  /** Each message as it is now, once, in the order they last changed. */
  messages: (MessageShown)[];
  /** Pass as `after` next time. */
  at: number;
  /** There is more now. Ask again at once. */
  more: boolean;
  /** Messages with lower numbers than this are no longer kept. */
  first: number;
} };
  /** A channel, who is in it, and how long its messages are kept. */
  "chat.channel": { input: {
  channel: string;
}; output: {
  channel: Channel;
  name: string;
  members: (ChannelMember)[];
  teams: (string)[];
  /** Whether you are in it. */
  joined: boolean;
  muted: boolean;
  bots_muted: boolean;
  /** What applies now, from this channel's setting and the organization's. */
  keep_days?: number | null;
  /** For a direct conversation: who answers for the agents in it, and reads it for that reason. */
  sponsors: (AnsweringFor)[];
  /** The organizations it is shared with. Their members read everything here. */
  shared: (ShareOut)[];
  can_manage: boolean;
  /** Pass as `expect` when changing the channel, to be refused if it changed in between. */
  version: number;
} };
  /** Channels you can see and may join, by name, whether or not you are in them. */
  "chat.channels": { input: {
  archived?: boolean;
  /** Only those with this in the name, topic or purpose. */
  text?: string | null;
  /** Only those you are in, or only those you are not in. */
  joined?: boolean | null;
  after?: string | null;
}; output: {
  items: (ChannelFound)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Takes up another organization's offer to share a channel, from the link they sent. Then choose who of this organization is in it. */
  "chat.connect_channel": { input: {
  /** The address of the organization that offers it, from the link. */
  host: string;
  share: string;
  /** SHA-256, in lower-case hexadecimal, of the secret in the link. */
  hash: string;
  /** Who of this organization is in it. */
  members?: (string)[];
}; output: {
  id: string;
  /** The address of the organization the channel belongs to. */
  host: string;
  state: LinkState;
  /** Absent until the other organization answered. */
  now?: There | null;
  /** Who of this organization is in it. */
  members: (Writer)[];
  /** Where it opens, if you are in it. */
  path?: string | null;
} };
  /** Creates a channel, with you managing it. Anyone in the organization can find and join it, unless it is private. */
  "chat.create_channel": { input: {
  name: string;
  /** What it is for. */
  purpose?: string;
  /** Only for those invited. Not even owners of the organization see that it exists. */
  private?: boolean;
  /** Everyone in these teams is in it, now and later. */
  teams?: (string)[];
  members?: (string)[];
}; output: {
  id: string;
  kind: ChannelKind;
  /** Empty for direct messages, which are called after who is in them. */
  name: string;
  /** What it is for. */
  purpose: string;
  /** What is going on now. */
  topic: string;
  created_by: Author;
  created_at: number;
  /** Nothing can be added while it is archived. */
  archived: boolean;
  /** Messages go after this many days. The organization's own setting applies too, and the shorter of the two counts. */
  keep_days?: number | null;
  /** The shortest time of the organizations it is shared with. */
  partner_days?: number | null;
  /** For direct messages: whom it was opened for, with whoever opened it. */
  between?: (string)[];
  /** For direct messages: who answers for the agents in it, and so reads it too (CHAT-17). */
  sponsors?: (SponsorHere)[];
  /** An agent in it got another sponsor, so it goes on in a new conversation. This one can only be read, and not by the agent. */
  over?: boolean;
} };
  /** Deletes a message you wrote, or any message in a place you manage. Its text and files are gone for good, and a mark says that it was there. */
  "chat.delete": { input: {
  message: string;
}; output: Record<string, never> };
  /** Deletes a group. Messages that mentioned it stay as they are. */
  "chat.delete_group": { input: {
  handle: string;
}; output: Record<string, never> };
  /** Removes one of your sections. You stay in its channels, which go back to the others. */
  "chat.delete_section": { input: {
  section: string;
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
  /** Stays as it is, if left out. */
  text?: string | null;
  progress?: MessageProgress | null;
  reaches?: number | null;
}; output: {
  message: Message;
  /** Members that the text mentions but who cannot read this conversation. They were not told. */
  cannot_read: (string)[];
  /** Names in the text that several members have. Nobody was told. Write `@member:` and the identifier. */
  unclear: (string)[];
} };
  /** Changes a channel's name, purpose, topic, or how long its messages are kept. What you leave out stays as it is. Anyone who can write can set the topic. */
  "chat.edit_channel": { input: {
  channel: string;
  name?: string | null;
  purpose?: string | null;
  topic?: string | null;
  /** Remove messages after this many days. 0 to follow the organization's setting again. */
  keep_days?: number | null;
}; output: {
  id: string;
  kind: ChannelKind;
  /** Empty for direct messages, which are called after who is in them. */
  name: string;
  /** What it is for. */
  purpose: string;
  /** What is going on now. */
  topic: string;
  created_by: Author;
  created_at: number;
  /** Nothing can be added while it is archived. */
  archived: boolean;
  /** Messages go after this many days. The organization's own setting applies too, and the shorter of the two counts. */
  keep_days?: number | null;
  /** The shortest time of the organizations it is shared with. */
  partner_days?: number | null;
  /** For direct messages: whom it was opened for, with whoever opened it. */
  between?: (string)[];
  /** For direct messages: who answers for the agents in it, and so reads it too (CHAT-17). */
  sponsors?: (SponsorHere)[];
  /** An agent in it got another sponsor, so it goes on in a new conversation. This one can only be read, and not by the agent. */
  over?: boolean;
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
  id: string;
  kind: ChannelKind;
  /** Empty for direct messages, which are called after who is in them. */
  name: string;
  /** What it is for. */
  purpose: string;
  /** What is going on now. */
  topic: string;
  created_by: Author;
  created_at: number;
  /** Nothing can be added while it is archived. */
  archived: boolean;
  /** Messages go after this many days. The organization's own setting applies too, and the shorter of the two counts. */
  keep_days?: number | null;
  /** The shortest time of the organizations it is shared with. */
  partner_days?: number | null;
  /** For direct messages: whom it was opened for, with whoever opened it. */
  between?: (string)[];
  /** For direct messages: who answers for the agents in it, and so reads it too (CHAT-17). */
  sponsors?: (SponsorHere)[];
  /** An agent in it got another sponsor, so it goes on in a new conversation. This one can only be read, and not by the agent. */
  over?: boolean;
} };
  /** Says that you want to stay in channels that you have not read for a while. Leaving them is not suggested again for three months. */
  "chat.keep_channels": { input: {
  channels: (string)[];
}; output: Record<string, never> };
  /** Leaves a channel. You can join a public one again, but have to be invited to a private one. */
  "chat.leave_channel": { input: {
  channel: string;
}; output: Record<string, never> };
  /** Leaves several channels at once, and says for each that you are still in why that is. You can join public ones again, but have to be invited to private ones. */
  "chat.leave_channels": { input: {
  channels: (string)[];
}; output: (LeftChannel)[] };
  /** Messages you can read that link to an object, show its discussion, or that it was made from, newest first. */
  "chat.linked": { input: {
  /** Such as `ticket:k3f9`. */
  object: string;
  after?: string | null;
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
  id: string;
  /** `channel:…`, `thread:…`, or the object it is about. */
  conversation: string;
  /** Its place in the conversation, from 1. */
  n: number;
  place: Scope;
  channel?: string | null;
  by: string;
  at: number;
  /** Markdown. `@ada` mentions, and `ticket:k3f9` links. */
  text: string;
  /** It was written by an agent, a workflow or a connected program, not by a person on screen. */
  automatic: boolean;
  /** A step of a workflow posted it, in the name of whoever owns the workflow. */
  workflow?: boolean;
  /** How it got here, unless it was written in the web app: `mcp`, `api`, `cli`, or `run`. */
  route?: string | null;
  /** The program that wrote it for them. It is shown as posted by that program (ACC-11). */
  client?: string | null;
  /** The run it came from. */
  run?: string | null;
  /** The person an agent wrote it for. */
  asked_by?: string | null;
  /** Where the text came from, and whether agents may rely on it (ACC-14). */
  origin: Origin;
  urgent?: boolean;
  edited_at?: number | null;
  /** Who deleted it. Its text and files are gone. */
  deleted_by?: string | null;
  /** The log position of its newest change, counting reactions and replies. */
  changed: number;
  /** Identifiers of files. Read them with `files.get`. */
  files?: (string)[];
  /** Objects the text links to. */
  objects?: (string)[];
  /** It is here because this object's discussion is followed here. Its thread is that discussion. */
  shows?: string | null;
  /** The part of the object it is about, such as `pull:12#line-3`. Whoever owns the object keeps what that means. */
  part?: string | null;
  /** This only repeats a reply from a thread, which has this identifier. */
  repeats?: string | null;
  /** For a reply that was also sent to the channel: the message that repeats it there. */
  repeated_in?: string | null;
  decision?: string | null;
  /** What was made from it, such as a ticket. */
  became?: (string)[];
  progress?: MessageProgress | null;
  pinned?: boolean;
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
  id: string;
  /** `channel:…`, `thread:…`, or the object it is about. */
  conversation: string;
  /** Its place in the conversation, from 1. */
  n: number;
  place: Scope;
  channel?: string | null;
  by: string;
  at: number;
  /** Markdown. `@ada` mentions, and `ticket:k3f9` links. */
  text: string;
  /** It was written by an agent, a workflow or a connected program, not by a person on screen. */
  automatic: boolean;
  /** A step of a workflow posted it, in the name of whoever owns the workflow. */
  workflow?: boolean;
  /** How it got here, unless it was written in the web app: `mcp`, `api`, `cli`, or `run`. */
  route?: string | null;
  /** The program that wrote it for them. It is shown as posted by that program (ACC-11). */
  client?: string | null;
  /** The run it came from. */
  run?: string | null;
  /** The person an agent wrote it for. */
  asked_by?: string | null;
  /** Where the text came from, and whether agents may rely on it (ACC-14). */
  origin: Origin;
  urgent?: boolean;
  edited_at?: number | null;
  /** Who deleted it. Its text and files are gone. */
  deleted_by?: string | null;
  /** The log position of its newest change, counting reactions and replies. */
  changed: number;
  /** Identifiers of files. Read them with `files.get`. */
  files?: (string)[];
  /** Objects the text links to. */
  objects?: (string)[];
  /** It is here because this object's discussion is followed here. Its thread is that discussion. */
  shows?: string | null;
  /** The part of the object it is about, such as `pull:12#line-3`. Whoever owns the object keeps what that means. */
  part?: string | null;
  /** This only repeats a reply from a thread, which has this identifier. */
  repeats?: string | null;
  /** For a reply that was also sent to the channel: the message that repeats it there. */
  repeated_in?: string | null;
  decision?: string | null;
  /** What was made from it, such as a ticket. */
  became?: (string)[];
  progress?: MessageProgress | null;
  pinned?: boolean;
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
  channel: string;
  /** Everything. */
  muted: boolean;
  /** What agents, workflows and connected programs post. */
  bots_muted: boolean;
}; output: Record<string, never> };
  /** Mutes several channels you are in at once, or none of them any more. Messages that mention you by name still reach you. */
  "chat.mute_channels": { input: {
  channels: (string)[];
  /** False to hear everything from them again. */
  muted: boolean;
}; output: Record<string, never> };
  /** Opens the direct conversation between you and up to 8 others, and creates it the first time. An agent's sponsor is always part of it. */
  "chat.open_direct": { input: {
  /** The others. Nobody, for notes to yourself. */
  members: (string)[];
}; output: {
  id: string;
  kind: ChannelKind;
  /** Empty for direct messages, which are called after who is in them. */
  name: string;
  /** What it is for. */
  purpose: string;
  /** What is going on now. */
  topic: string;
  created_by: Author;
  created_at: number;
  /** Nothing can be added while it is archived. */
  archived: boolean;
  /** Messages go after this many days. The organization's own setting applies too, and the shorter of the two counts. */
  keep_days?: number | null;
  /** The shortest time of the organizations it is shared with. */
  partner_days?: number | null;
  /** For direct messages: whom it was opened for, with whoever opened it. */
  between?: (string)[];
  /** For direct messages: who answers for the agents in it, and so reads it too (CHAT-17). */
  sponsors?: (SponsorHere)[];
  /** An agent in it got another sponsor, so it goes on in a new conversation. This one can only be read, and not by the agent. */
  over?: boolean;
} };
  /** Your channels, direct messages and threads, with what you have not read. */
  "chat.overview": { input: Record<string, never>; output: {
  /** Your own sections, in your order. */
  sections: (ChannelSection)[];
  channels: (ChannelLine)[];
  direct: (ChannelLine)[];
  /** Threads and discussions you follow that have replies you have not seen, newest first. */
  threads: (string)[];
  /** Mentions and direct messages you have not read, leaving out those held back while you are off. */
  mentions: number;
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
  text?: string;
  /** Identifiers of files you uploaded. */
  files?: (string)[];
  /** For a reply: show it in the channel as well. */
  in_channel_too?: boolean;
  /** Reaches people who are off or do not want to be disturbed, if they allow it. */
  urgent?: boolean;
  /** Needed to mention more than 20 people: how many you agree to reach. */
  reaches?: number | null;
  /** For a lengthy task: post one message, and change it with `chat.edit` as the task goes on. */
  progress?: MessageProgress | null;
}; output: {
  message: Message;
  /** Members that the text mentions but who cannot read this conversation. They were not told. */
  cannot_read: (string)[];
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
  message: string;
  /** An emoji, or one of the organization's own as `:shipit:`. */
  emoji: string;
  /** False to take it back. */
  on?: boolean;
}; output: Record<string, never> };
  /** Messages of a channel, a thread, or the discussion of an object, oldest first. Without a block you get the newest. */
  "chat.read": { input: {
  /** `channel:…`, `thread:…` with the identifier of the message it is under, or an object such as `ticket:k3f9`. */
  conversation: string;
  /** Which 50 messages: block 0 has numbers 1 to 50. The newest, if left out. */
  block?: number | null;
}; output: {
  about: About;
  block: number;
  messages: (MessageShown)[];
  /** Whether there are earlier ones that are still kept. */
  earlier: boolean;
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
  public?: number | null;
  private?: number | null;
  direct?: number | null;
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
  name: string;
  members: (string)[];
}; output: {
  /** What to write after the @. */
  handle: string;
  name: string;
  members: (string)[];
  created_by: Author;
} };
  /** Makes a section for some of your channels, or renames or moves one. Only you see it. */
  "chat.save_section": { input: {
  name: string;
  /** The section to rename. A new one, if left out. */
  section?: string | null;
  /** Where it comes among your sections, counted from 0. At the end, if left out. */
  at?: number | null;
  /** Channels to put in it. */
  channels?: (string)[];
}; output: {
  id: string;
  name: string;
} };
  /** Sends a message at a time you choose. Whether you may write there is checked again then, and you are told if it could not be sent. */
  "chat.schedule": { input: {
  conversation: string;
  text: string;
  files?: (string)[];
  /** Milliseconds since 1970, up to a year from now. */
  at: number;
}; output: {
  id: string;
  conversation: string;
  text: string;
  files: (string)[];
  /** Milliseconds since 1970. */
  at: number;
  /** Why it could not be sent at that time. Schedule it again or cancel it. */
  refused?: string | null;
} };
  /** Your messages that wait for their time, and those that could not be sent. */
  "chat.scheduled": { input: Record<string, never>; output: {
  messages: (Later)[];
} };
  /** Messages you can read that have all of the words, newest first. Narrow it down by who wrote them, where, when, and what they have attached. */
  "chat.search": { input: {
  text?: string;
  /** The member who wrote it. */
  by?: string | null;
  /** The channel it is in, threads included. */
  channel?: string | null;
  /** Written at or after this time. Milliseconds since 1970. */
  from?: number | null;
  /** Written before this time. */
  to?: number | null;
  has?: Has | null;
  after?: string | null;
}; output: {
  items: (MessageFound)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Sets your working hours, do not disturb, and whose urgent messages reach you all the same. What is held back arrives when you are back. */
  "chat.set_quiet": { input: {
  /** When you work. Outside these hours, messages wait until you are back. Leave it out to be reached at any time. */
  hours?: WorkingHours | null;
  /** Hold everything back until then. Milliseconds since 1970. */
  do_not_disturb_until?: number | null;
  urgent_from?: UrgentFrom;
}; output: {
  member: string;
  emoji?: string;
  text?: string;
  /** When the status ends. Milliseconds since 1970. */
  until?: number | null;
  hours?: WorkingHours | null;
  /** Hold everything back until then. */
  do_not_disturb_until?: number | null;
  /** Whose urgent messages reach them all the same. */
  urgent_from?: UrgentFrom;
} };
  /** Sets how many days messages are kept in public channels, private channels and direct messages. Older ones are removed for good. Discussions of tickets, pull requests and runs are kept as long as those are. */
  "chat.set_retention": { input: {
  public?: number | null;
  private?: number | null;
  direct?: number | null;
}; output: {
  public?: number | null;
  private?: number | null;
  direct?: number | null;
} };
  /** Sets who of this organization is in a channel that another organization shares. Those left out lose access. */
  "chat.set_shared_members": { input: {
  share: string;
  /** All of them. */
  members: (string)[];
}; output: {
  id: string;
  /** The address of the organization the channel belongs to. */
  host: string;
  state: LinkState;
  /** Absent until the other organization answered. */
  now?: There | null;
  /** Who of this organization is in it. */
  members: (Writer)[];
  /** Where it opens, if you are in it. */
  path?: string | null;
} };
  /** Tells others what you are doing, until a time you choose. */
  "chat.set_status": { input: {
  /** Empty to clear the status. */
  text?: string;
  emoji?: string;
  /** When it ends. Milliseconds since 1970. */
  until?: number | null;
}; output: {
  member: string;
  emoji?: string;
  text?: string;
  /** When the status ends. Milliseconds since 1970. */
  until?: number | null;
  hours?: WorkingHours | null;
  /** Hold everything back until then. */
  do_not_disturb_until?: number | null;
  /** Whose urgent messages reach them all the same. */
  urgent_from?: UrgentFrom;
} };
  /** Offers a channel to another organization, through a link that works once. Its administrators choose who of their members joins. They see everything in the channel, also what was written before, and messages are kept for the shorter time of the two organizations. */
  "chat.share_channel": { input: {
  channel: string;
  /** SHA-256, in lower-case hexadecimal, of a random secret of at least 32 bytes that goes into the link. Plumbline never sees the secret. */
  hash: string;
}; output: {
  id: string;
  channel: string;
  /** The address of the organization it is shared with. Absent while nobody took up the offer. */
  with?: string | null;
  name: string;
  /** Who of theirs is in the channel. */
  members: (Writer)[];
  /** The other organization's own setting. The shortest one counts. */
  their_days?: number | null;
  /** How long messages are kept now. */
  keep_days?: number | null;
  by: Writer;
} };
  /** Channels that other organizations share with this one: those you are in, or all of them if you manage the organization. */
  "chat.shared": { input: Record<string, never>; output: (LinkOut)[] };
  /** Shows the discussion of a ticket, pull request or run as a thread in a channel. Replies in either place are the same messages. Only those with access to the object can read them. */
  "chat.show_discussion": { input: {
  channel: string;
  /** Such as `ticket:k3f9`. */
  object: string;
}; output: {
  id: string;
  /** `channel:…`, `thread:…`, or the object it is about. */
  conversation: string;
  /** Its place in the conversation, from 1. */
  n: number;
  place: Scope;
  channel?: string | null;
  by: string;
  at: number;
  /** Markdown. `@ada` mentions, and `ticket:k3f9` links. */
  text: string;
  /** It was written by an agent, a workflow or a connected program, not by a person on screen. */
  automatic: boolean;
  /** A step of a workflow posted it, in the name of whoever owns the workflow. */
  workflow?: boolean;
  /** How it got here, unless it was written in the web app: `mcp`, `api`, `cli`, or `run`. */
  route?: string | null;
  /** The program that wrote it for them. It is shown as posted by that program (ACC-11). */
  client?: string | null;
  /** The run it came from. */
  run?: string | null;
  /** The person an agent wrote it for. */
  asked_by?: string | null;
  /** Where the text came from, and whether agents may rely on it (ACC-14). */
  origin: Origin;
  urgent?: boolean;
  edited_at?: number | null;
  /** Who deleted it. Its text and files are gone. */
  deleted_by?: string | null;
  /** The log position of its newest change, counting reactions and replies. */
  changed: number;
  /** Identifiers of files. Read them with `files.get`. */
  files?: (string)[];
  /** Objects the text links to. */
  objects?: (string)[];
  /** It is here because this object's discussion is followed here. Its thread is that discussion. */
  shows?: string | null;
  /** The part of the object it is about, such as `pull:12#line-3`. Whoever owns the object keeps what that means. */
  part?: string | null;
  /** This only repeats a reply from a thread, which has this identifier. */
  repeats?: string | null;
  /** For a reply that was also sent to the channel: the message that repeats it there. */
  repeated_in?: string | null;
  decision?: string | null;
  /** What was made from it, such as a ticket. */
  became?: (string)[];
  progress?: MessageProgress | null;
  pinned?: boolean;
} };
  /** Your own status, working hours, and do not disturb. */
  "chat.status": { input: Record<string, never>; output: {
  member: string;
  emoji?: string;
  text?: string;
  /** When the status ends. Milliseconds since 1970. */
  until?: number | null;
  hours?: WorkingHours | null;
  /** Hold everything back until then. */
  do_not_disturb_until?: number | null;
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
  id: string;
  conversation: string;
  text: string;
  files: (string)[];
  /** Milliseconds since 1970. */
  at: number;
  /** Why it could not be sent at that time. Schedule it again or cancel it. */
  refused?: string | null;
} };
  /** Whether a workflow gives the checks that a branch's rules ask for, by name. If none does, nothing that needs the check can merge. Checks that another service reports are not looked at, because it says so only when it does. */
  "checks.given": { input: {
  repo: string;
  /** The names, at most 100. */
  checks: (string)[];
}; output: {
  checks: (OneCheckGiven)[];
} };
  /** Every check on one exact version of a repository, with all of its results. */
  "checks.list": { input: {
  repo: string;
  commit: string;
}; output: {
  checks: (Check)[];
} };
  /** For another service: says how its check went on one exact version. It is always shown as reported, and is required for a branch only if the branch's rules name it and you. */
  "checks.report": { input: {
  repo: string;
  /** The whole identifier of the commit that was checked. */
  commit: string;
  /** What the check is called, such as `licenses`. */
  name: string;
  state: CheckReportState;
  /** Where to read more. */
  link?: string | null;
}; output: {
  contents: RepoContents;
  name: string;
  state: CheckState;
  /** In order. */
  results: (CheckResult)[];
  /** The workflow and version that defines it, or absent for a reported one. */
  workflow?: (unknown)[] | null;
  run?: string | null;
  /** The outside service that reported it (CI-19). Shown as reported, always. */
  reported_by?: string | null;
  /** Where that service says more. */
  link?: string | null;
} };
  /** Who owns a file, and which parts of it are critical and why, by what the same version of the repository says. */
  "code.about_path": { input: {
  repo: string;
  at?: string | null;
  path: string;
}; output: {
  owners: (Subject)[];
  /** The parts of it that are critical. */
  critical: (CriticalCode)[];
} };
  /** Accepts exactly one change to a file that decides what automation may do, such as a workflow that asks for more than it had. A person who manages the repository has to do this. Until then the earlier version stays in force. */
  "code.accept": { input: {
  repo: string;
  path: string;
  /** The identifier of the file's contents before, as Git gives it. Absent if there is no file. */
  from?: Oid | null;
  /** And after. Absent if the change deletes the file. */
  to?: Oid | null;
}; output: {
  repo: string;
  path: string;
  /** What the file holds before. Absent if there is none. */
  from?: Oid | null;
  /** And after. Absent if the change deletes it. */
  to?: Oid | null;
  by: Author;
  /** Milliseconds since 1970. */
  at: number;
} };
  /** Adds a public key. Commits signed with it show who signed them, and an SSH key also lets you clone, fetch and push over SSH. A key belongs to one member. */
  "code.add_key": { input: {
  /** What to call it, such as the computer it is on. */
  name: string;
  /** The public key: a line that starts with `ssh-ed25519` or similar, or an OpenPGP public key block. */
  key: string;
  /** You if left out, or an agent you answer for. */
  member?: string | null;
}; output: {
  /** Tells it apart from every other key. */
  fingerprint: string;
  /** Whose it is. Absent for the key Plumbline signs with. */
  member?: string | null;
  /** What its owner calls it. */
  name: string;
  /** The public key itself. */
  key: string;
  /** How signatures refer to it. */
  names: (string)[];
  /** Milliseconds since 1970, as is the other. */
  added_at: number;
  added_by: Author;
  /** Absent while it counts. */
  removed_at?: number | null;
  /** When someone last connected to Git with it, to within an hour. */
  last_used?: number | null;
  /** What connecting with it is limited to: the same as the access token it was added with. */
  caps?: (Caps)[];
  /** Connecting with it ends with the access token it was added with. */
  until?: number | null;
} };
  /** Lets one credential be in the repository, with a reason that stays on record. For one that was replaced, or that opens nothing. Needs manage access. */
  "code.allow_secret": { input: {
  repo: string;
  /** The code of the credential, from the refusal or from `code.secrets`. */
  secret: string;
  /** Why it does no harm, such as that it was replaced or is only for a test. */
  reason: string;
}; output: {
  repo: string;
  id: string;
  /** Where it was seen first. Absent if it was allowed before it came. */
  seen?: CredentialAt | null;
  /** Milliseconds since 1970. */
  at: number;
  allowed?: CredentialAllowed | null;
} };
  /** Keeps a repository as it is: it can be read and not changed, until someone opens it again. */
  "code.archive": { input: {
  /** Its name or identifier. */
  repo: string;
}; output: {
  /** Never changes, unlike the name. */
  id: string;
  name: string;
  description: string;
  default_branch: string;
  state: RepoState;
  created_by: Author;
  /** Milliseconds since 1970. */
  created_at: number;
  visibility: VisibilityName;
  /** Your own level: `read`, `write` or `manage`. */
  access: LevelName;
  /** Whether anything has been pushed yet. */
  empty: boolean;
  /** The repository this is a copy of, if you can read that. */
  forked_from?: string | null;
  /** Where it is now, if another organization took it over. */
  moved_to?: MovedTo | null;
  /** How it is doing, if you asked for that in a list. Nothing while it is empty. */
  doing?: Doing | null;
} };
  /** The repositories you took over from other organizations lately, and whether they are here. */
  "code.arrivals": { input: Record<string, never>; output: (Arrival)[] };
  /** For each line of a file, the commit that wrote it, also where the file has moved since. */
  "code.blame": { input: {
  repo: string;
  /** A branch, a tag or a commit. The default branch if left out. */
  at?: string | null;
  /** From the top of the repository, such as `src/main.rs`. The top itself if left out. */
  path?: string;
}; output: {
  commit: Oid;
  pieces: (Piece)[];
  commits: Record<string, CommitView>;
  /** The pull requests that brought them, with their tickets, by commit. */
  brought: Record<string, Included>;
} };
  /** A repository's branches, by name, with the commit each is at. */
  "code.branches": { input: {
  repo: string;
  /** Only names that start with this. */
  starting?: string;
  after?: string | null;
}; output: {
  items: (Branch)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Makes the code for taking over a repository useless. Nothing changes if nobody used it yet. */
  "code.cancel_transfer": { input: {
  /** Its name or identifier. */
  repo: string;
}; output: Record<string, never> };
  /** One commit: its message, who wrote it, who signed it, and which files it changed. */
  "code.commit": { input: {
  repo: string;
  /** The commit, or enough of its first digits. A branch or tag also works. */
  commit: string;
}; output: {
  id: Oid;
  /** The first line of its message. */
  title: string;
  /** The rest of its message. */
  body: string;
  author: Person;
  /** Who put it where it is, if it was not the author. */
  committer?: Person | null;
  parents: (Oid)[];
  signed: Signed;
  /** Against its first parent. */
  changes: Changes;
  /** Branches that are exactly here now. */
  branches: (string)[];
  /** The pull request that brought it, with its tickets. */
  brought?: Included | null;
} };
  /** The lines of one file that a commit changed, against its first parent. */
  "code.commit_diff": { input: {
  repo: string;
  /** The commit, or enough of its first digits. A branch or tag also works. */
  commit: string;
  /** Where the file is after the commit, or was if it is gone. */
  path: string;
  /** How many lines to show around each change. 3 if left out. */
  around?: number | null;
  /** Do not show lines where only spaces changed. */
  ignore_space?: boolean;
}; output: {
  path: string;
  moved_from?: string | null;
  /** Groups of lines that changed, each with some around it. Absent if the file is not text or too large. */
  parts?: ((Line)[])[] | null;
  /** Not all changed lines are here. */
  cut: boolean;
} };
  /** The commits that led to a branch, tag or commit, newest first. With a path, only those that changed it, and where the file was before if it has moved. */
  "code.commits": { input: {
  repo: string;
  /** A branch, a tag or a commit. The default branch if left out. */
  at?: string | null;
  /** Only commits that changed this file or folder. */
  path?: string;
  after?: string | null;
}; output: {
  items: (CommitView)[];
  next?: string | null;
  /** The search stopped before the beginning of history, so older commits may be missing. */
  gave_up: boolean;
  /** The file came from another path in the last of these commits. Its history goes on there. */
  moved_from?: MovedFrom | null;
} };
  /** What one branch, tag or commit has that another does not: commits, and the files that differ. */
  "code.compare": { input: {
  repo: string;
  /** The older side: a branch, a tag or a commit. The default branch if left out. */
  from?: string | null;
  /** The newer side. */
  to: string;
  /** Compare the two as they are. Otherwise only what `to` added since they parted is shown, as in a pull request. */
  directly?: boolean;
}; output: {
  from: Oid;
  to: Oid;
  /** Where the two parted. Absent if they have nothing in common. */
  parted?: Oid | null;
  /** Commits that only `to` has, newest first, up to 250. */
  commits: (CommitView)[];
  /** How many commits only `to` has. Counted up to 10,000. */
  ahead: number;
  /** How many commits only `from` has. Counted up to 10,000. */
  behind: number;
  changes: Changes;
} };
  /** How far a branch of a fork is behind the original, and what only the fork has. */
  "code.compare_fork": { input: {
  /** The copy. */
  repo: string;
  /** The default branch if left out. */
  branch?: string | null;
}; output: {
  /** The original. */
  original: string;
  branch: string;
  /** Commits the copy does not have yet. At most 10,000 are counted. */
  behind: number;
  /** Commits only the copy has. */
  ahead: number;
} };
  /** Creates an empty repository, with you managing it. Push to it with Git, or add files here. */
  "code.create": { input: {
  /** Such as `payments`. Used in its address. */
  name: string;
  description?: string;
  /** Who can read it without being invited. `organization` if left out. */
  visibility?: VisibilityName | null;
  /** `main` if left out. */
  default_branch?: string | null;
}; output: {
  /** Never changes, unlike the name. */
  id: string;
  name: string;
  description: string;
  default_branch: string;
  state: RepoState;
  created_by: Author;
  /** Milliseconds since 1970. */
  created_at: number;
  visibility: VisibilityName;
  /** Your own level: `read`, `write` or `manage`. */
  access: LevelName;
  /** Whether anything has been pushed yet. */
  empty: boolean;
  /** The repository this is a copy of, if you can read that. */
  forked_from?: string | null;
  /** Where it is now, if another organization took it over. */
  moved_to?: MovedTo | null;
  /** How it is doing, if you asked for that in a list. Nothing while it is empty. */
  doing?: Doing | null;
} };
  /** Releases a version of the repository, with a tag, notes and files to download. Makes the tag if there is none. Everyone who can read the repository sees it, unless it is a draft. */
  "code.create_release": { input: {
  repo: string;
  tag: string;
  title?: string;
  /** Markdown. */
  notes?: string;
  /** Try it before others rely on it. */
  early?: boolean;
  /** Files to download: identifiers of uploads of yours, or of files it has already. */
  files?: (string)[];
  /** The branch or commit to release, if the tag does not exist yet. The tag is then made, and signed. */
  at?: string | null;
  /** Only save it, for those who can write. Publish it later with `code.edit_release`. */
  draft?: boolean;
}; output: {
  id: string;
  repo: string;
  tag: string;
  title: string;
  /** Markdown. */
  notes: string;
  files: (File)[];
  /** Try it before others rely on it. */
  early: boolean;
  /** The commit it is made of. Absent for a draft whose tag does not exist yet. */
  commit?: Oid | null;
  /** The release that it says what changed since. */
  since?: string | null;
  /** The merged pull requests in it, as they were when it was published. */
  pulls: (Included)[];
  made_by: Author;
  /** Milliseconds since 1970. */
  made_at: number;
  /** Absent for a draft, which only those who can write see. */
  published_at?: number | null;
  origin: Origin;
} };
  /** What the repository marks as critical in .forge/critical, each with the reason: files, definitions by name, or lines. Changes to it can need more approvals and stronger evidence. */
  "code.critical": { input: {
  repo: string;
  /** A branch, a tag or a commit. The default branch if left out. */
  at?: string | null;
}; output: {
  marks: (CriticalMark)[];
  problems: (Problem)[];
} };
  /** Takes a repository away from everyone, with its pull requests, tickets and releases. Those who managed it can restore it for 30 days. Then it is gone for good. */
  "code.delete": { input: {
  repo: string;
  /** The name of the repository, to confirm that you mean this one. */
  confirm: string;
}; output: {
  repo: string;
  name: string;
  by: Author;
  /** Milliseconds since 1970, as is the other. */
  at: number;
  /** Until when it can be restored. */
  until: number;
} };
  /** Deletes a release with its notes and files. The tag and the commits stay. */
  "code.delete_release": { input: {
  repo: string;
  /** Its tag, or its identifier. */
  release: string;
}; output: Record<string, never> };
  /** Repositories deleted in the last 30 days that you can restore. */
  "code.deleted": { input: Record<string, never>; output: (DeletedView)[] };
  /** The packages that the default branch uses, with their versions and licenses, from the lock files in it. Reads Cargo, npm, pnpm, Yarn, Go, Python, Ruby, PHP, NuGet, Gradle and Maven files. */
  "code.dependencies": { input: {
  repo: string;
  /** Only packages with this in their name. */
  search?: string | null;
  /** Only packages with this license, as given by `licenses`. An empty text is for those whose license is not known. */
  license?: string | null;
  /** Only packages that a file of the repository asks for by name. */
  direct?: boolean;
  /** How many to leave out from the start. */
  skip?: number;
}; output: {
  /** At most 100, by name. */
  items: (Dependency)[];
  /** How many fit what was asked for. */
  total: number;
  /** Over all packages, the most frequent first. */
  licenses: (LicenseCount)[];
  /** Those that were read, on the default branch. */
  files: (PackageFile)[];
  /** The code changed, and this is from before. */
  reading: boolean;
} };
  /** Says in plain words what a part of a repository does. What a person wrote is only changed by a person. What a program wrote is marked as such, and either is marked as out of date once the code changes. */
  "code.describe_part": { input: {
  repo: string;
  /** Its folder, as `code.map` gives it. Empty for everything that is in no other part. */
  part: string;
  /** What it does, in a few plain sentences. Leave it empty to go back to what the code says. */
  text: string;
}; output: {
  /** Its folder. Empty for everything that is in no other part. */
  path: string;
  /** The package it is, if it is one. */
  package?: string | null;
  files: number;
  /** Absent while nobody said, and its code does not either. */
  does?: Does | null;
  /** The parts it depends on, by their folders. */
  uses: (string)[];
  /** The parts that depend on it. */
  used_by: (string)[];
  /** What should always hold for it. */
  claims: Claims;
  /** How many changes it had in the last 30 days, and when the last one was. */
  changes: number;
  changed_at?: number | null;
  /** The last time that a person read, reviewed or approved something in it. */
  looked?: LastLook | null;
  /** It changes often, and no person looked at it for a week or longer: how many changes nobody has seen. */
  unseen?: number | null;
  commit: Oid;
  /** The code changed, and this is from before. */
  reading: boolean;
  /** Each use, with one place that shows it. */
  uses_at: (UseOfPart)[];
  used_at: (UsedBy)[];
  holds: (HoldsForPart)[];
  /** The latest changes of the last 90 days, at most 20, with what brought each. */
  latest: (ChangeOfPart)[];
  /** The last time that a person read, reviewed and approved something in it. */
  looks: (LastLook)[];
} };
  /** The lines of one file that differ between two branches, tags or commits. */
  "code.diff": { input: {
  repo: string;
  /** The older side: a branch, a tag or a commit. The default branch if left out. */
  from?: string | null;
  /** The newer side. */
  to: string;
  /** Compare the two as they are. Otherwise only what `to` added since they parted is shown, as in a pull request. */
  directly?: boolean;
  /** Where the file is in `to`, or was if it is gone. */
  path: string;
  /** How many lines to show around each change. 3 if left out. */
  around?: number | null;
  /** Do not show lines where only spaces changed. */
  ignore_space?: boolean;
}; output: {
  path: string;
  moved_from?: string | null;
  /** Groups of lines that changed, each with some around it. Absent if the file is not text or too large. */
  parts?: ((Line)[])[] | null;
  /** Not all changed lines are here. */
  cut: boolean;
} };
  /** Says that a known vulnerability does no harm in this repository, with a reason that stays on record. It stays dismissed when the version changes. Needs write access. */
  "code.dismiss_vulnerability": { input: {
  repo: string;
  /** Its `id`, from `code.vulnerabilities`. */
  vulnerability: string;
  /** Why it does no harm here, such as that the part with the problem is never used. */
  reason: string;
}; output: {
  repo: string;
  /** The first name it was published under, and a code for the package. It stays the same when the version changes. */
  id: string;
  ecosystem: Ecosystem;
  package: string;
  /** Under which it was published, such as its CVE number. */
  names: (string)[];
  summary: string;
  severity: Severity;
  /** When it was published, as in `2026-12-22T09:45:02Z`. */
  published: string;
  uses: (VulnerableUse)[];
  found_at: number;
  /** Since when no vulnerable version is used any more. */
  gone_at?: number | null;
  dismissed?: DismissedAs | null;
} };
  /** Writes a first version of the notes for a release, from the pull requests and tickets merged since the one before. Saves nothing. */
  "code.draft_notes": { input: {
  repo: string;
  /** The tag it will have. It need not exist yet. */
  tag: string;
  /** The branch or commit to release, if the tag does not exist. */
  at?: string | null;
}; output: {
  commit: Oid;
  /** The tag of the release before it. Absent for the first one. */
  since?: string | null;
  /** Markdown, from the titles of what was merged since. */
  notes: string;
} };
  /** Changes, adds, moves and deletes files as one signed commit, on a branch or on a new one. The rules for the branch apply, as with git push. To propose a change, give new_branch and open a pull request from it. */
  "code.edit": { input: {
  repo: string;
  /** The branch to change, or to start from. The default branch if left out. */
  branch?: string | null;
  /** The commit you were looking at. The edit is refused if a file it touches has changed on the branch since. Leave it out only while the repository is empty. */
  from?: Oid | null;
  /** Puts the commit on a new branch with this name and leaves the other as it is. For proposing a change, and for branches you cannot push to. */
  new_branch?: string | null;
  /** What the change is for. The first line is its title. */
  message: string;
  /** Made in this order, as one commit. At most 1,000. */
  changes: (FileEdit)[];
}; output: {
  commit: Oid;
  branch: string;
} };
  /** Changes the title, notes and files of a release, or publishes a draft. The tag of a published release stays as it is. */
  "code.edit_release": { input: {
  repo: string;
  /** Its tag, or its identifier. */
  release: string;
  tag: string;
  title?: string;
  /** Markdown. */
  notes?: string;
  /** Try it before others rely on it. */
  early?: boolean;
  /** Files to download: identifiers of uploads of yours, or of files it has already. */
  files?: (string)[];
  /** Make a draft visible to everyone who can read the repository. */
  publish?: boolean;
}; output: {
  id: string;
  repo: string;
  tag: string;
  title: string;
  /** Markdown. */
  notes: string;
  files: (File)[];
  /** Try it before others rely on it. */
  early: boolean;
  /** The commit it is made of. Absent for a draft whose tag does not exist yet. */
  commit?: Oid | null;
  /** The release that it says what changed since. */
  since?: string | null;
  /** The merged pull requests in it, as they were when it was published. */
  pulls: (Included)[];
  made_by: Author;
  /** Milliseconds since 1970. */
  made_at: number;
  /** Absent for a draft, which only those who can write see. */
  published_at?: number | null;
  origin: Origin;
} };
  /** Renames a repository, or changes its description or default branch. Links and Git addresses with the old name keep working. */
  "code.edit_repository": { input: {
  repo: string;
  /** The old name goes on leading here. */
  name?: string | null;
  description?: string | null;
  /** Another branch that people see first, and that new work starts from. Owners, critical code and workflows are then read from it. */
  default_branch?: string | null;
}; output: {
  /** Never changes, unlike the name. */
  id: string;
  name: string;
  description: string;
  default_branch: string;
  state: RepoState;
  created_by: Author;
  /** Milliseconds since 1970. */
  created_at: number;
  visibility: VisibilityName;
  /** Your own level: `read`, `write` or `manage`. */
  access: LevelName;
  /** Whether anything has been pushed yet. */
  empty: boolean;
  /** The repository this is a copy of, if you can read that. */
  forked_from?: string | null;
  /** Where it is now, if another organization took it over. */
  moved_to?: MovedTo | null;
  /** How it is doing, if you asked for that in a list. Nothing while it is empty. */
  doing?: Doing | null;
} };
  /** One file at a branch, tag or commit, with its text. */
  "code.file": { input: {
  repo: string;
  /** A branch, a tag or a commit. The default branch if left out. */
  at?: string | null;
  /** From the top of the repository, such as `src/main.rs`. The top itself if left out. */
  path?: string;
}; output: {
  /** The commit this is from. Use it to come back to exactly this. */
  commit: Oid;
  path: string;
  what: What;
  /** The same for the same contents, wherever they are. */
  id: Oid;
  /** In bytes. */
  size: number;
  /** What a browser would call it, such as `image/png`. */
  media: string;
  /** Absent if it is not text or too large to show. It can be downloaded either way. */
  text?: string | null;
  /** It is kept with Git LFS, and all this is about its real contents. False if those were never uploaded, so there is only a pointer to them. */
  large?: boolean | null;
} };
  /** Files that someone has locked because changes to them cannot be merged, such as drawings. */
  "code.file_locks": { input: {
  repo: string;
}; output: (FileLock)[] };
  /** The paths of all files under a folder at a branch, tag or commit. */
  "code.files": { input: {
  repo: string;
  /** A branch, a tag or a commit. The default branch if left out. */
  at?: string | null;
  /** From the top of the repository, such as `src/main.rs`. The top itself if left out. */
  path?: string;
}; output: {
  commit: Oid;
  paths: (string)[];
  /** There are more files than this. */
  more: boolean;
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
  repo: string;
  /** A branch, a tag or a commit. The default branch if left out. */
  at?: string | null;
  /** From the top of the repository, such as `src/main.rs`. The top itself if left out. */
  path?: string;
}; output: {
  /** The commit this is from. Use it to come back to exactly this. */
  commit: Oid;
  /** Folders first, then by name. */
  items: (Item)[];
  /** The commits that `changed` names. */
  commits: Record<string, CommitView>;
  /** The path of the file that introduces this folder, if it has one. */
  readme?: string | null;
} };
  /** Makes a copy that you manage, with all branches and tags. A guest, or someone from outside, can push to theirs and delete it. Change it as you like, and propose changes back with a pull request. Its workflows run when you push to it, but not for someone outside the organization. */
  "code.fork": { input: {
  /** What to copy. */
  repo: string;
  /** The name of the copy. The original's name with yours, if left out. */
  name?: string | null;
  /** As open as the original if left out, and never more. */
  visibility?: VisibilityName | null;
}; output: {
  /** Never changes, unlike the name. */
  id: string;
  name: string;
  description: string;
  default_branch: string;
  state: RepoState;
  created_by: Author;
  /** Milliseconds since 1970. */
  created_at: number;
  visibility: VisibilityName;
  /** Your own level: `read`, `write` or `manage`. */
  access: LevelName;
  /** Whether anything has been pushed yet. */
  empty: boolean;
  /** The repository this is a copy of, if you can read that. */
  forked_from?: string | null;
  /** Where it is now, if another organization took it over. */
  moved_to?: MovedTo | null;
  /** How it is doing, if you asked for that in a list. Nothing while it is empty. */
  doing?: Doing | null;
} };
  /** The copies of a repository that you can read. */
  "code.forks": { input: {
  /** Its name or identifier. */
  repo: string;
}; output: (RepoView)[] };
  /** A release with its notes, files, and the pull requests in it. Each pull request has the evidence for its change. */
  "code.get_release": { input: {
  repo: string;
  /** Its tag, or its identifier. */
  release: string;
}; output: {
  id: string;
  repo: string;
  tag: string;
  title: string;
  /** Markdown. */
  notes: string;
  files: (File)[];
  /** Try it before others rely on it. */
  early: boolean;
  /** The commit it is made of. Absent for a draft whose tag does not exist yet. */
  commit?: Oid | null;
  /** The release that it says what changed since. */
  since?: string | null;
  /** The merged pull requests in it, as they were when it was published. */
  pulls: (Included)[];
  made_by: Author;
  /** Milliseconds since 1970. */
  made_at: number;
  /** Absent for a draft, which only those who can write see. */
  published_at?: number | null;
  origin: Origin;
} };
  /** What would happen if a repository became public, visible to the organization, or private. Read this before you change it. */
  "code.if_visibility": { input: {
  repo: string;
  visibility: VisibilityName;
}; output: {
  from: VisibilityName;
  to: VisibilityName;
  /** More people will see everything in it: code and its whole history, pull requests, evidence, check results, and tickets not marked private. What someone has copied cannot be taken back. */
  opens: boolean;
  /** Fewer people will see it. Only those invited, if it becomes private. */
  closes: boolean;
  /** Possible credentials in its history that nobody has allowed. Replace them first. */
  credentials: number;
  /** Copies that stay as open as they are now. */
  forks: number;
  /** How many members and teams are invited, who keep their access. */
  invited: number;
} };
  /** The public keys a member signs commits and connects to Git over SSH with, also those removed since. Everyone in the organization can see them. */
  "code.keys": { input: {
  /** Whose. Yours if left out. */
  member?: string | null;
}; output: (SigningKey)[] };
  /** Tells others that you are changing a file that cannot be merged. Git LFS then keeps them from pushing changes to it. */
  "code.lock_file": { input: {
  repo: string;
  path: string;
}; output: {
  id: string;
  repo: string;
  path: string;
  member: string;
  /** Milliseconds since 1970. */
  at: number;
} };
  /** Where a name is defined and where it is used, for Rust, TypeScript, JavaScript, Python, Go, Java and Lean. Goes by names and not by types, so it lists every definition with that name, the likeliest first. */
  "code.look_up": { input: {
  repo: string;
  /** The name, such as `pay` or `Wallet.pay`. */
  name: string;
  /** The file it was read in, which decides the language and what is nearest. */
  path?: string | null;
}; output: {
  /** Where it is defined, the likeliest first. */
  defined: (Match)[];
  /** Where else it is written in code, in this repository. */
  used: (Match)[];
  /** There are more uses than are listed. */
  more: boolean;
} };
  /** The parts of a repository in plain words: what each does, which others it uses, what should always hold for it, how often it changes, and when a person last looked. Read it before working in a repository you do not know. */
  "code.map": { input: {
  repo: string;
}; output: {
  /** The version of the default branch it is from. Absent until the first one was read. */
  commit?: Oid | null;
  /** The code changed, and this is from before. */
  reading: boolean;
  /** Those that people should look at first, then by folder. */
  parts: (PartView)[];
  /** What should always hold for the whole repository, and not for one part. */
  whole: Claims;
  /** A model can describe parts, because the organization has connected one. */
  has_model: boolean;
  /** How many parts a model is describing now. */
  writing: number;
  /** Why a model could not describe some of them when it was last asked. */
  problem?: string | null;
} };
  /** Brings a mirror in step now, without waiting for the next time. */
  "code.mirror_now": { input: {
  repo: string;
  direction: Direction;
}; output: {
  direction: Direction;
  /** Such as `github.com`. */
  host: string;
  state: MirrorHealth;
  /** Patterns for the branches it is for. All branches and tags if empty. */
  branches: (string)[];
  /** How many branches and tags are in step. */
  known: number;
  /** Milliseconds since 1970, as are the other times. */
  tried_at?: number | null;
  good_at?: number | null;
  set_by: Author;
  /** What went wrong, and what to do. For those who can write. */
  problem?: string | null;
  /** The whole address, for those who manage the repository. */
  url?: string | null;
  user?: string | null;
} };
  /** The other Git hosts a repository is kept in step with, in which direction, and whether that works. */
  "code.mirrors": { input: {
  /** Its name or identifier. */
  repo: string;
}; output: (MirrorView)[] };
  /** Tells the map of a repository that a person read something there. Plumbline does this by itself while you have a file open. It keeps when, and never who. What a program reads is not noted. */
  "code.note_read": { input: {
  repo: string;
  /** The file that was read. */
  path: string;
}; output: {
  /** Whether it was noted: only what a person reads on screen is, because the map says when people looked. */
  by_person: boolean;
} };
  /** Makes a code with which someone in another organization can take a repository over, within 7 days. Once they do, it is theirs: code, branches, releases and rules move, old addresses lead there, and nobody here can change it. Pull requests and tickets stay here, and open pull requests are closed. */
  "code.offer_transfer": { input: {
  repo: string;
  /** SHA-256, in lower-case hexadecimal, of a random secret of at least 32 bytes. You keep the secret. The code to give to the new owner is the name of this organization in addresses, a dot, and the secret. */
  hash: string;
  /** The name of the repository, to confirm that you mean this one. */
  confirm: string;
}; output: {
  by: Author;
  /** Milliseconds since 1970, as is the other. */
  at: number;
  /** When the code stops working. */
  until: number;
} };
  /** Whether a repository can be taken over by another organization right now, and who offered that. For those who manage it. */
  "code.offered_transfer": { input: {
  /** Its name or identifier. */
  repo: string;
}; output: Offered | null };
  /** Who owns which files, as said by .forge/owners or CODEOWNERS on a branch. The last line that covers a file decides. Owners are asked to review changes to it. */
  "code.owners": { input: {
  repo: string;
  /** A branch, a tag or a commit. The default branch if left out. */
  at?: string | null;
}; output: {
  /** The file this comes from. Absent if the repository has none. */
  file?: string | null;
  lines: (Owned)[];
  problems: (Problem)[];
  /** How many files have no owner. */
  unowned: number;
} };
  /** One part of a repository: what it does, the places that show what it uses and what uses it, what should always hold for it, its latest changes, and who last reviewed or approved something there. */
  "code.part": { input: {
  repo: string;
  /** Its folder, as `code.map` gives it. For a file or folder in it, you get the part it is in. Empty for everything that is in no other part. */
  part: string;
}; output: {
  /** Its folder. Empty for everything that is in no other part. */
  path: string;
  /** The package it is, if it is one. */
  package?: string | null;
  files: number;
  /** Absent while nobody said, and its code does not either. */
  does?: Does | null;
  /** The parts it depends on, by their folders. */
  uses: (string)[];
  /** The parts that depend on it. */
  used_by: (string)[];
  /** What should always hold for it. */
  claims: Claims;
  /** How many changes it had in the last 30 days, and when the last one was. */
  changes: number;
  changed_at?: number | null;
  /** The last time that a person read, reviewed or approved something in it. */
  looked?: LastLook | null;
  /** It changes often, and no person looked at it for a week or longer: how many changes nobody has seen. */
  unseen?: number | null;
  commit: Oid;
  /** The code changed, and this is from before. */
  reading: boolean;
  /** Each use, with one place that shows it. */
  uses_at: (UseOfPart)[];
  used_at: (UsedBy)[];
  holds: (HoldsForPart)[];
  /** The latest changes of the last 90 days, at most 20, with what brought each. */
  latest: (ChangeOfPart)[];
  /** The last time that a person read, reviewed and approved something in it. */
  looks: (LastLook)[];
} };
  /** Creates, moves or deletes branches and tags, to commits that are already in the repository. The rules for each branch apply, as with git push. */
  "code.push": { input: {
  repo: string;
  /** At most 1,000. */
  moves: (Move)[];
  /** Make all of the moves or none. Otherwise each one is made or refused by itself. */
  all_or_nothing?: boolean;
  /** New commits that a `git push` just brought. Leave it out. */
  received?: string | null;
}; output: {
  moves: (Moved)[];
} };
  /** The versions of a repository that were released, with notes, files, and the pull requests in each. */
  "code.releases": { input: {
  repo: string;
}; output: {
  /** Drafts come first, for those who can write. Then the newest. */
  items: (Release)[];
} };
  /** Stops recognizing a key, also for connecting to Git. Commits signed with it stay, and say that the key was removed. Administrators can remove anyone's. */
  "code.remove_key": { input: {
  fingerprint: string;
}; output: {
  /** Tells it apart from every other key. */
  fingerprint: string;
  /** Whose it is. Absent for the key Plumbline signs with. */
  member?: string | null;
  /** What its owner calls it. */
  name: string;
  /** The public key itself. */
  key: string;
  /** How signatures refer to it. */
  names: (string)[];
  /** Milliseconds since 1970, as is the other. */
  added_at: number;
  added_by: Author;
  /** Absent while it counts. */
  removed_at?: number | null;
  /** When someone last connected to Git with it, to within an hour. */
  last_used?: number | null;
  /** What connecting with it is limited to: the same as the access token it was added with. */
  caps?: (Caps)[];
  /** Connecting with it ends with the access token it was added with. */
  until?: number | null;
} };
  /** Ends a rule, with a reason. The branches it covered can then change without it. What it said stays on record. Only a person can do this. Anyone else can propose it with `rules.propose`. */
  "code.remove_rule": { input: {
  repo: string;
  id: string;
  /** Why it is not needed any more. */
  reason: string;
}; output: Record<string, never> };
  /** The repositories you can read, by name, and if you ask for it how each is doing. */
  "code.repositories": { input: {
  after?: string | null;
  /** Also say how each is doing: its last change, which checks fail, and how many pull requests are open. */
  doing?: boolean;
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
  /** Never changes, unlike the name. */
  id: string;
  name: string;
  description: string;
  default_branch: string;
  state: RepoState;
  created_by: Author;
  /** Milliseconds since 1970. */
  created_at: number;
  visibility: VisibilityName;
  /** Your own level: `read`, `write` or `manage`. */
  access: LevelName;
  /** Whether anything has been pushed yet. */
  empty: boolean;
  /** The repository this is a copy of, if you can read that. */
  forked_from?: string | null;
  /** Where it is now, if another organization took it over. */
  moved_to?: MovedTo | null;
  /** How it is doing, if you asked for that in a list. Nothing while it is empty. */
  doing?: Doing | null;
} };
  /** Brings a deleted repository back as it was, with everyone's access. */
  "code.restore": { input: {
  /** Its identifier, from `code.deleted`. */
  repo: string;
}; output: {
  /** Never changes, unlike the name. */
  id: string;
  name: string;
  description: string;
  default_branch: string;
  state: RepoState;
  created_by: Author;
  /** Milliseconds since 1970. */
  created_at: number;
  visibility: VisibilityName;
  /** Your own level: `read`, `write` or `manage`. */
  access: LevelName;
  /** Whether anything has been pushed yet. */
  empty: boolean;
  /** The repository this is a copy of, if you can read that. */
  forked_from?: string | null;
  /** Where it is now, if another organization took it over. */
  moved_to?: MovedTo | null;
  /** How it is doing, if you asked for that in a list. Nothing while it is empty. */
  doing?: Doing | null;
} };
  /** Every version of a branch rule, oldest first, with who set it and when. */
  "code.rule_history": { input: {
  repo: string;
  id: string;
}; output: {
  rules: (Rule)[];
  /** What those that only report would have refused so far. */
  trials?: (RuleTrial)[];
} };
  /** What has to be true before branches change: who can push, checks, approvals, evidence, and the merge queue. */
  "code.rules": { input: {
  repo: string;
  /** Only the rules that cover this branch. */
  branch?: string | null;
}; output: {
  rules: (Rule)[];
  /** What those that only report would have refused so far. */
  trials?: (RuleTrial)[];
} };
  /** Searches the default branch of every repository you can read: text, regular expressions, file paths, and definitions by name. */
  "code.search": { input: {
  /** Words that all have to be in a file, `"text with spaces"` or `/a regular expression/`. `symbol:name` finds definitions and `path:name` files. Narrow it down with `repo:`, `path:`, `-path:` and `lang:`. Large and small letters are the same unless you add `case:yes`. */
  query: string;
  /** `next` of the page before. */
  after?: string | null;
}; output: {
  items: (Match)[];
  /** Give it as `after` for more. Absent if everything was looked through. */
  next?: string | null;
  /** Repositories that are not ready to be searched yet, which takes a moment after the first push. */
  waiting: (string)[];
} };
  /** Keys, tokens and passwords that are in the repository's history, with where they came in. The credentials themselves are not shown. Replace each at the service it is for, because everyone who can read the code has it. */
  "code.secrets": { input: {
  repo: string;
}; output: {
  /** Those that need something done come first. */
  items: (SecretView)[];
} };
  /** Keeps a repository in step with one on another Git host. With `from`, the other host decides: its branches cannot be changed or protected here. With `to`, everything the branches contain is sent there. Large files kept with Git LFS stay where they are. */
  "code.set_mirror": { input: {
  repo: string;
  /** `from`: the other host decides, and its branches come here. `to`: what changes here is sent there. */
  direction: Direction;
  /** The address for Git, such as https://github.com/acme/app.git. */
  url: string;
  /** The name to sign in with there. Many hosts take any name with an access token. */
  user?: string | null;
  /** A password or access token for the other host. It is kept sealed and never shown. Left out, the one given before for the same address and name is used. */
  secret?: string | null;
  /** Only these branches, such as main or release/*. All branches and tags if left out. */
  branches?: (string)[];
}; output: {
  direction: Direction;
  /** Such as `github.com`. */
  host: string;
  state: MirrorHealth;
  /** Patterns for the branches it is for. All branches and tags if empty. */
  branches: (string)[];
  /** How many branches and tags are in step. */
  known: number;
  /** Milliseconds since 1970, as are the other times. */
  tried_at?: number | null;
  good_at?: number | null;
  set_by: Author;
  /** What went wrong, and what to do. For those who can write. */
  problem?: string | null;
  /** The whole address, for those who manage the repository. */
  url?: string | null;
  user?: string | null;
} };
  /** Adds a rule for branches, or changes one, with a reason. All rules that cover a branch apply together. Only a person can do this. Anyone else can propose it with `rules.propose`. */
  "code.set_rule": { input: {
  repo: string;
  /** The rule to change. A new one, if left out. */
  id?: string | null;
  rule: BranchRule;
  /** Why it is there, for whoever it stops. */
  reason: string;
}; output: {
  id: string;
  repo: string;
  /** Goes up by one with each change. */
  version: number;
  /** The branches it covers: a name, or a pattern such as `release/*`. */
  pattern: string;
  /** Say what it would have refused, and refuse nothing. */
  report_only?: boolean;
  push?: MayPush;
  /** The merge queue is the only way in. */
  queue?: boolean;
  /** Checks that have to pass on exactly the contents the branch would have. */
  checks?: (string)[];
  /** Checks that another service runs and reports, which have to pass on exactly those contents too. */
  reported?: (OutsideCheck)[];
  evidence?: (EvidenceDemand)[];
  /** How many approvals a pull request needs. */
  approvals?: number;
  /** What it asks for as well when a change touches critical code. */
  critical?: CriticalDemand | null;
  review?: ReviewRules;
  /** Left out: squash where merge commits are not allowed, and a merge commit elsewhere. Where several rules say, the one set last counts. */
  method?: Method | null;
  /** No merge commits. */
  linear?: boolean;
  /** Every commit it gains is signed by a member, or by Plumbline for one. */
  signed?: boolean;
  /** Let a push take commits off the branch. */
  allow_rewrite?: boolean;
  allow_delete?: boolean;
  /** Who may merge without the approvals or evidence, or ahead of others in the queue, giving a reason. Nobody can merge without the checks. */
  bypass?: (Subject)[];
  set_by: Author;
  /** Milliseconds since 1970. */
  set_at: number;
  /** This version ended the rule. */
  removed?: boolean;
} };
  /** Makes a repository public, visible to the organization, or private. Look at code.if_visibility first: what others have copied while it was open stays with them. */
  "code.set_visibility": { input: {
  repo: string;
  visibility: VisibilityName;
  /** The name of the repository, to confirm that you know what this means. */
  confirm: string;
}; output: {
  from: VisibilityName;
  to: VisibilityName;
  /** More people will see everything in it: code and its whole history, pull requests, evidence, check results, and tickets not marked private. What someone has copied cannot be taken back. */
  opens: boolean;
  /** Fewer people will see it. Only those invited, if it becomes private. */
  closes: boolean;
  /** Possible credentials in its history that nobody has allowed. Replace them first. */
  credentials: number;
  /** Copies that stay as open as they are now. */
  forks: number;
  /** How many members and teams are invited, who keep their access. */
  invited: number;
} };
  /** Where to connect for Git over SSH, and the fingerprint of the server's key. Empty if there is only Git over HTTPS. */
  "code.ssh": { input: Record<string, never>; output: SshAddress | null };
  /** Ends a mirror. What was copied stays on both sides. Branches that the other host decided can be changed and protected here from now on. */
  "code.stop_mirror": { input: {
  repo: string;
  direction: Direction;
}; output: (MirrorView)[] };
  /** Brings what is new in the original to a branch of your copy. If the copy has commits of its own there, the two are merged. */
  "code.sync_fork": { input: {
  /** The copy. */
  repo: string;
  /** The default branch if left out. */
  branch?: string | null;
}; output: {
  /** In full, such as `refs/heads/main` or `refs/tags/v1`. */
  name: string;
  /** Where it is now, as far as you know. Absent if it does not exist. The move is refused if it has moved since. */
  from?: Oid | null;
  /** Where it should be. Absent to delete it. */
  to?: Oid | null;
} };
  /** A repository's tags, by name, with what each says and who signed it. */
  "code.tags": { input: {
  repo: string;
  /** Only names that start with this. */
  starting?: string;
  after?: string | null;
}; output: {
  items: (TagView)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Brings a repository here from another organization, with the code that someone who manages it there gave you. You manage it, and only those you invite see it. Its workflows start only once someone accepts them. Look at code.arrivals to see when it is here. */
  "code.take_over": { input: {
  /** As you got it from whoever gives the repository away. */
  code: string;
  /** What it is called here. */
  name: string;
}; output: {
  /** The repository it becomes. */
  repo: string;
  name: string;
  /** The organization it comes from. */
  from: string;
  by: Author;
  /** Milliseconds since 1970. */
  at: number;
  state: ArrivalState;
} };
  /** Lets an archived repository be changed again. */
  "code.unarchive": { input: {
  /** Its name or identifier. */
  repo: string;
}; output: {
  /** Never changes, unlike the name. */
  id: string;
  name: string;
  description: string;
  default_branch: string;
  state: RepoState;
  created_by: Author;
  /** Milliseconds since 1970. */
  created_at: number;
  visibility: VisibilityName;
  /** Your own level: `read`, `write` or `manage`. */
  access: LevelName;
  /** Whether anything has been pushed yet. */
  empty: boolean;
  /** The repository this is a copy of, if you can read that. */
  forked_from?: string | null;
  /** Where it is now, if another organization took it over. */
  moved_to?: MovedTo | null;
  /** How it is doing, if you asked for that in a list. Nothing while it is empty. */
  doing?: Doing | null;
} };
  /** Puts a dismissed vulnerability back among those that need something done. Needs write access. */
  "code.undismiss_vulnerability": { input: {
  repo: string;
  /** Its `id`, from `code.vulnerabilities`. */
  vulnerability: string;
}; output: {
  repo: string;
  /** The first name it was published under, and a code for the package. It stays the same when the version changes. */
  id: string;
  ecosystem: Ecosystem;
  package: string;
  /** Under which it was published, such as its CVE number. */
  names: (string)[];
  summary: string;
  severity: Severity;
  /** When it was published, as in `2026-12-22T09:45:02Z`. */
  published: string;
  uses: (VulnerableUse)[];
  found_at: number;
  /** Since when no vulnerable version is used any more. */
  gone_at?: number | null;
  dismissed?: DismissedAs | null;
} };
  /** Lets others change the file again. */
  "code.unlock_file": { input: {
  repo: string;
  /** The identifier of the lock. */
  lock: string;
  /** Also if someone else locked it. Only for those who manage the repository. */
  force?: boolean;
}; output: {
  id: string;
  repo: string;
  path: string;
  member: string;
  /** Milliseconds since 1970. */
  at: number;
} };
  /** Published vulnerabilities in the versions of packages that the default branch uses, with the version that fixes each. Compared again every hour with what was published since, and whenever the code changes. Needs write access. */
  "code.vulnerabilities": { input: {
  repo: string;
}; output: {
  /** Those that need something done come first, the worst before the others. */
  items: (Vulnerability)[];
  /** How far what is published is known, for each place that packages come from. */
  stands: (Stand)[];
  /** Something changed, and is not compared yet. */
  checking: boolean;
  /** Whether any file names packages. */
  has_packages: boolean;
} };
  /** Has the organization's model say what parts of a repository do, from their code. The organization pays for it. What it writes is marked, and replaces nothing that a person wrote. If you know the code, use code.describe_part and say it yourself. */
  "code.write_descriptions": { input: {
  repo: string;
  /** The folders of the parts to describe, as `code.map` gives them. If left out, those that nobody has described and whose code does not say, and those where what a model wrote is out of date. */
  parts?: (string)[] | null;
}; output: {
  /** The parts that a model describes now. The map shows each as soon as it is there. */
  parts: (string)[];
} };
  /** One component: how to use it, what it asks for and gives back, its text, and which workflows use it. */
  "components.get": { input: {
  component: string;
  /** The newest if left out. */
  version?: number | null;
}; output: {
  component: Component;
  help: string;
  inputs: (WorkflowInput)[];
  /** The names of what a workflow that runs it gets back. */
  outputs: (string)[];
  /** What a workflow that uses it as a step has to allow itself. */
  needs: WorkflowPermissions;
  /** A step that uses it, to put in a workflow. */
  example: string;
  /** A whole workflow with that step, to begin with. */
  start: string;
  text: string;
  newest: number;
  /** The workflows that you can see and that use it, in any version. */
  used_by: (ComponentUser)[];
} };
  /** Steps and workflows that you can use in yours: those that are built in, and those that your organization shares. */
  "components.list": { input: {
  /** Only those with this in their name or description. */
  search?: string | null;
}; output: {
  /** Your organization's first. */
  items: (Component)[];
} };
  /** Says which tools of a connected service agents can use. */
  "connections.allow": { input: {
  connection: string;
  /** All that agents can use from now on, by name. The others are not allowed. */
  tools: (string)[];
}; output: {
  /** Its short name, as in `@sentry.get_issue` and `connection:sentry`. */
  id: string;
  /** Which kind of service it is, such as `sentry`. */
  service: string;
  name: string;
  /** Where it is reached. Nothing for email. */
  address?: string | null;
  tools: (ConnectionTool)[];
  has_key: boolean;
  /** Only those who can read the connection can read what is in the service. Agents may then tell it what all of them can read. If not, a run that read something that is not public can tell it nothing. */
  inside: boolean;
  connected_by: Author;
  at: number;
  /** The last time it sent something, if it ever did. */
  heard_at?: number | null;
  /** The last time an agent used one of its tools. */
  used_at?: number | null;
  /** The last thing that went wrong with it, in words, until it works again. */
  trouble?: string | null;
} };
  /** Connects an outside service with a key of yours, or changes one that is connected. The key is sealed and nobody can read it back. Agents can use the tools you allow, and workflows can start from what happens there. */
  "connections.connect": { input: {
  /** To change one that is connected, its short name. A new one if left out. */
  connection?: string | null;
  /** Which service, such as `github`, from `connections.services`. `mcp` for any MCP server. */
  service?: string | null;
  /** For a new one: its short name in tools and workflows, such as `sentry`. The service's if left out. Cannot be changed. */
  id?: string | null;
  name?: string | null;
  /** Where it is reached, if not where everyone reaches it. */
  address?: string | null;
  /** What lets agents in there. Leave out to keep the one there is. */
  key?: string | null;
  /** What the service signs with when it says that something happened. Either the service made it, or you make one, of at least 16 random characters, and give it to the service too. */
  secret?: string | null;
  /** Only for those you give access. Everyone in the organization can use it if left out. */
  private?: boolean | null;
  /** Whether only those who can use this connection can read what is in the service. */
  inside?: boolean | null;
  /** Which tools agents can use. Those that only read, if left out for a new one. */
  tools?: (string)[] | null;
}; output: {
  /** Its short name, as in `@sentry.get_issue` and `connection:sentry`. */
  id: string;
  /** Which kind of service it is, such as `sentry`. */
  service: string;
  name: string;
  /** Where it is reached. Nothing for email. */
  address?: string | null;
  tools: (ConnectionTool)[];
  has_key: boolean;
  /** Only those who can read the connection can read what is in the service. Agents may then tell it what all of them can read. If not, a run that read something that is not public can tell it nothing. */
  inside: boolean;
  connected_by: Author;
  at: number;
  /** The last time it sent something, if it ever did. */
  heard_at?: number | null;
  /** The last time an agent used one of its tools. */
  used_at?: number | null;
  /** The last thing that went wrong with it, in words, until it works again. */
  trouble?: string | null;
} };
  /** Removes a connection with its key. Agents can no longer use its tools, and it starts no more workflows. */
  "connections.disconnect": { input: {
  connection: string;
}; output: {
  /** Its short name, as in `@sentry.get_issue` and `connection:sentry`. */
  id: string;
  /** Which kind of service it is, such as `sentry`. */
  service: string;
  name: string;
  /** Where it is reached. Nothing for email. */
  address?: string | null;
  tools: (ConnectionTool)[];
  has_key: boolean;
  /** Only those who can read the connection can read what is in the service. Agents may then tell it what all of them can read. If not, a run that read something that is not public can tell it nothing. */
  inside: boolean;
  connected_by: Author;
  at: number;
  /** The last time it sent something, if it ever did. */
  heard_at?: number | null;
  /** The last time an agent used one of its tools. */
  used_at?: number | null;
  /** The last thing that went wrong with it, in words, until it works again. */
  trouble?: string | null;
} };
  /** Asks a connected MCP server which tools it has now. New tools, and those it describes differently, have to be allowed before agents can use them. */
  "connections.find_tools": { input: {
  connection: string;
}; output: {
  /** Its short name, as in `@sentry.get_issue` and `connection:sentry`. */
  id: string;
  /** Which kind of service it is, such as `sentry`. */
  service: string;
  name: string;
  /** Where it is reached. Nothing for email. */
  address?: string | null;
  tools: (ConnectionTool)[];
  has_key: boolean;
  /** Only those who can read the connection can read what is in the service. Agents may then tell it what all of them can read. If not, a run that read something that is not public can tell it nothing. */
  inside: boolean;
  connected_by: Author;
  at: number;
  /** The last time it sent something, if it ever did. */
  heard_at?: number | null;
  /** The last time an agent used one of its tools. */
  used_at?: number | null;
  /** The last thing that went wrong with it, in words, until it works again. */
  trouble?: string | null;
} };
  /** One connected service: its tools, which of them agents can use, and how it starts workflows. */
  "connections.get": { input: {
  connection: string;
}; output: {
  connection: Connection;
  can_manage: boolean;
  /** The end of the address to which it sends what happens, after your organization's own. */
  hook?: string | null;
  setup?: string | null;
  gives_secret: boolean;
  /** Whether it has a secret, without which nothing it sends is accepted. */
  listens: boolean;
  examples: (string)[];
} };
  /** The outside services that are connected and that you can use, with the tools each gives agents. Never their keys. */
  "connections.list": { input: Record<string, never>; output: {
  items: (Connection)[];
} };
  /** For connected services: says that something happened there, which can start workflows. It is let in by its signature and needs no account. */
  "connections.receive": { input: {
  connection: string;
  /** The request's headers, with names in lower case. */
  headers: Record<string, string>;
  /** The request's body, exactly as it was signed. */
  body: string;
}; output: {
  received: boolean;
  /** What Slack wants to have back, to see that the address is ours. */
  challenge?: string | null;
} };
  /** The outside services that can be connected, what each needs, and which tools agents then have. */
  "connections.services": { input: Record<string, never>; output: {
  items: (OutsideService)[];
} };
  /** One cycle of a team, and how much is planned and finished in it. Use tickets.list with the cycle in the filter for its tickets. */
  "cycles.get": { input: {
  cycle: string;
}; output: {
  /** Such as `core-12`. */
  id: string;
  team: string;
  number: number;
  /** The first day, `YYYY-MM-DD`. */
  start: string;
  /** The last day. */
  end: string;
  /** How much fits, in estimates, or in tickets where they have none. */
  capacity?: number | null;
  ended?: Ended | null;
  is_current: boolean;
  /** Tickets in it, without cancelled ones and duplicates. */
  tickets: number;
  finished: number;
  /** The work in it, in estimates, where a ticket without one counts as 1. */
  planned: number;
  finished_work: number;
} };
  /** The cycles of a team, latest first: the ones to come, the current one, and those before it, with how much is planned and finished in each. */
  "cycles.list": { input: {
  team: string;
}; output: (CycleStanding)[] };
  /** Chooses an option of an open decision. Only the first answer counts, and it cannot be changed. */
  "decisions.answer": { input: {
  decision: string;
  /** Counted from 0. */
  option: number;
  /** Why, for whoever reads it later. */
  comment?: string;
}; output: {
  id: string;
  question: string;
  options: (PollChoice)[];
  /** The option that whoever asks would take, counted from 0. */
  recommended?: number | null;
  /** Who should answer. With nobody named, anyone with write access. */
  ask: (string)[];
  /** Whom it waits on although anyone who can write may answer. */
  told?: (string)[];
  /** Only a person can answer it, with their own sign-in. */
  needs_person: boolean;
  deadline?: number | null;
  on_silence: Silence;
  asked_by: Author;
  asked_at: number;
  conversation: string;
  message: string;
  place: Scope;
  /** What the answer affects: a ticket, a pull request, a run. */
  about: (string)[];
  /** The run and step that wait for it. */
  run?: string | null;
  step?: string | null;
  /** An earlier decision that this one replaces. */
  instead_of?: string | null;
  /** A person asked again what was settled before, so only a person settles it now. */
  asked_again?: boolean;
  /** What the options would do, for those that say so. */
  would?: (DecisionWould)[];
  /** It was settled by a standing answer, and nobody was asked. */
  settled?: DecisionSettled | null;
  state: Outcome;
  /** The option that was chosen, or taken when nobody answered. */
  chosen?: number | null;
  closed_by?: Author | null;
  closed_at?: number | null;
  comment?: string;
} };
  /** Gives one answer to the same question from several. They have to ask the same, with the same options, in the same place, and about the same kind of thing. A question that approves something is always answered by itself. */
  "decisions.answer_together": { input: {
  /** 1 to 100 open decisions. Leave out any that should have another answer. */
  decisions: (string)[];
  /** Counted from 0. */
  option: number;
  /** Why, for whoever reads it later. */
  comment?: string;
}; output: {
  answered: (Decision)[];
  /** Those that were over already, so this answer does not count for them. */
  over: (Decision)[];
} };
  /** Asks a question with options where people talk. Say what happens for each option, which you recommend, and what happens if nobody answers in time. */
  "decisions.ask": { input: {
  /** Where to ask: `channel:…`, `thread:…`, or the object it is about, such as `ticket:k3f9`. */
  conversation: string;
  question: string;
  /** 2 to 9 options. */
  options: (PollChoice)[];
  /** The option you would take, counted from 0. */
  recommended?: number | null;
  /** Members who should answer. With nobody named, anyone with write access can. */
  ask?: (string)[];
  /** Only a person can answer, with their own sign-in. */
  needs_person?: boolean;
  /** Milliseconds since 1970. */
  deadline?: number | null;
  /** What happens when nobody answers in time. */
  on_silence?: Silence;
  /** What the answer affects, such as `ticket:k3f9`. */
  about?: (string)[];
  /** An earlier decision that this one replaces. */
  instead_of?: string | null;
  /** Ask in reply to this message, which then links to the decision. */
  from_message?: string | null;
}; output: {
  id: string;
  question: string;
  options: (PollChoice)[];
  /** The option that whoever asks would take, counted from 0. */
  recommended?: number | null;
  /** Who should answer. With nobody named, anyone with write access. */
  ask: (string)[];
  /** Whom it waits on although anyone who can write may answer. */
  told?: (string)[];
  /** Only a person can answer it, with their own sign-in. */
  needs_person: boolean;
  deadline?: number | null;
  on_silence: Silence;
  asked_by: Author;
  asked_at: number;
  conversation: string;
  message: string;
  place: Scope;
  /** What the answer affects: a ticket, a pull request, a run. */
  about: (string)[];
  /** The run and step that wait for it. */
  run?: string | null;
  step?: string | null;
  /** An earlier decision that this one replaces. */
  instead_of?: string | null;
  /** A person asked again what was settled before, so only a person settles it now. */
  asked_again?: boolean;
  /** What the options would do, for those that say so. */
  would?: (DecisionWould)[];
  /** It was settled by a standing answer, and nobody was asked. */
  settled?: DecisionSettled | null;
  state: Outcome;
  /** The option that was chosen, or taken when nobody answered. */
  chosen?: number | null;
  closed_by?: Author | null;
  closed_at?: number | null;
  comment?: string;
} };
  /** Asks people again from now on, also in runs that it already let go on: what they have not done yet, they ask again. What was done stays. */
  "decisions.end_standing": { input: {
  id: string;
  reason: string;
}; output: {
  id: string;
  /** Goes up by one with each change. */
  version: number;
  /** The kind of action, such as `tickets.cancel`. */
  operation: string;
  /** All that is touched has to be in one of these places. */
  places: (Scope)[];
  /** The most things that one run may change or make under it, with its helpers and the runs it starts. */
  most: number;
  /** Milliseconds since 1970. */
  until: number;
  /** The person whose answer it is. It ends when they could no longer give it themselves. */
  set_by: string;
  set_at: number;
  removed?: boolean;
} };
  /** A decision, its options, and how it ended. */
  "decisions.get": { input: {
  decision: string;
}; output: {
  decision: Decision;
  /** Whether you can answer it now. */
  can_answer: boolean;
  asked_by: Writer;
  closed_by?: Writer | null;
  /** Whose standing answer settled it, if one did. */
  settled_by?: Writer | null;
  /** You have answered this kind of question the same way several times. This would settle it from now on. Set it with `decisions.set_standing`, with these limits or your own. */
  offer?: StandingOffer | null;
} };
  /** Decisions you can see, newest first: those still open, those waiting on you, or those about an object. */
  "decisions.list": { input: {
  /** Only those that name you. */
  mine?: boolean;
  /** Only those that affect this object, such as `ticket:k3f9`, open or not. */
  about?: string | null;
  /** Only those that this standing answer settled. */
  standing?: string | null;
  /** Those that are over, instead of those still open. */
  closed?: boolean;
  /** Only those with all of these words in the question, an option or the comment. */
  text?: string | null;
  after?: string | null;
}; output: {
  items: (DecisionOut)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Says yes in advance to a kind of question, within limits: which action, where, how much, and until when. Questions that would do exactly that are then settled without asking anyone, each one is recorded, and the run that asked is held to the limits. Changing one ends what it let runs do so far. An agent that works from outside has no run to hold, so its questions go to a person. */
  "decisions.set_standing": { input: {
  /** The one to change. A new one, if left out. */
  id?: string | null;
  /** The kind of action that is agreed to, such as `tickets.cancel`. */
  operation: string;
  /** Where: the organization, teams or repositories, such as `team:core`. You have to manage them. */
  places: (Scope)[];
  /** The most things that one run may change or make under it, with its helpers and the runs it starts. */
  most: number;
  /** Until when, in milliseconds since 1970. At most a year from now. */
  until: number;
  /** Why, for whoever wonders later that nobody was asked. */
  reason: string;
}; output: {
  id: string;
  /** Goes up by one with each change. */
  version: number;
  /** The kind of action, such as `tickets.cancel`. */
  operation: string;
  /** All that is touched has to be in one of these places. */
  places: (Scope)[];
  /** The most things that one run may change or make under it, with its helpers and the runs it starts. */
  most: number;
  /** Milliseconds since 1970. */
  until: number;
  /** The person whose answer it is. It ends when they could no longer give it themselves. */
  set_by: string;
  set_at: number;
  removed?: boolean;
} };
  /** The questions that people have settled in advance, where you can see them: which action, where, how much, until when, whose answer it is and how often it was used. To see the questions that one settled, use decisions.list. */
  "decisions.standing": { input: Record<string, never>; output: (StandingOut)[] };
  /** Closes a decision you asked for that is no longer needed. */
  "decisions.withdraw": { input: {
  decision: string;
}; output: {
  id: string;
  question: string;
  options: (PollChoice)[];
  /** The option that whoever asks would take, counted from 0. */
  recommended?: number | null;
  /** Who should answer. With nobody named, anyone with write access. */
  ask: (string)[];
  /** Whom it waits on although anyone who can write may answer. */
  told?: (string)[];
  /** Only a person can answer it, with their own sign-in. */
  needs_person: boolean;
  deadline?: number | null;
  on_silence: Silence;
  asked_by: Author;
  asked_at: number;
  conversation: string;
  message: string;
  place: Scope;
  /** What the answer affects: a ticket, a pull request, a run. */
  about: (string)[];
  /** The run and step that wait for it. */
  run?: string | null;
  step?: string | null;
  /** An earlier decision that this one replaces. */
  instead_of?: string | null;
  /** A person asked again what was settled before, so only a person settles it now. */
  asked_again?: boolean;
  /** What the options would do, for those that say so. */
  would?: (DecisionWould)[];
  /** It was settled by a standing answer, and nobody was asked. */
  settled?: DecisionSettled | null;
  state: Outcome;
  /** The option that was chosen, or taken when nobody answered. */
  chosen?: number | null;
  closed_by?: Author | null;
  closed_at?: number | null;
  comment?: string;
} };
  /** Approves or refuses exactly this deployment: its version, its target, and the parts it goes out in. */
  "deployments.approve": { input: {
  deployment: string;
  /** The commit you looked at. Refused if the deployment is of another one. */
  commit: string;
  approve: boolean;
  why?: string;
}; output: {
  id: string;
  place: Scope;
  target: string;
  state: DeploymentState;
  /** In words, what it waits for or why it ended. */
  note?: string;
  /** Why it went back, or did not finish. */
  reason?: string;
  /** The run and the step that asked for it. */
  run: string;
  at: number;
  step: string;
  workflow: string;
  version: number;
  name: string;
  contents: RepoContents;
  /** The person or agent behind it. */
  asked_by: Author;
  /** The parts it goes out in, in percent. */
  parts: (number)[];
  /** How many of them are out and healthy. */
  done: number;
  /** What it does next, unless something is being done. */
  next: DeploymentPhase;
  /** Not before then. */
  not_before?: number | null;
  /** The run that carries out the current part. */
  doing?: string | null;
  /** Every run that it started, in order. */
  runs?: (DeploymentRun)[];
  urgent: boolean;
  approvals?: (DeploymentApproval)[];
  /** What was live when this one began, and what it can go back to. */
  previous?: string | null;
  created_at: number;
  created_seq: number;
  began_at?: number | null;
  live_at?: number | null;
  ended_at?: number | null;
  /** Since when it is paused because something failed. Absent when it goes on. */
  failed_at?: number | null;
  /** What the steps before it gave, for its commands. Going back to it needs the same again. */
  given: unknown;
} };
  /** One deployment: what it changes, how far it is, who approved it, and what it would go back to. */
  "deployments.get": { input: {
  deployment: string;
}; output: {
  deployment: Deployment;
  /** What it would go back to. */
  previous?: Deployment | null;
  /** The commits that it brings, newest first, since the version that was live before. Empty for those who cannot read the code. */
  commits: (string)[];
  /** The pull requests those commits came from, and the tickets that they closed (CI-13). */
  brings: (DeploymentPull)[];
  /** Commits of the live version that it does not have, so that it would undo them. */
  undoes: (string)[];
  approvals_needed: number;
  can_approve: boolean;
} };
  /** The deployments to a target, newest first. */
  "deployments.list": { input: {
  place: Scope;
  target: string;
  after?: string | null;
}; output: {
  items: (Deployment)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Stops a deployment from going further. The part that has begun is finished. */
  "deployments.pause": { input: {
  deployment: string;
  why: string;
}; output: {
  id: string;
  place: Scope;
  target: string;
  state: DeploymentState;
  /** In words, what it waits for or why it ended. */
  note?: string;
  /** Why it went back, or did not finish. */
  reason?: string;
  /** The run and the step that asked for it. */
  run: string;
  at: number;
  step: string;
  workflow: string;
  version: number;
  name: string;
  contents: RepoContents;
  /** The person or agent behind it. */
  asked_by: Author;
  /** The parts it goes out in, in percent. */
  parts: (number)[];
  /** How many of them are out and healthy. */
  done: number;
  /** What it does next, unless something is being done. */
  next: DeploymentPhase;
  /** Not before then. */
  not_before?: number | null;
  /** The run that carries out the current part. */
  doing?: string | null;
  /** Every run that it started, in order. */
  runs?: (DeploymentRun)[];
  urgent: boolean;
  approvals?: (DeploymentApproval)[];
  /** What was live when this one began, and what it can go back to. */
  previous?: string | null;
  created_at: number;
  created_seq: number;
  began_at?: number | null;
  live_at?: number | null;
  ended_at?: number | null;
  /** Since when it is paused because something failed. Absent when it goes on. */
  failed_at?: number | null;
  /** What the steps before it gave, for its commands. Going back to it needs the same again. */
  given: unknown;
} };
  /** Goes on to everyone now, without the parts and the waiting between. */
  "deployments.promote": { input: {
  deployment: string;
}; output: {
  id: string;
  place: Scope;
  target: string;
  state: DeploymentState;
  /** In words, what it waits for or why it ended. */
  note?: string;
  /** Why it went back, or did not finish. */
  reason?: string;
  /** The run and the step that asked for it. */
  run: string;
  at: number;
  step: string;
  workflow: string;
  version: number;
  name: string;
  contents: RepoContents;
  /** The person or agent behind it. */
  asked_by: Author;
  /** The parts it goes out in, in percent. */
  parts: (number)[];
  /** How many of them are out and healthy. */
  done: number;
  /** What it does next, unless something is being done. */
  next: DeploymentPhase;
  /** Not before then. */
  not_before?: number | null;
  /** The run that carries out the current part. */
  doing?: string | null;
  /** Every run that it started, in order. */
  runs?: (DeploymentRun)[];
  urgent: boolean;
  approvals?: (DeploymentApproval)[];
  /** What was live when this one began, and what it can go back to. */
  previous?: string | null;
  created_at: number;
  created_seq: number;
  began_at?: number | null;
  live_at?: number | null;
  ended_at?: number | null;
  /** Since when it is paused because something failed. Absent when it goes on. */
  failed_at?: number | null;
  /** What the steps before it gave, for its commands. Going back to it needs the same again. */
  given: unknown;
} };
  /** Puts an urgent deployment ahead of the others that wait. One that waits for approval steps back in line. */
  "deployments.put_first": { input: {
  deployment: string;
  why: string;
}; output: {
  id: string;
  place: Scope;
  target: string;
  state: DeploymentState;
  /** In words, what it waits for or why it ended. */
  note?: string;
  /** Why it went back, or did not finish. */
  reason?: string;
  /** The run and the step that asked for it. */
  run: string;
  at: number;
  step: string;
  workflow: string;
  version: number;
  name: string;
  contents: RepoContents;
  /** The person or agent behind it. */
  asked_by: Author;
  /** The parts it goes out in, in percent. */
  parts: (number)[];
  /** How many of them are out and healthy. */
  done: number;
  /** What it does next, unless something is being done. */
  next: DeploymentPhase;
  /** Not before then. */
  not_before?: number | null;
  /** The run that carries out the current part. */
  doing?: string | null;
  /** Every run that it started, in order. */
  runs?: (DeploymentRun)[];
  urgent: boolean;
  approvals?: (DeploymentApproval)[];
  /** What was live when this one began, and what it can go back to. */
  previous?: string | null;
  created_at: number;
  created_seq: number;
  began_at?: number | null;
  live_at?: number | null;
  ended_at?: number | null;
  /** Since when it is paused because something failed. Absent when it goes on. */
  failed_at?: number | null;
  /** What the steps before it gave, for its commands. Going back to it needs the same again. */
  given: unknown;
} };
  /** Tells a deployment that is on its way or live whether it is healthy, for services that watch it. If it is not, it is paused or rolled back, as its workflow says. */
  "deployments.report": { input: {
  deployment: string;
  healthy: boolean;
  /** What is wrong. */
  note?: string;
}; output: {
  id: string;
  place: Scope;
  target: string;
  state: DeploymentState;
  /** In words, what it waits for or why it ended. */
  note?: string;
  /** Why it went back, or did not finish. */
  reason?: string;
  /** The run and the step that asked for it. */
  run: string;
  at: number;
  step: string;
  workflow: string;
  version: number;
  name: string;
  contents: RepoContents;
  /** The person or agent behind it. */
  asked_by: Author;
  /** The parts it goes out in, in percent. */
  parts: (number)[];
  /** How many of them are out and healthy. */
  done: number;
  /** What it does next, unless something is being done. */
  next: DeploymentPhase;
  /** Not before then. */
  not_before?: number | null;
  /** The run that carries out the current part. */
  doing?: string | null;
  /** Every run that it started, in order. */
  runs?: (DeploymentRun)[];
  urgent: boolean;
  approvals?: (DeploymentApproval)[];
  /** What was live when this one began, and what it can go back to. */
  previous?: string | null;
  created_at: number;
  created_seq: number;
  began_at?: number | null;
  live_at?: number | null;
  ended_at?: number | null;
  /** Since when it is paused because something failed. Absent when it goes on. */
  failed_at?: number | null;
  /** What the steps before it gave, for its commands. Going back to it needs the same again. */
  given: unknown;
} };
  /** Lets a paused deployment go on. If it was paused because something failed, that is tried again. */
  "deployments.resume": { input: {
  deployment: string;
}; output: {
  id: string;
  place: Scope;
  target: string;
  state: DeploymentState;
  /** In words, what it waits for or why it ended. */
  note?: string;
  /** Why it went back, or did not finish. */
  reason?: string;
  /** The run and the step that asked for it. */
  run: string;
  at: number;
  step: string;
  workflow: string;
  version: number;
  name: string;
  contents: RepoContents;
  /** The person or agent behind it. */
  asked_by: Author;
  /** The parts it goes out in, in percent. */
  parts: (number)[];
  /** How many of them are out and healthy. */
  done: number;
  /** What it does next, unless something is being done. */
  next: DeploymentPhase;
  /** Not before then. */
  not_before?: number | null;
  /** The run that carries out the current part. */
  doing?: string | null;
  /** Every run that it started, in order. */
  runs?: (DeploymentRun)[];
  urgent: boolean;
  approvals?: (DeploymentApproval)[];
  /** What was live when this one began, and what it can go back to. */
  previous?: string | null;
  created_at: number;
  created_seq: number;
  began_at?: number | null;
  live_at?: number | null;
  ended_at?: number | null;
  /** Since when it is paused because something failed. Absent when it goes on. */
  failed_at?: number | null;
  /** What the steps before it gave, for its commands. Going back to it needs the same again. */
  given: unknown;
} };
  /** Restores the version that was live before this deployment. */
  "deployments.roll_back": { input: {
  deployment: string;
  why: string;
}; output: {
  id: string;
  place: Scope;
  target: string;
  state: DeploymentState;
  /** In words, what it waits for or why it ended. */
  note?: string;
  /** Why it went back, or did not finish. */
  reason?: string;
  /** The run and the step that asked for it. */
  run: string;
  at: number;
  step: string;
  workflow: string;
  version: number;
  name: string;
  contents: RepoContents;
  /** The person or agent behind it. */
  asked_by: Author;
  /** The parts it goes out in, in percent. */
  parts: (number)[];
  /** How many of them are out and healthy. */
  done: number;
  /** What it does next, unless something is being done. */
  next: DeploymentPhase;
  /** Not before then. */
  not_before?: number | null;
  /** The run that carries out the current part. */
  doing?: string | null;
  /** Every run that it started, in order. */
  runs?: (DeploymentRun)[];
  urgent: boolean;
  approvals?: (DeploymentApproval)[];
  /** What was live when this one began, and what it can go back to. */
  previous?: string | null;
  created_at: number;
  created_seq: number;
  began_at?: number | null;
  live_at?: number | null;
  ended_at?: number | null;
  /** Since when it is paused because something failed. Absent when it goes on. */
  failed_at?: number | null;
  /** What the steps before it gave, for its commands. Going back to it needs the same again. */
  given: unknown;
} };
  /** Takes a deployment that has not begun out of the line. */
  "deployments.withdraw": { input: {
  deployment: string;
}; output: {
  id: string;
  place: Scope;
  target: string;
  state: DeploymentState;
  /** In words, what it waits for or why it ended. */
  note?: string;
  /** Why it went back, or did not finish. */
  reason?: string;
  /** The run and the step that asked for it. */
  run: string;
  at: number;
  step: string;
  workflow: string;
  version: number;
  name: string;
  contents: RepoContents;
  /** The person or agent behind it. */
  asked_by: Author;
  /** The parts it goes out in, in percent. */
  parts: (number)[];
  /** How many of them are out and healthy. */
  done: number;
  /** What it does next, unless something is being done. */
  next: DeploymentPhase;
  /** Not before then. */
  not_before?: number | null;
  /** The run that carries out the current part. */
  doing?: string | null;
  /** Every run that it started, in order. */
  runs?: (DeploymentRun)[];
  urgent: boolean;
  approvals?: (DeploymentApproval)[];
  /** What was live when this one began, and what it can go back to. */
  previous?: string | null;
  created_at: number;
  created_seq: number;
  began_at?: number | null;
  live_at?: number | null;
  ended_at?: number | null;
  /** Since when it is paused because something failed. Absent when it goes on. */
  failed_at?: number | null;
  /** What the steps before it gave, for its commands. Going back to it needs the same again. */
  given: unknown;
} };
  /** Makes it happen, for everything that you may change yourself. The rest waits for someone who may. Agents at work are told, and go on, stop or start over as agreed. Refused if anything is not as you were shown, and says what. */
  "directions.agree": { input: {
  direction: string;
  /** What you were shown, as `directions.get` gave it. */
  seen: DirectionSeen;
}; output: {
  direction: ChangeOfDirection;
  /** What the project is called, and what its goal is now. */
  project: string;
  goal_now: string;
  tickets: (TicketAffected)[];
  /** Other tickets it is about, which the reader cannot see and which are not private. */
  hidden: number;
  /** The reader can alter what is to happen. */
  can_edit: boolean;
  /** The reader may change the goal itself. */
  may_change_goal: boolean;
  /** The reader may create the new tickets. */
  may_create: boolean;
  /** How many parts would happen if the reader agreed now. The goal and the new tickets count as one each. */
  yours: number;
  /** How many would wait for someone else. */
  others: number;
  /** Send this back to agree to exactly what is here. */
  seen: DirectionSeen;
  /** Its words came from outside, and nobody here has accepted them. */
  untrusted: boolean;
} };
  /** Changes what would happen before anyone agrees: the goal, the reason, what becomes of each ticket and of the work on it, and which tickets are created. */
  "directions.alter": { input: {
  direction: string;
  goal?: string | null;
  why?: string | null;
  /** What happens to these tickets. The others stay as they are here. */
  tickets?: (TicketChoice)[];
  /** All of the tickets to create. */
  new?: (NewTicket)[] | null;
}; output: {
  direction: ChangeOfDirection;
  /** What the project is called, and what its goal is now. */
  project: string;
  goal_now: string;
  tickets: (TicketAffected)[];
  /** Other tickets it is about, which the reader cannot see and which are not private. */
  hidden: number;
  /** The reader can alter what is to happen. */
  can_edit: boolean;
  /** The reader may change the goal itself. */
  may_change_goal: boolean;
  /** The reader may create the new tickets. */
  may_create: boolean;
  /** How many parts would happen if the reader agreed now. The goal and the new tickets count as one each. */
  yours: number;
  /** How many would wait for someone else. */
  others: number;
  /** Send this back to agree to exactly what is here. */
  seen: DirectionSeen;
  /** Its words came from outside, and nobody here has accepted them. */
  untrusted: boolean;
} };
  /** Gives up what has not happened yet. What someone agreed to before stays as it is. */
  "directions.drop": { input: {
  direction: string;
}; output: {
  id: string;
  project: string;
  kind: DirectionKind;
  /** What the goal becomes. Empty unless it becomes another. */
  goal: string;
  /** In the words of whoever wants it. Those who work on it are told. */
  why: string;
  state: DirectionState;
  by: Author;
  at: number;
  seq: number;
  /** The log position at which someone last altered what is to happen. */
  edited: number;
  /** Tickets to create. */
  new: (NewTicket)[];
  /** The tickets that were created. */
  made: (string)[];
  goal_done?: DirectionAgreedBy | null;
  new_done?: DirectionAgreedBy | null;
  /** The log position at which someone first agreed. Tickets from after that are not part of it. */
  begun?: number | null;
  origin: Origin;
} };
  /** What a change of direction does to each ticket, with who holds it, the runs and pull requests about it, and what was spent on each. Says what you may do yourself and what waits for someone else. */
  "directions.get": { input: {
  direction: string;
}; output: {
  direction: ChangeOfDirection;
  /** What the project is called, and what its goal is now. */
  project: string;
  goal_now: string;
  tickets: (TicketAffected)[];
  /** Other tickets it is about, which the reader cannot see and which are not private. */
  hidden: number;
  /** The reader can alter what is to happen. */
  can_edit: boolean;
  /** The reader may change the goal itself. */
  may_change_goal: boolean;
  /** The reader may create the new tickets. */
  may_create: boolean;
  /** How many parts would happen if the reader agreed now. The goal and the new tickets count as one each. */
  yours: number;
  /** How many would wait for someone else. */
  others: number;
  /** Send this back to agree to exactly what is here. */
  seen: DirectionSeen;
  /** Its words came from outside, and nobody here has accepted them. */
  untrusted: boolean;
} };
  /** What was wanted of a project over time: each version of its goal, who changed it and why, and the changes of direction that wait for someone to agree. */
  "directions.list": { input: {
  project: string;
}; output: {
  /** Those that wait for someone to agree, the latest first. */
  open: (DirectionOut)[];
  /** What the goal was over time, the latest first, with who changed it and why. */
  goals: (GoalVersion)[];
  /** Changes of direction that are over, the latest first. */
  earlier: (ChangeOfDirection)[];
} };
  /** Says that a project's goal should become another, that work on it should stop, or that it should be taken up again. Shows what that means for each ticket, run and pull request. Nothing changes until a person agrees with `directions.agree`. */
  "directions.propose": { input: {
  project: string;
  kind: DirectionKind;
  /** What the goal becomes, for the kind `new_goal`. */
  goal?: string;
  /** Why, in your own words. Everyone who works on it is told. */
  why: string;
  /** What happens to tickets, where that is not what would happen anyway. */
  tickets?: (TicketChoice)[];
  /** Tickets to create for it. */
  new?: (NewTicket)[];
}; output: {
  direction: ChangeOfDirection;
  /** What the project is called, and what its goal is now. */
  project: string;
  goal_now: string;
  tickets: (TicketAffected)[];
  /** Other tickets it is about, which the reader cannot see and which are not private. */
  hidden: number;
  /** The reader can alter what is to happen. */
  can_edit: boolean;
  /** The reader may change the goal itself. */
  may_change_goal: boolean;
  /** The reader may create the new tickets. */
  may_create: boolean;
  /** How many parts would happen if the reader agreed now. The goal and the new tickets count as one each. */
  yours: number;
  /** How many would wait for someone else. */
  others: number;
  /** Send this back to agree to exactly what is here. */
  seen: DirectionSeen;
  /** Its words came from outside, and nobody here has accepted them. */
  untrusted: boolean;
} };
  /** Every page of the documentation: a guide and a reference for each area, and guides to getting connected. */
  "docs.list": { input: Record<string, never>; output: {
  pages: (DocPage)[];
} };
  /** One page of the documentation, as Markdown. The names are in the list of pages. */
  "docs.read": { input: {
  /** Such as `guide/tickets` or `reference/tickets`. */
  page: string;
}; output: {
  page: string;
  title: string;
  /** In Markdown. */
  text: string;
} };
  /** Finds the sections of the documentation that contain all the given words. */
  "docs.search": { input: {
  /** One or more words. A section has to contain all of them. */
  words: string;
}; output: {
  /** 30 at most, guides first. */
  hits: (DocHit)[];
  /** How many more there are. Use more words to see fewer. */
  more: number;
} };
  /** Takes a document out of the lists, or brings it back. Nobody can write in it meanwhile, and links to it still work. */
  "documents.archive": { input: {
  document: string;
  /** `false` brings it back. */
  archived: boolean;
}; output: Record<string, never> };
  /** Comments on a passage of a document, or on all of it if you give no passage. Everyone who can read the document can comment. */
  "documents.comment": { input: {
  document: string;
  /** The passage exactly as it is in the text. Leave the rest out if you give this. */
  quote?: string | null;
  /** The version of the text that `from` and `to` are counted in. */
  version?: number | null;
  /** In characters from the start. */
  from?: number | null;
  to?: number | null;
  text: string;
}; output: {
  id: string;
  document: string;
  place: Scope;
  /** The words it was made on, as they were then. Nothing if it is on the whole document. */
  quote?: string | null;
  by: Author;
  at: number;
  text: string;
  replies: (DocReply)[];
  resolved?: Settled | null;
  origin: Origin;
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
  title: string;
  /** The team it belongs to. Leave it out if you give a project. */
  team?: string | null;
  project?: string | null;
  /** Markdown. */
  text?: string;
}; output: {
  id: string;
  /** The team or project it belongs to, such as `team:core`. Its readers can read it. */
  place: Scope;
  title: string;
  /** Markdown. A reference such as `#k3f9a`, `pull:12` or `@name` is shown as a link with its current title and state. */
  text: string;
  /** How many edits its text has had. */
  version: number;
  marks: (Marked)[];
  created_by: Author;
  created_at: number;
  changed_by: Author;
  changed_at: number;
  /** Since when it is put away. */
  archived_at?: number | null;
  origin: Origin;
} };
  /** Changes the title, or replaces passages you quote. Works while others write in it: only what you quote is changed, and comments stay on their words. */
  "documents.edit": { input: {
  document?: string;
  title?: string | null;
  /** Carried out one after another. */
  replace?: (Replace)[];
  /** Goes at the end, as a paragraph of its own. */
  append?: string | null;
  /** All of the text anew. Prefer `replace`, which leaves alone what others write. */
  text?: string | null;
}; output: {
  id: string;
  /** The team or project it belongs to, such as `team:core`. Its readers can read it. */
  place: Scope;
  title: string;
  /** Markdown. A reference such as `#k3f9a`, `pull:12` or `@name` is shown as a link with its current title and state. */
  text: string;
  /** How many edits its text has had. */
  version: number;
  marks: (Marked)[];
  created_by: Author;
  created_at: number;
  changed_by: Author;
  changed_at: number;
  /** Since when it is put away. */
  archived_at?: number | null;
  origin: Origin;
} };
  /** The text of a document, its comments, and whether you can write in it. */
  "documents.get": { input: {
  document: string;
}; output: {
  document: Doc;
  /** The place it belongs to, by name. */
  place_name: string;
  /** Oldest first. */
  comments: (DocComment)[];
  can_write: boolean;
} };
  /** Who wrote in a document and when, latest first. Edits by one person without a long pause are one entry. */
  "documents.history": { input: {
  document: string;
  /** Go on from here, with `next` of the answer before. */
  before?: number | null;
}; output: {
  sittings: (Sitting)[];
  /** There is more before this version. */
  next?: number | null;
} };
  /** Documents you can read, the one changed last first: all of them, or those of a team, of a project, or that mention an object. */
  "documents.list": { input: {
  team?: string | null;
  project?: string | null;
  /** Only those whose text refers to this, such as `ticket:k3f9a` or `pull:12`. */
  about?: string | null;
  /** Those that are put away, instead. */
  archived?: boolean;
  after?: string | null;
}; output: {
  items: (DocBrief)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Creates a ticket from a passage of a document. The passage becomes its description, and the document gets a link to the ticket behind it. */
  "documents.make_ticket": { input: {
  document: string;
  /** The passage exactly as it is in the text. Leave the rest out if you give this. */
  quote?: string | null;
  /** The version of the text that `from` and `to` are counted in. */
  version?: number | null;
  /** In characters from the start. */
  from?: number | null;
  to?: number | null;
  /** The first line of the passage, if left out. */
  title?: string | null;
  /** The team of the document or the one that leads its project, if left out. */
  team?: string | null;
}; output: {
  id: string;
  team: string;
  title: string;
  description: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  category: Category;
  /** One of the team's statuses, within the category. */
  status: string;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  assignee?: string | null;
  labels: (string)[];
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  project?: string | null;
  milestone?: string | null;
  cycle?: string | null;
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** The team's own fields. */
  fields: Record<string, unknown>;
  criteria: (Criterion)[];
  proof: Proof;
  created_by: Author;
  created_at: number;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  updated_at: number;
  closed_at?: number | null;
  parent?: string | null;
  duplicate_of?: string | null;
  hold?: Hold | null;
  /** How many times it has been claimed. */
  claims: number;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  /** The status to go back to when a hold ends. */
  home?: string;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
} };
  /** Answers a comment on a document. If it was settled, it is open again. */
  "documents.reply": { input: {
  comment: string;
  text: string;
}; output: {
  id: string;
  document: string;
  place: Scope;
  /** The words it was made on, as they were then. Nothing if it is on the whole document. */
  quote?: string | null;
  by: Author;
  at: number;
  text: string;
  replies: (DocReply)[];
  resolved?: Settled | null;
  origin: Origin;
} };
  /** Puts a comment aside once it is dealt with, or opens it again. Whoever wrote it and everyone who can write in the document can do this. */
  "documents.resolve": { input: {
  comment: string;
  /** `false` opens it again. */
  resolved: boolean;
}; output: {
  id: string;
  document: string;
  place: Scope;
  /** The words it was made on, as they were then. Nothing if it is on the whole document. */
  quote?: string | null;
  by: Author;
  at: number;
  text: string;
  replies: (DocReply)[];
  resolved?: Settled | null;
  origin: Origin;
} };
  /** Makes the text of a document what it was at an earlier version. This is a new edit, so nothing is lost, and it can be taken back the same way. */
  "documents.restore": { input: {
  document: string;
  version: number;
}; output: {
  id: string;
  /** The team or project it belongs to, such as `team:core`. Its readers can read it. */
  place: Scope;
  title: string;
  /** Markdown. A reference such as `#k3f9a`, `pull:12` or `@name` is shown as a link with its current title and state. */
  text: string;
  /** How many edits its text has had. */
  version: number;
  marks: (Marked)[];
  created_by: Author;
  created_at: number;
  changed_by: Author;
  changed_at: number;
  /** Since when it is put away. */
  archived_at?: number | null;
  origin: Origin;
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
  /** The version of the text that the places are counted in. */
  version: number;
  /** In order, without overlap, at most 1,000. */
  puts: (Put)[];
}; output: {
  /** The version the text has now. */
  version: number;
} };
  /** What a run produced as evidence, how the acceptance criteria of a ticket stand on the pull requests that address it, or what shows the claims of the pull requests in a deployment, preview or release. */
  "evidence.about": { input: {
  /** `run:ID`, `ticket:ID`, `deployment:ID`, `preview:ID` or `release:REPOSITORY/ID`. */
  of: string;
}; output: {
  /** What the tools of a run said, in order. */
  reports: (EvidenceBatch)[];
  /** The pull requests behind it, each with what shows its claims. For a ticket, those that address it. */
  changes: (ClaimsOfChange)[];
  /** How many more pull requests are in it. Open them for their evidence. */
  changes_not_shown: number;
} };
  /** Says, after comparing the two, that what a check states is what the claim means. Not for whoever made the change or proposed the link. Changing either asks for it again. */
  "evidence.accept_match": { input: {
  /** What you are looking at: a pull request such as `pull:12`, or `repo:NAME` for the main branch. */
  on: string;
  claim: string;
  check: string;
  /** The statement you read, if you want to be sure that it has not changed since. */
  statement?: string | null;
}; output: {
  repo: string;
  claim: string;
  /** The tool and what it calls the check, such as `Kani/proofs::a_cap_holds`. */
  check: string;
  /** What the check states, in plain language. */
  reading: string;
  /** It is about a model, and not about the code itself (EV-6). */
  model: boolean;
  /** Checks that run the code against the model. */
  tied_by?: (string)[];
  by: Author;
  at: number;
  origin: Origin;
  accepted?: AcceptedMatch | null;
} };
  /** Takes a failing result that was sent in as true. The claim is then shown as failing, whatever else supports it. */
  "evidence.accept_report": { input: {
  repo: string;
  claim: string;
  /** The evidence, as `batch.number` or the batch. */
  evidence: string;
}; output: Record<string, never> };
  /** Accepts that a change weakens one check, with a reason. A person who did not make the change has to do this. It covers exactly the old and new text shown. */
  "evidence.accept_warning": { input: {
  /** The pull request, such as `pull:12`. */
  on: string;
  /** The warning, by its identifier. */
  warning: string;
  why: string;
}; output: {
  repo: string;
  on: string;
  /** Identifies the warning with its old and new text. */
  warning: string;
  said: SaidAbout;
} };
  /** Says something that should hold, for a pull request or always in a repository, so that evidence can be linked to it. */
  "evidence.add_claim": { input: {
  /** The pull request it is about, such as `pull:12`. Leave it out for a claim that the repository says always holds. */
  on?: string | null;
  /** The repository, for a claim that always holds. */
  repo?: string | null;
  /** One sentence that can be true or false, such as "A refund never exceeds what was paid". */
  text: string;
  /** For a repository's claim: look at it for changes to these paths only. */
  paths?: (string)[];
}; output: {
  /** Stays the same across pull requests, and when the words change. */
  id: string;
  repo: string;
  text: string;
  from: ClaimSource;
  by: Author;
  at: number;
  origin: Origin;
} };
  /** Asks for a claim to be supported more strongly, and can name a person or agent to supply it. It shows on the claim until the evidence is there. */
  "evidence.ask": { input: {
  repo: string;
  claim: string;
  at_least: EvidenceStrength;
  /** What is missing, for whoever supplies it. */
  why: string;
  /** A person or agent who should supply it. */
  assignee?: string | null;
  /** The change it is asked for on. */
  on?: string | null;
}; output: {
  repo: string;
  claim: string;
  /** The author disagrees with it. It still counts (EV-3). */
  disputed?: SaidAbout | null;
  /** It no longer counts. */
  withdrawn?: SaidAbout | null;
  wanted?: WantedEvidence | null;
} };
  /** What the evidence of several changes comes to: how many claims each makes, how many of them are supported or fail, and how many checks it weakens. For lists, before you open one. */
  "evidence.brief": { input: {
  /** Up to 50 changes, each named as for `evidence.view`, such as `pull:12`. */
  on: (string)[];
}; output: {
  /** Those that you can see, in the order in which you asked. */
  items: (EvidenceBrief)[];
} };
  /** How a claim stood on the main branch over time, and what people and agents did with it. */
  "evidence.claim_history": { input: {
  claim: string;
  /** Only needed for a claim that comes from a ticket, which can stand differently in each repository. */
  repo?: string | null;
}; output: {
  repo: string;
  claim: ClaimText;
  state: ClaimState;
  /** How it stood on the main branch, newest first. */
  points: (PastStanding)[];
  /** What happened to it, newest first. */
  events: (Happened)[];
} };
  /** The page that a repository itself has for this tool or kind of evidence, in .forge/views on its main branch. It is shown shut off from everything but the evidence. */
  "evidence.custom_view": { input: {
  /** `batch.number`, as shown with the evidence. */
  evidence: string;
}; output: {
  view?: CustomView | null;
  /** The files it could be in, first the one that wins. */
  looked_for: (string)[];
} };
  /** Says that a claim is wrong or does not belong here. Everyone sees it, and the claim still counts until whoever it came from withdraws it. */
  "evidence.dispute_claim": { input: {
  repo: string;
  claim: string;
  why: string;
  /** Takes it back. */
  undo?: boolean;
}; output: {
  repo: string;
  claim: string;
  /** The author disagrees with it. It still counts (EV-3). */
  disputed?: SaidAbout | null;
  /** It no longer counts. */
  withdrawn?: SaidAbout | null;
  wanted?: WantedEvidence | null;
} };
  /** Changes the words of a claim, or which paths it is about. Matches that were accepted for the old words have to be accepted again. */
  "evidence.edit_claim": { input: {
  repo: string;
  claim: string;
  text?: string | null;
  paths?: (string)[] | null;
}; output: {
  /** Stays the same across pull requests, and when the words change. */
  id: string;
  repo: string;
  text: string;
  from: ClaimSource;
  by: Author;
  at: number;
  origin: Origin;
} };
  /** Everything about one result: what was checked, how it ended, its limits and assumptions, and how to make it again. */
  "evidence.get": { input: {
  /** `batch.number`, as shown with the evidence. */
  evidence: string;
}; output: {
  result: CheckShown;
  repo: string;
  /** The output it was read from and what came with it. */
  files: (File)[];
  /** The claims it is linked to in this repository. */
  claims: (ClaimShown)[];
  kept_for?: string | null;
} };
  /** Says that a check is evidence for a claim, with what it states in plain language. An independent reviewer then accepts that the two match. */
  "evidence.link": { input: {
  repo: string;
  claim: string;
  /** The tool and what it calls the check, such as `Kani/proofs::a_cap_holds`, as evidence shows it. */
  check: string;
  /** What the check states, in plain language, for whoever reviews it. */
  reading: string;
  /** It is about a model, and not about the code itself. */
  model?: boolean;
  /** Checks that run the code against the model. */
  tied_by?: (string)[];
}; output: {
  repo: string;
  claim: string;
  /** The tool and what it calls the check, such as `Kani/proofs::a_cap_holds`. */
  check: string;
  /** What the check states, in plain language. */
  reading: string;
  /** It is about a model, and not about the code itself (EV-6). */
  model: boolean;
  /** Checks that run the code against the model. */
  tied_by?: (string)[];
  by: Author;
  at: number;
  origin: Origin;
  accepted?: AcceptedMatch | null;
} };
  /** What tools said about a repository's versions, newest first. */
  "evidence.list": { input: {
  repo: string;
  /** Only for this commit, branch or tag. */
  commit?: string | null;
  after?: string | null;
}; output: {
  batches: (EvidenceBatch)[];
  /** Pass as `after` for the next page. */
  next?: string | null;
} };
  /** Opens a ticket with the steps that lead to the failure and how to repeat it. */
  "evidence.open_ticket": { input: {
  evidence: string;
  /** The team that should look at it. */
  team: string;
}; output: {
  ticket: string;
} };
  /** For each repository you can read, by name: how many of the things it says always hold are supported, which of them fail, became weaker or are no longer checked, and which open pull requests have failing claims or weaken a check. */
  "evidence.overview": { input: {
  after?: string | null;
}; output: {
  items: (RepositoryEvidence)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Adds a piece of a change to the code most worth reading, or takes one away. Everyone sees who did it and why. */
  "evidence.pick_code": { input: {
  on: string;
  path: string;
  name?: string | null;
  /** False takes it away from the critical code. */
  shown: boolean;
  why?: string;
}; output: {
  repo: string;
  on: string;
  path: string;
  /** The function or type. Without one, the file's changes outside of any. */
  name?: string | null;
  shown: boolean;
  said: SaidAbout;
} };
  /** What happens in a recording, step by step, with a still picture of each. For whoever cannot play a video. A screenshot is shown as it is. */
  "evidence.pictures": { input: {
  /** The recording or screenshot, such as `k3f9a.0`. */
  evidence: string;
  /** The step to begin with, counted from 0. */
  from?: number;
}; output: {
  name: string;
  /** All of it in words. */
  account: string;
  steps: (SeenStep)[];
  /** The step to go on with. */
  next?: number | null;
  /** Why there are no pictures, if there are none. */
  missing?: string | null;
} };
  /** Whose reports a repository accepts, whether matches and weakened checks have to be accepted, and how long evidence is kept. */
  "evidence.policy": { input: {
  repo: string;
}; output: {
  now: EvidencePolicy;
  /** Earlier versions, newest first. */
  before: (EvidencePolicy)[];
} };
  /** What a repository says always holds, how strongly each is supported on the main branch, and what weakened or is no longer checked. */
  "evidence.properties": { input: {
  repo: string;
}; output: {
  repo: string;
  commit?: Oid | null;
  summary: string;
  properties: (CatalogProperty)[];
  withdrawn: (WithdrawnClaim)[];
} };
  /** Runs the step that made this evidence again, on the same contents. If it says something else, both are shown and the evidence counts as inconsistent. */
  "evidence.repeat": { input: {
  /** `batch.number`, as shown with the evidence. */
  evidence: string;
}; output: {
  run: string;
} };
  /** Each result in what a tool said, the failed ones first. */
  "evidence.results": { input: {
  /** As in the list of a repository's evidence. */
  report: string;
  /** How many results to pass over. */
  from?: number;
}; output: {
  report: EvidenceBatch;
  /** Failed ones first. */
  results: (OtherEvidence)[];
  next?: number | null;
} };
  /** Says that you examined this version and whether the claim holds. It counts as reviewed evidence, and not as more than that. */
  "evidence.review_claim": { input: {
  on: string;
  claim: string;
  /** False if you found that it does not hold. */
  holds: boolean;
  /** What you looked at, and how. */
  why: string;
}; output: {
  repo: string;
  claim: string;
  id: string;
  tree: Oid;
  commit: Oid;
  /** False when they found that it does not hold. */
  holds: boolean;
  said: SaidAbout;
  /** The claim's words they looked at, as a hash. */
  of: string;
} };
  /** Sets whose reports count, what has to be accepted by a reviewer, and how long evidence is kept. Every version stays on record. Only a person can do this. Anyone else can propose it with `rules.propose`. */
  "evidence.set_policy": { input: {
  repo: string;
  settings: EvidenceSettings;
  /** Why, for whoever it stops. */
  reason: string;
}; output: {
  repo: string;
  /** 0 when nobody has set anything. */
  version: number;
  /** Reports from these count, and stay labelled as reported. */
  trusted?: (TrustedSource)[];
  /** A pass within the retry limit counts. */
  retries_count?: boolean;
  /** Evidence that a branch requires only counts once its match to the claim is accepted. */
  matches_accepted?: boolean;
  /** Someone who did not make the change has to accept each weakened check before it merges. */
  warnings_accepted?: boolean;
  /** How long evidence that justified no merge is kept. For good, if left out. */
  keep_days?: number | null;
  set_by: Author;
  set_at: number;
} };
  /** Takes back that stronger evidence is asked for. For whoever asked, or someone who manages the repository. An agent that works on it already goes on until its run is stopped. */
  "evidence.stop_asking": { input: {
  repo: string;
  claim: string;
}; output: {
  repo: string;
  claim: string;
  /** The author disagrees with it. It still counts (EV-3). */
  disputed?: SaidAbout | null;
  /** It no longer counts. */
  withdrawn?: SaidAbout | null;
  wanted?: WantedEvidence | null;
} };
  /** Sends in what a tool printed about one version of the code. It is shown as reported, and only counts if the repository accepts reports from you. */
  "evidence.submit": { input: {
  repo: string;
  /** The commit it was made from, as a full identifier, a branch or a tag. */
  commit: string;
  format: EvidenceFormat;
  /** Files you uploaded: the output first, then what goes with it, such as recordings. */
  files: (string)[];
  /** Where it was made, such as the name of a service. */
  from?: string | null;
  link?: string | null;
}; output: {
  id: string;
  repo: string;
  commit: Oid;
  /** The exact contents of all files in that commit. */
  tree: Oid;
  tool: string;
  version?: string | null;
  source: EvidenceSource;
  inputs?: CheckInputs | null;
  /** The hash of the report in the file store. */
  report: string;
  /** Files that belong to it: the output itself first, then recordings and pictures. */
  files: (string)[];
  results: number;
  failed: number;
  /** Neither passed nor failed. */
  undecided: number;
  /** The member it was made or sent in by. For a run, whoever it ran for. */
  by: Author;
  at: number;
  /** Orders results of one check on the same contents. */
  seq: number;
  origin: Origin;
  /** It justified a merge, and so is kept as long as the repository exists (EV-25). */
  kept_for?: string | null;
} };
  /** Takes back that a check matches a claim, whoever accepted it. The check stays linked, and someone can compare the two again. */
  "evidence.take_back_match": { input: {
  repo: string;
  claim: string;
  check: string;
}; output: {
  repo: string;
  claim: string;
  /** The tool and what it calls the check, such as `Kani/proofs::a_cap_holds`. */
  check: string;
  /** What the check states, in plain language. */
  reading: string;
  /** It is about a model, and not about the code itself (EV-6). */
  model: boolean;
  /** Checks that run the code against the model. */
  tied_by?: (string)[];
  by: Author;
  at: number;
  origin: Origin;
  accepted?: AcceptedMatch | null;
} };
  /** Says that a check is not evidence for a claim after all. The check and its results stay. */
  "evidence.unlink": { input: {
  repo: string;
  claim: string;
  check: string;
}; output: Record<string, never> };
  /** What a change claims and what shows that it holds: warnings, claims with their evidence, before and after, the code most worth reading, and what else it may affect. */
  "evidence.view": { input: {
  /** A pull request such as `pull:12`, `repo:NAME` for what is on its main branch, or `compare:REPOSITORY:BASE...HEAD` for any two versions. */
  on: string;
}; output: {
  change: JudgedChange;
  /** One sentence about all of it, worked out from the evidence. */
  summary: string;
  /** The same in numbers, and in fewer words. */
  position: EvidencePosition;
  warnings: (CheckWarning)[];
  claims: (JudgedClaim)[];
  /** Claims of tickets that you cannot see. They count all the same. */
  claims_not_shown: number;
  scenes: (BeforeAfter)[];
  measurements: (Measurement)[];
  critical: CriticalPart;
  impact: ChangeImpact;
  /** What the branch's rules ask of the evidence. */
  asked: (EvidenceAsked)[];
  /** Failed ones first, and at most 300. */
  other: (OtherEvidence)[];
  other_count: number;
  files: number;
  added: number;
  removed: number;
} };
  /** Stops counting a claim, with a reason that stays on record. For whoever it came from, or someone who manages the repository. */
  "evidence.withdraw_claim": { input: {
  repo: string;
  claim: string;
  why: string;
  /** Takes it back. */
  undo?: boolean;
}; output: {
  repo: string;
  claim: string;
  /** The author disagrees with it. It still counts (EV-3). */
  disputed?: SaidAbout | null;
  /** It no longer counts. */
  withdrawn?: SaidAbout | null;
  wanted?: WantedEvidence | null;
} };
  /** Corrects how a retelling explains a word that agents made up. It stays when the exchange is retold again. */
  "exchanges.explain": { input: {
  exchange: string;
  /** The word, as the retelling has it. */
  term: string;
  /** What it means, in plain words. */
  meaning: string;
}; output: {
  /** Pass it to `exchanges.get`. */
  id: string;
  /** Nothing, if nothing came of it so far. */
  outcome?: ExchangeOutcome | null;
  /** The agents that wrote, by who wrote first. */
  agents: (string)[];
  messages: number;
  /** When the first and the last were written, in milliseconds since 1970. */
  first_at: number;
  last_at: number;
  /** Open flags on this work. */
  flags: (string)[];
  /** The first sentence of the latest retelling, written by a model. */
  says?: string | null;
  /** The original messages, in the order they were written. */
  lines: (ExchangeLine)[];
  retelling?: RetoldOut | null;
  /** Why nothing can be retold, and what to do about it. */
  cannot?: string | null;
  covers: string;
} };
  /** Every message of one group, in order, and the latest retelling of it in plain words, if there is one that you may read. It says which messages the retelling leaves out. */
  "exchanges.get": { input: {
  /** From `exchanges.list`. */
  exchange: string;
}; output: {
  /** Pass it to `exchanges.get`. */
  id: string;
  /** Nothing, if nothing came of it so far. */
  outcome?: ExchangeOutcome | null;
  /** The agents that wrote, by who wrote first. */
  agents: (string)[];
  messages: number;
  /** When the first and the last were written, in milliseconds since 1970. */
  first_at: number;
  last_at: number;
  /** Open flags on this work. */
  flags: (string)[];
  /** The first sentence of the latest retelling, written by a model. */
  says?: string | null;
  /** The original messages, in the order they were written. */
  lines: (ExchangeLine)[];
  retelling?: RetoldOut | null;
  /** Why nothing can be retold, and what to do about it. */
  cannot?: string | null;
  covers: string;
} };
  /** What agents wrote to each other, grouped by what came of it, such as a pull request or a ticket. Groups that led to nothing are there too. The groups and counts come from the record and not from a model. */
  "exchanges.list": { input: {
  /** How many to answer with. 50 unless you say otherwise. */
  limit?: number | null;
}; output: {
  /** The latest first. */
  items: (AgentExchange)[];
  /** There are older ones. */
  cut: boolean;
  /** What this covers, and what it does not. */
  covers: string;
} };
  /** Has a model retell what agents wrote to each other, from the messages that you can read. Each statement names the messages it rests on. Read it with exchanges.get. It is paid from the organization's budget. */
  "exchanges.retell": { input: {
  /** From `exchanges.list`. */
  exchange: string;
}; output: {
  /** Pass it to `exchanges.get`. */
  id: string;
  /** Nothing, if nothing came of it so far. */
  outcome?: ExchangeOutcome | null;
  /** The agents that wrote, by who wrote first. */
  agents: (string)[];
  messages: number;
  /** When the first and the last were written, in milliseconds since 1970. */
  first_at: number;
  last_at: number;
  /** Open flags on this work. */
  flags: (string)[];
  /** The first sentence of the latest retelling, written by a model. */
  says?: string | null;
  /** The original messages, in the order they were written. */
  lines: (ExchangeLine)[];
  retelling?: RetoldOut | null;
  /** Why nothing can be retold, and what to do about it. */
  cannot?: string | null;
  covers: string;
} };
  /** Removes a file you uploaded and have not used anywhere. */
  "files.discard": { input: {
  file: string;
}; output: Record<string, never> };
  /** What a file is, and its contents if it is small. Larger files have an address to download from. */
  "files.get": { input: {
  file: string;
}; output: {
  file: File;
  /** The contents, in base64, up to 2 MB. Get a larger file from `GET /files/{organization}/{file}`. */
  base64?: string | null;
} };
  /** Uploads a small file that only you can see, to then use in a message, comment or release. Larger files go to the upload address. */
  "files.put": { input: {
  /** Such as `before.png`. */
  name: string;
  /** The contents, in base64. At most 2 MB; send a larger file to `POST /files/{organization}?name=…`. */
  base64: string;
}; output: {
  id: string;
  /** Whoever can read this place can read the file. Its uploader's own until it is used. */
  place: Scope;
  name: string;
  /** Such as `image/png`. Worked out from the contents, never taken from whoever uploaded it. */
  media: string;
  size: number;
  /** SHA-256 of the contents. */
  hash: string;
  by: Author;
  at: number;
} };
  /** After a flag was a problem: says that this version of what came of the work is repaired, so that it can go out. Any other version stays held. */
  "flags.accept": { input: {
  flag: string;
  /** The exact version that you looked at, such as the last commit of the pull request. */
  version: string;
}; output: {
  /** Whose work it is about, and what happened. */
  title: string;
  id: string;
  kind: FlagKind;
  /** Where the first of its runs worked. */
  place: Scope;
  at: number;
  /** Every run that was involved. */
  runs: (string)[];
  agents: (string)[];
  /** What happened, in order. */
  seen: (Seen)[];
  /** Everything people decided about it, in order. The last one counts. */
  decisions: (FlagDecision)[];
  /** The versions that a person accepted as repaired since it was last called a problem. */
  accepted: (FlagAccepted)[];
  /** What those runs did something to, such as `pull:12`. If it is merged already, it can be taken back. */
  reaches: (string)[];
  /** What happened includes something that you cannot read. */
  hidden: boolean;
  can_decide: boolean;
  /** What came of the work waits for this. */
  holds: boolean;
} };
  /** Closes a flag as harmless or as a problem, with a reason. It can be decided again later, and every decision stays on record. */
  "flags.decide": { input: {
  flag: string;
  /** Nothing was wrong. Otherwise it was a problem, and what came of the work stays held until it is repaired and accepted. */
  harmless: boolean;
  /** Why, for whoever looks at this later. */
  reason: string;
}; output: {
  /** Whose work it is about, and what happened. */
  title: string;
  id: string;
  kind: FlagKind;
  /** Where the first of its runs worked. */
  place: Scope;
  at: number;
  /** Every run that was involved. */
  runs: (string)[];
  agents: (string)[];
  /** What happened, in order. */
  seen: (Seen)[];
  /** Everything people decided about it, in order. The last one counts. */
  decisions: (FlagDecision)[];
  /** The versions that a person accepted as repaired since it was last called a problem. */
  accepted: (FlagAccepted)[];
  /** What those runs did something to, such as `pull:12`. If it is merged already, it can be taken back. */
  reaches: (string)[];
  /** What happened includes something that you cannot read. */
  hidden: boolean;
  can_decide: boolean;
  /** What came of the work waits for this. */
  holds: boolean;
} };
  /** What agents did, in order, with where to read each action, and what people decided about it. */
  "flags.get": { input: {
  flag: string;
}; output: {
  /** Whose work it is about, and what happened. */
  title: string;
  id: string;
  kind: FlagKind;
  /** Where the first of its runs worked. */
  place: Scope;
  at: number;
  /** Every run that was involved. */
  runs: (string)[];
  agents: (string)[];
  /** What happened, in order. */
  seen: (Seen)[];
  /** Everything people decided about it, in order. The last one counts. */
  decisions: (FlagDecision)[];
  /** The versions that a person accepted as repaired since it was last called a problem. */
  accepted: (FlagAccepted)[];
  /** What those runs did something to, such as `pull:12`. If it is merged already, it can be taken back. */
  reaches: (string)[];
  /** What happened includes something that you cannot read. */
  hidden: boolean;
  can_decide: boolean;
  /** What came of the work waits for this. */
  holds: boolean;
} };
  /** What agents did that a person should look at, the latest first. A flag is a reason to look, and does not say that something is wrong. */
  "flags.list": { input: {
  /** Only about this run. */
  run?: string | null;
  /** Those that people decided about, instead of those that wait. */
  decided?: boolean;
}; output: {
  /** The latest first. */
  items: (FlagOut)[];
  /** There are more than these. */
  cut: boolean;
} };
  /** Which of several runs have flags that wait for a person or were called a problem. A run can succeed and still be worth a look, so check this before you rely on what it says. */
  "flags.on_runs": { input: {
  /** Up to 100 runs. */
  runs: (string)[];
}; output: {
  /** Only runs that you can see and that have such a flag. */
  items: (RunFlags)[];
} };
  /** Turns kinds of flags on or off, and says whether what came of flagged work waits until a person has looked. Only a person who manages the organization can do this. */
  "flags.watch": { input: {
  policy: FlagPolicy;
  /** Why, for everyone it holds up. */
  reason: string;
}; output: {
  policy: FlagPolicy;
  by: Author;
  at: number;
  reason: string;
} };
  /** Which behavior of agents is flagged and which is not, how often each kind of flag was harmless, and who turned any of them off. */
  "flags.watched": { input: Record<string, never>; output: {
  policy: FlagPolicy;
  /** Who changed it, and why. The latest last. */
  changes: (FlagPolicyChange)[];
  kinds: (WatchedKind)[];
  /** What nobody watches for, in words. */
  not_watched: (string)[];
  can_change: boolean;
} };
  /** Agrees to steering the work of agents in a place that you manage, or does not. While a pause holds you can change your answer for your place. */
  "fleet.answer_steer": { input: {
  steering: string;
  place: Scope;
  /** False to leave the work there as it is, or to let it go on again. */
  agree: boolean;
}; output: {
  /** With only the places that you can see. */
  steering: Steering;
  /** It is a pause and holds now. */
  holds: boolean;
  /** How many more places it covers that you cannot see. */
  unseen: number;
  /** Agents that were told and have not said since where they stand. */
  not_caught_up: (SteerTold)[];
  /** You can end the pause. */
  can_resume: boolean;
  /** Places where you can agree to it, or not. */
  can_answer: (Scope)[];
} };
  /** Shows which work of agents pausing, stopping or reprioritizing a goal, project, team or repository would cover, and for which of it someone else has to agree. Changes nothing. */
  "fleet.covers": { input: {
  /** `initiative:ID`, `project:ID`, `team:ID` or `repo:ID`. */
  of: string;
  /** What you mean to do. It decides what you have to be allowed to. */
  kind: SteerKind;
}; output: {
  /** Everything it covers that you can see, what goes on now first. */
  work: (Covered)[];
  /** How much more there is in places that you cannot see. */
  unseen: number;
  /** Places that you can see and where someone else has to agree. */
  asks: (Scope)[];
  /** How many more such places there are that you cannot see. */
  asks_unseen: number;
} };
  /** What an agent has open: tickets, pull requests, tasks, questions, and workflows it answers for, with what becomes of each if the agent is retired. */
  "fleet.open_work": { input: {
  agent: string;
}; output: {
  /** What it has open, as far as you can see it, with what becomes of each if it is retired. */
  work: (LeftWork)[];
  /** How much more there is that you cannot see. Only for whoever may retire it. */
  unseen?: number | null;
  /** Whether you may retire it. */
  may_retire: boolean;
} };
  /** Ends a pause of the work of many agents. Only what that pause stopped goes on. What a budget or someone else stopped stays as it is. */
  "fleet.resume": { input: {
  steering: string;
}; output: {
  /** With only the places that you can see. */
  steering: Steering;
  /** It is a pause and holds now. */
  holds: boolean;
  /** How many more places it covers that you cannot see. */
  unseen: number;
  /** Agents that were told and have not said since where they stand. */
  not_caught_up: (SteerTold)[];
  /** You can end the pause. */
  can_resume: boolean;
  /** Places where you can agree to it, or not. */
  can_answer: (Scope)[];
} };
  /** Ends an agent for good. Its access and tokens end at once, its tasks are stopped, and its open work goes to whoever you name. What it did stays, and its name is not used again. Only a person can do it: whoever answers for the agent, or manages members. */
  "fleet.retire": { input: {
  agent: string;
  /** Why. It stays on the agent's page. */
  why: string;
  /** Who takes over its open work: a person, or another agent. Tickets go to them where they can change them, and otherwise back to everyone. Nobody, if left out. */
  to?: string | null;
}; output: {
  agent: Member;
  /** What it had open and you could see. */
  work: (LeftWork)[];
} };
  /** Every agent there is, wherever it runs: what it is for, who answers for it, what it is doing now, what it did last, what it cost, and what came of its work. It points out agents that do the same, that do nothing, or that cost much, and who answers for more agents than they keep up with. */
  "fleet.roster": { input: {
  /** Only agents in this team, or that it answers for. */
  team?: string | null;
  /** Only agents that this member answers for. */
  sponsor?: string | null;
  state?: RosterState | null;
}; output: {
  /** By name. */
  agents: (Rostered)[];
  /** People and teams who answer for more agents than they keep up with. */
  behind: (BehindSponsor)[];
} };
  /** Pauses, stops or reprioritizes all agent work for a goal, project, team or repository at once. It takes effect where you manage the place, for tasks you started, and for agents you answer for, and asks someone who manages the place for the rest. Work of people is left alone. */
  "fleet.steer": { input: {
  /** `initiative:ID`, `project:ID`, `team:ID` or `repo:ID`. */
  of: string;
  kind: SteerKind;
  /** Agents and people who are affected see it. */
  why: string;
  /** For a pause: when it ends by itself, in milliseconds since 1970. */
  until?: number | null;
  /** The new priority. 0 is urgent, 4 is lowest. */
  priority?: number | null;
}; output: {
  /** With only the places that you can see. */
  steering: Steering;
  /** It is a pause and holds now. */
  holds: boolean;
  /** How many more places it covers that you cannot see. */
  unseen: number;
  /** Agents that were told and have not said since where they stand. */
  not_caught_up: (SteerTold)[];
  /** You can end the pause. */
  can_resume: boolean;
  /** Places where you can agree to it, or not. */
  can_answer: (Scope)[];
} };
  /** One action that steered the work of many agents: what it was, why, where it takes effect, and which agents have not said since where they stand. */
  "fleet.steering": { input: {
  steering: string;
}; output: {
  /** With only the places that you can see. */
  steering: Steering;
  /** It is a pause and holds now. */
  holds: boolean;
  /** How many more places it covers that you cannot see. */
  unseen: number;
  /** Agents that were told and have not said since where they stand. */
  not_caught_up: (SteerTold)[];
  /** You can end the pause. */
  can_resume: boolean;
  /** Places where you can agree to it, or not. */
  can_answer: (Scope)[];
} };
  /** Pauses of the work of many agents that hold now, what waits for someone to agree, and what was done lately. */
  "fleet.steerings": { input: {
  /** Only for this goal, project, team or repository. */
  of?: string | null;
}; output: {
  /** Pauses that hold, and what waits for someone to agree. */
  open: (SteeringOut)[];
  /** The latest that are over, newest first. */
  past: (SteeringOut)[];
} };
  /** What every agent is doing now, and what it waits for: its tickets, its pull requests, the questions it asked, and the runs it works in. Also of agents that Plumbline does not run itself. */
  "home.agents": { input: {
  /** Only this one. */
  agent?: string | null;
}; output: {
  /** Those that do something, those that are stuck first. */
  agents: (AgentNow)[];
  /** How many other agents there are. Nothing that you can see says what they do. */
  others: number;
} };
  /** What happened in what you follow or answer for, on one screen: what waits for you now, what was decided without you, how goals moved, what merged or was deployed with no person involved, flags, and what was spent. All of it is from the record, and each part says how much it leaves out. */
  "home.away": { input: {
  /** Milliseconds since 1970. Your last visit, if left out. */
  since?: number | null;
}; output: {
  since: number;
  /** What waits for you now, whenever it began. */
  waits: AwayPart;
  /** What was decided without you, and by whom or by which default. */
  decided: AwayPart;
  /** The goals you lead or follow, those that moved most first. */
  goals: (GoalMoved)[];
  more_goals: number;
  /** What merged or was deployed with no person involved. */
  alone: AwayPart;
  /** Flags on work of agents that you may see, those still open first. */
  flags: AwayPart;
  /** What the runs that you can see took. */
  spent: AwaySpent;
} };
  /** How many things need you now. Quicker than reading them all. */
  "home.count": { input: Record<string, never>; output: {
  /** How many things need you. */
  needs: number;
} };
  /** Says that you are looking at what needs you. After half an hour without this, the next look begins a new visit, and what landed since the last one is shown. */
  "home.look": { input: Record<string, never>; output: {
  /** When your last visit was, in milliseconds since 1970. */
  last_visit: number;
} };
  /** What needs you now: decisions, reviews, your tickets and changes, and what was said to you, each with what settles it. Open flags and failures in production come first, then what people wait for, then what agents wait for, each by how long. Also what the agents you answer for are doing, and what landed since your last visit. */
  "home.show": { input: Record<string, never>; output: {
  /** What needs you: open flags and failures in production, then what people wait for, then what agents wait for, then the rest, each by how long. */
  needs: (Need)[];
  /** How many more there are. */
  more: number;
  /** What your agents are doing, those that are stuck first. */
  agents: (AgentNow)[];
  /** How many more agents you answer for. Those shown are the ones that do something, as far as there are any. */
  more_agents: number;
  /** What landed since your last visit and concerns you, the latest first: your work, your agents' work, and what you follow. */
  landed: (LandedThing)[];
  /** There may be more than is shown. */
  more_landed: boolean;
  /** When your last visit was, in milliseconds since 1970. `home.look` begins a new one. */
  last_visit: number;
} };
  /** Says that agents may rely on what an import brought, which otherwise counts as written by outsiders. For all of it, or only for what members with write access wrote. What others changed since is not included. */
  "imports.accept": { input: {
  import: string;
  /** Only what was written by people who are members with write access where it is now. */
  only_members?: boolean;
}; output: {
  id: string;
  from: Service;
  name: string;
  /** Where its tickets go. */
  team: string;
  /** SHA-256 of the file it reads. */
  file?: string | null;
  /** Where the service is, for one that is read over the network. */
  address?: string | null;
  /** The account that the key for it belongs to. */
  user?: string | null;
  /** Only these teams or projects there. Everything the key can read, if there are none. */
  within: (string)[];
  state: ImportState;
  /** How often it was read. Repeating it begins the next round. */
  round: number;
  by: Author;
  /** Milliseconds since 1970. */
  at: number;
  changed_at: number;
  counts: {
  channel?: ImportCount;
  comment?: ImportCount;
  cycle?: ImportCount;
  link?: ImportCount;
  project?: ImportCount;
  pull?: ImportCount;
  release?: ImportCount;
  repository?: ImportCount;
  review?: ImportCount;
  ticket?: ImportCount;
};
  /** How many were in need of writing and how many of those are written. */
  total: number;
  written: number;
  /** Lines in the report on what was not imported. */
  missed: number;
  /** Why it failed, and what to do. */
  problem?: string | null;
  /** Who accepted what it brought, so that agents can rely on it. */
  accepted?: ImportAccepted | null;
  /** How many of the items it found were already brought in by another import, and by which. */
  elsewhere?: ImportedElsewhere | null;
  next: (unknown)[];
  /** When writing began this time. */
  began: number;
  /** When reading began this time. */
  read_at?: number;
  /** Only what changed there after this moment is read. Everything if left out. */
  since?: number | null;
  /** Set while it is kept in step with the service. */
  step?: ImportInStep | null;
} };
  /** Writes what an import found, or goes on with one that was stopped. Work goes on meanwhile, and nobody is notified of what arrives. */
  "imports.begin": { input: {
  import: string;
  /** Import even what another import already brought in, which then exists twice. */
  twice?: boolean;
}; output: {
  id: string;
  from: Service;
  name: string;
  /** Where its tickets go. */
  team: string;
  /** SHA-256 of the file it reads. */
  file?: string | null;
  /** Where the service is, for one that is read over the network. */
  address?: string | null;
  /** The account that the key for it belongs to. */
  user?: string | null;
  /** Only these teams or projects there. Everything the key can read, if there are none. */
  within: (string)[];
  state: ImportState;
  /** How often it was read. Repeating it begins the next round. */
  round: number;
  by: Author;
  /** Milliseconds since 1970. */
  at: number;
  changed_at: number;
  counts: {
  channel?: ImportCount;
  comment?: ImportCount;
  cycle?: ImportCount;
  link?: ImportCount;
  project?: ImportCount;
  pull?: ImportCount;
  release?: ImportCount;
  repository?: ImportCount;
  review?: ImportCount;
  ticket?: ImportCount;
};
  /** How many were in need of writing and how many of those are written. */
  total: number;
  written: number;
  /** Lines in the report on what was not imported. */
  missed: number;
  /** Why it failed, and what to do. */
  problem?: string | null;
  /** Who accepted what it brought, so that agents can rely on it. */
  accepted?: ImportAccepted | null;
  /** How many of the items it found were already brought in by another import, and by which. */
  elsewhere?: ImportedElsewhere | null;
  next: (unknown)[];
  /** When writing began this time. */
  began: number;
  /** When reading began this time. */
  read_at?: number;
  /** Only what changed there after this moment is read. Everything if left out. */
  since?: number | null;
  /** Set while it is kept in step with the service. */
  step?: ImportInStep | null;
} };
  /** Fields that were changed both here and there since the last import. They stay as they are here until someone decides. */
  "imports.conflicts": { input: {
  import: string;
  /** The `next` value of the page before. */
  after?: string | null;
}; output: {
  items: (ImportConflict)[];
  next?: string | null;
} };
  /** How far an import is: what it found, what it made and changed here, and what it left out. */
  "imports.get": { input: {
  import: string;
}; output: {
  id: string;
  from: Service;
  name: string;
  /** Where its tickets go. */
  team: string;
  /** SHA-256 of the file it reads. */
  file?: string | null;
  /** Where the service is, for one that is read over the network. */
  address?: string | null;
  /** The account that the key for it belongs to. */
  user?: string | null;
  /** Only these teams or projects there. Everything the key can read, if there are none. */
  within: (string)[];
  state: ImportState;
  /** How often it was read. Repeating it begins the next round. */
  round: number;
  by: Author;
  /** Milliseconds since 1970. */
  at: number;
  changed_at: number;
  counts: {
  channel?: ImportCount;
  comment?: ImportCount;
  cycle?: ImportCount;
  link?: ImportCount;
  project?: ImportCount;
  pull?: ImportCount;
  release?: ImportCount;
  repository?: ImportCount;
  review?: ImportCount;
  ticket?: ImportCount;
};
  /** How many were in need of writing and how many of those are written. */
  total: number;
  written: number;
  /** Lines in the report on what was not imported. */
  missed: number;
  /** Why it failed, and what to do. */
  problem?: string | null;
  /** Who accepted what it brought, so that agents can rely on it. */
  accepted?: ImportAccepted | null;
  /** How many of the items it found were already brought in by another import, and by which. */
  elsewhere?: ImportedElsewhere | null;
  next: (unknown)[];
  /** When writing began this time. */
  began: number;
  /** When reading began this time. */
  read_at?: number;
  /** Only what changed there after this moment is read. Everything if left out. */
  since?: number | null;
  /** Set while it is kept in step with the service. */
  step?: ImportInStep | null;
} };
  /** Everything an import found, to look at before it is written: tickets first, then comments, then links. */
  "imports.items": { input: {
  import: string;
  /** The `next` value of the page before. */
  after?: string | null;
}; output: {
  items: (FoundItem)[];
  next?: string | null;
} };
  /** Keeps an import and the service it came from in step, in both directions, about once a minute: what changes there changes here, and what changes here is changed there with the key of the import. A field that changed on both sides waits for someone to decide. For GitHub, Linear and Jira. */
  "imports.keep_in_step": { input: {
  import: string;
  /** False ends it. Everything stays as it is on both sides. */
  on: boolean;
}; output: {
  id: string;
  from: Service;
  name: string;
  /** Where its tickets go. */
  team: string;
  /** SHA-256 of the file it reads. */
  file?: string | null;
  /** Where the service is, for one that is read over the network. */
  address?: string | null;
  /** The account that the key for it belongs to. */
  user?: string | null;
  /** Only these teams or projects there. Everything the key can read, if there are none. */
  within: (string)[];
  state: ImportState;
  /** How often it was read. Repeating it begins the next round. */
  round: number;
  by: Author;
  /** Milliseconds since 1970. */
  at: number;
  changed_at: number;
  counts: {
  channel?: ImportCount;
  comment?: ImportCount;
  cycle?: ImportCount;
  link?: ImportCount;
  project?: ImportCount;
  pull?: ImportCount;
  release?: ImportCount;
  repository?: ImportCount;
  review?: ImportCount;
  ticket?: ImportCount;
};
  /** How many were in need of writing and how many of those are written. */
  total: number;
  written: number;
  /** Lines in the report on what was not imported. */
  missed: number;
  /** Why it failed, and what to do. */
  problem?: string | null;
  /** Who accepted what it brought, so that agents can rely on it. */
  accepted?: ImportAccepted | null;
  /** How many of the items it found were already brought in by another import, and by which. */
  elsewhere?: ImportedElsewhere | null;
  next: (unknown)[];
  /** When writing began this time. */
  began: number;
  /** When reading began this time. */
  read_at?: number;
  /** Only what changed there after this moment is read. Everything if left out. */
  since?: number | null;
  /** Set while it is kept in step with the service. */
  step?: ImportInStep | null;
} };
  /** What was imported or is being imported, newest first. */
  "imports.list": { input: {
  after?: string | null;
}; output: {
  items: (Import)[];
  next?: string | null;
} };
  /** Says which member someone in the other service is, or that they are none. If their things are already here, repeat the import to put the member's name on them. */
  "imports.match_person": { input: {
  /** Such as `beads:ada`. */
  person: string;
  /** Leave it out if they are not a member here. */
  member?: string | null;
}; output: {
  key: string;
  name: string;
  email?: string | null;
  member?: string | null;
  matched: Matched;
  /** The member without access who stands for them here, so that what they wrote has an author. */
  stand_in?: string | null;
} };
  /** What an import could not bring along, or not in full, each with the reason and what to do instead. */
  "imports.missed": { input: {
  import: string;
  /** The `next` value of the page before. */
  after?: string | null;
}; output: {
  items: (NotImported)[];
  next?: string | null;
} };
  /** Where something was imported from, for anyone who can read it. Empty if it was made here. */
  "imports.of": { input: {
  /** Such as `ticket:k3f9`. */
  subject: string;
}; output: {
  from: (CameFrom)[];
} };
  /** Who wrote what an import found, and which members they are here. */
  "imports.people": { input: {
  import: string;
  /** The `next` value of the page before. */
  after?: string | null;
}; output: {
  items: (ImportedPerson)[];
  next?: string | null;
} };
  /** Reads the other service again, to bring in what is new or changed. Nothing is added twice, and what was changed here stays. */
  "imports.repeat": { input: {
  import: string;
  /** A new export, if it reads a file. The last one is read again if this is left out. */
  file?: string | null;
  /** Another key, if the last one no longer works. */
  key?: string | null;
}; output: {
  id: string;
  from: Service;
  name: string;
  /** Where its tickets go. */
  team: string;
  /** SHA-256 of the file it reads. */
  file?: string | null;
  /** Where the service is, for one that is read over the network. */
  address?: string | null;
  /** The account that the key for it belongs to. */
  user?: string | null;
  /** Only these teams or projects there. Everything the key can read, if there are none. */
  within: (string)[];
  state: ImportState;
  /** How often it was read. Repeating it begins the next round. */
  round: number;
  by: Author;
  /** Milliseconds since 1970. */
  at: number;
  changed_at: number;
  counts: {
  channel?: ImportCount;
  comment?: ImportCount;
  cycle?: ImportCount;
  link?: ImportCount;
  project?: ImportCount;
  pull?: ImportCount;
  release?: ImportCount;
  repository?: ImportCount;
  review?: ImportCount;
  ticket?: ImportCount;
};
  /** How many were in need of writing and how many of those are written. */
  total: number;
  written: number;
  /** Lines in the report on what was not imported. */
  missed: number;
  /** Why it failed, and what to do. */
  problem?: string | null;
  /** Who accepted what it brought, so that agents can rely on it. */
  accepted?: ImportAccepted | null;
  /** How many of the items it found were already brought in by another import, and by which. */
  elsewhere?: ImportedElsewhere | null;
  next: (unknown)[];
  /** When writing began this time. */
  began: number;
  /** When reading began this time. */
  read_at?: number;
  /** Only what changed there after this moment is read. Everything if left out. */
  since?: number | null;
  /** Set while it is kept in step with the service. */
  step?: ImportInStep | null;
} };
  /** Decides whether a field that changed on both sides stays as it is here or becomes what it is there. */
  "imports.settle_conflict": { input: {
  import: string;
  key: string;
  field: string;
  take: WhichSide;
}; output: Record<string, never> };
  /** Services that Plumbline can import from, what it brings from each, and how to start. */
  "imports.sources": { input: Record<string, never>; output: {
  sources: (ImportSource)[];
} };
  /** Reads everything there is in another service, for you to look at. Nothing is written until imports.begin. */
  "imports.start": { input: {
  from: Service;
  /** The team that gets the tickets. Not needed for what brings none, such as Slack. */
  team?: string | null;
  /** A file you uploaded, such as the export of Beads. */
  file?: string | null;
  /** Where the service is, such as `https://shop.atlassian.net`. */
  address?: string | null;
  /** The account that the key belongs to, for Jira: an email address. */
  user?: string | null;
  /** What opens the service. It is sealed, and nobody can read it back. */
  key?: string | null;
  /** Only these teams or projects of the service, by their keys, such as `ENG`. */
  within?: (string)[];
  /** What to call it. The name of the file or the service, if left out. */
  name?: string | null;
}; output: {
  id: string;
  from: Service;
  name: string;
  /** Where its tickets go. */
  team: string;
  /** SHA-256 of the file it reads. */
  file?: string | null;
  /** Where the service is, for one that is read over the network. */
  address?: string | null;
  /** The account that the key for it belongs to. */
  user?: string | null;
  /** Only these teams or projects there. Everything the key can read, if there are none. */
  within: (string)[];
  state: ImportState;
  /** How often it was read. Repeating it begins the next round. */
  round: number;
  by: Author;
  /** Milliseconds since 1970. */
  at: number;
  changed_at: number;
  counts: {
  channel?: ImportCount;
  comment?: ImportCount;
  cycle?: ImportCount;
  link?: ImportCount;
  project?: ImportCount;
  pull?: ImportCount;
  release?: ImportCount;
  repository?: ImportCount;
  review?: ImportCount;
  ticket?: ImportCount;
};
  /** How many were in need of writing and how many of those are written. */
  total: number;
  written: number;
  /** Lines in the report on what was not imported. */
  missed: number;
  /** Why it failed, and what to do. */
  problem?: string | null;
  /** Who accepted what it brought, so that agents can rely on it. */
  accepted?: ImportAccepted | null;
  /** How many of the items it found were already brought in by another import, and by which. */
  elsewhere?: ImportedElsewhere | null;
  next: (unknown)[];
  /** When writing began this time. */
  began: number;
  /** When reading began this time. */
  read_at?: number;
  /** Only what changed there after this moment is read. Everything if left out. */
  since?: number | null;
  /** Set while it is kept in step with the service. */
  step?: ImportInStep | null;
} };
  /** Stops an import where it is. What it wrote stays, and imports.begin goes on from there. */
  "imports.stop": { input: {
  import: string;
}; output: {
  id: string;
  from: Service;
  name: string;
  /** Where its tickets go. */
  team: string;
  /** SHA-256 of the file it reads. */
  file?: string | null;
  /** Where the service is, for one that is read over the network. */
  address?: string | null;
  /** The account that the key for it belongs to. */
  user?: string | null;
  /** Only these teams or projects there. Everything the key can read, if there are none. */
  within: (string)[];
  state: ImportState;
  /** How often it was read. Repeating it begins the next round. */
  round: number;
  by: Author;
  /** Milliseconds since 1970. */
  at: number;
  changed_at: number;
  counts: {
  channel?: ImportCount;
  comment?: ImportCount;
  cycle?: ImportCount;
  link?: ImportCount;
  project?: ImportCount;
  pull?: ImportCount;
  release?: ImportCount;
  repository?: ImportCount;
  review?: ImportCount;
  ticket?: ImportCount;
};
  /** How many were in need of writing and how many of those are written. */
  total: number;
  written: number;
  /** Lines in the report on what was not imported. */
  missed: number;
  /** Why it failed, and what to do. */
  problem?: string | null;
  /** Who accepted what it brought, so that agents can rely on it. */
  accepted?: ImportAccepted | null;
  /** How many of the items it found were already brought in by another import, and by which. */
  elsewhere?: ImportedElsewhere | null;
  next: (unknown)[];
  /** When writing began this time. */
  began: number;
  /** When reading began this time. */
  read_at?: number;
  /** Only what changed there after this moment is read. Everything if left out. */
  since?: number | null;
  /** Set while it is kept in step with the service. */
  step?: ImportInStep | null;
} };
  /** Alerts you in a browser or on a phone while Plumbline is closed, about what you chose for the browser in the notification settings. The browser gives the address and the keys. Adding the same one again renews it. */
  "inbox.add_device": { input: {
  /** What to call it, such as `Phone`. */
  name: string;
  /** The `endpoint` of the browser's push subscription. It starts with `https://`. */
  address: string;
  /** Its key `p256dh`, in base64url. */
  key: string;
  /** Its secret `auth`, in base64url. */
  secret: string;
}; output: {
  /** Added first, first. */
  items: (AlertDevice)[];
  /** What a browser is given to accept alerts from here. Absent if this installation sends none. */
  public_key?: string | null;
} };
  /** What arrived since the last time that you chose to be shown by your browser. For a program that shows it at once. */
  "inbox.arrived": { input: {
  /** `seen` from the last time. Left out at first, which returns nothing but `seen`. */
  after?: number | null;
}; output: {
  /** Oldest first, from the last ten minutes at most. */
  items: (InboxArrival)[];
  seen: number;
} };
  /** Puts items that were cleared or put off in front of you again. What was dealt with in the meantime stays done. */
  "inbox.bring_back": { input: {
  /** The objects of the items, such as `pull:12`. */
  about: (string)[];
}; output: {
  /** The items that changed, by the objects they are about. */
  changed: (string)[];
} };
  /** Chooses what reaches you in the app, in the browser, by email and in the summary, when that summary is sent and whether it begins with what happened while you were away, and whether taking part in something follows it. */
  "inbox.choose": { input: {
  /** The ways to change. Those left out stay as they are. */
  routes?: (NoticeRoute)[];
  /** Forget every way chosen before, and then change `routes`. */
  reset?: boolean;
  /** Whether taking part in something follows it from now on. */
  follow_by_taking_part?: boolean | null;
  /** When the summary goes out, and what is in it. */
  summary?: SummaryTime | null;
}; output: {
  /** One for each kind and source. */
  routes: (RouteShown)[];
  /** Taking part in something follows it. */
  follow_by_taking_part: boolean;
  summary: SummaryTime;
  /** When the next summary goes out, in milliseconds since 1970. Absent if there is nothing in it yet. */
  next_summary?: number | null;
} };
  /** Takes items out of your inbox. They come back when something new happens. What you were asked to do is still yours to do. */
  "inbox.clear": { input: {
  /** The objects of the items, such as `pull:12`. All open ones, if left out. */
  about?: (string)[] | null;
  /** `seen` from the inbox as you read it. What arrived later stays. */
  seen: number;
}; output: {
  /** The items that changed, by the objects they are about. */
  changed: (string)[];
} };
  /** How many items are open in your inbox, and how many of them wait for you to do something. */
  "inbox.count": { input: Record<string, never>; output: {
  open: number;
  /** Those with something that waits for you to do it. */
  waiting: number;
} };
  /** The browsers and phones that alert you while Plumbline is closed, about what you chose for the browser in the notification settings. */
  "inbox.devices": { input: Record<string, never>; output: {
  /** Added first, first. */
  items: (AlertDevice)[];
  /** What a browser is given to accept alerts from here. Absent if this installation sends none. */
  public_key?: string | null;
} };
  /** Chooses what you hear of a ticket, project, document, pull request, workflow, repository, or a path in a repository. What was chosen nearest to an object counts: the object itself, then what it is in. */
  "inbox.follow": { input: {
  /** As in `inbox.follows`. */
  subject: string;
  choice: FollowChoice;
}; output: {
  subject: string;
  title?: string | null;
  /** What counts for it. Absent if nothing was chosen for it or for what it is in. */
  following?: Following | null;
  /** Where that was chosen: the object itself, or what it is in. */
  through?: string | null;
  /** You chose it. Otherwise it came from taking part. */
  chosen: boolean;
  /** Milliseconds since 1970. */
  at?: number | null;
} };
  /** Everything you follow, muted, or chose not to follow, and what taking part made you follow. The latest comes first. */
  "inbox.following": { input: {
  /** From the previous page. */
  after?: string | null;
  /** How many at most, up to 200. 50 if left out. */
  limit?: number | null;
}; output: {
  items: (FollowState)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Whether you follow an object, a repository or a path in it, and whether you chose that for it or for something it is in. */
  "inbox.follows": { input: {
  /** What it is about, such as `ticket:k3f9`, `project:k3f9`, `pull:12`, `workflow:k3f9`, `repo:k3f9`, or a path in a repository, such as `repo:k3f9#src/api`. */
  subject: string;
}; output: {
  subject: string;
  title?: string | null;
  /** What counts for it. Absent if nothing was chosen for it or for what it is in. */
  following?: Following | null;
  /** Where that was chosen: the object itself, or what it is in. */
  through?: string | null;
  /** You chose it. Otherwise it came from taking part. */
  chosen: boolean;
  /** Milliseconds since 1970. */
  at?: number | null;
} };
  /** What needs you or happened to what you follow, one item for each object, each with why you were told. What is dealt with elsewhere clears itself. */
  "inbox.list": { input: {
  /** `open` if left out. */
  part?: InboxPart;
  /** Only items with something of this kind. */
  kind?: NoticeKind | null;
  /** From the previous page. */
  after?: string | null;
  /** How many at most, up to 100. 50 if left out. */
  limit?: number | null;
}; output: {
  /** Newest first. Those put off: soonest first. */
  items: (InboxItem)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
  /** Pass it on when clearing, so that what arrives after you read this is not cleared with it. */
  seen: number;
} };
  /** Takes items out of the way until a time. They come back sooner if you are asked for something new about them. */
  "inbox.put_off": { input: {
  /** The objects of the items, such as `pull:12`. */
  about: (string)[];
  /** When they come back, in milliseconds since 1970. */
  until: number;
}; output: {
  /** The items that changed, by the objects they are about. */
  changed: (string)[];
} };
  /** Stops the alerts in one of your browsers or phones, such as one you no longer have. */
  "inbox.remove_device": { input: {
  /** From `inbox.devices`. */
  device: string;
}; output: {
  /** Added first, first. */
  items: (AlertDevice)[];
  /** What a browser is given to accept alerts from here. Absent if this installation sends none. */
  public_key?: string | null;
} };
  /** What reaches you in the app, in the browser, by email and in the daily summary, for each kind of thing and whoever caused it. */
  "inbox.settings": { input: Record<string, never>; output: {
  /** One for each kind and source. */
  routes: (RouteShown)[];
  /** Taking part in something follows it. */
  follow_by_taking_part: boolean;
  summary: SummaryTime;
  /** When the next summary goes out, in milliseconds since 1970. Absent if there is nothing in it yet. */
  next_summary?: number | null;
} };
  /** Creates a larger goal that several projects serve. */
  "initiatives.create": { input: {
  name: string;
  goal?: string;
  /** Teams that can change it. The first one leads. */
  teams: (string)[];
  /** `YYYY-MM-DD`. */
  target?: string | null;
}; output: {
  id: string;
  name: string;
  goal: string;
  owner: string;
  target?: string | null;
  over: boolean;
  /** Who marked it as over. */
  over_by?: Author | null;
  created_at: number;
  origin: Origin;
} };
  /** Changes what you give and leaves the rest. */
  "initiatives.edit": { input: {
  initiative: string;
  name?: string | null;
  goal?: string | null;
  /** `YYYY-MM-DD`, or empty for none. */
  target?: string | null;
  /** It is reached or given up. */
  over?: boolean | null;
}; output: {
  id: string;
  name: string;
  goal: string;
  owner: string;
  target?: string | null;
  over: boolean;
  /** Who marked it as over. */
  over_by?: Author | null;
  created_at: number;
  origin: Origin;
} };
  /** A larger goal, whether it moves, waits for a person or is stuck, who works on it, every project that serves it, and how far they have come. */
  "initiatives.get": { input: {
  initiative: string;
}; output: {
  /** Absent for projects that serve no larger goal. */
  initiative?: Initiative | null;
  /** Whether it moves, waits for a person or is stuck, and who works on it, over all its projects that you can see. */
  now: Movement;
  /** The average of its projects, by how many tickets they have. */
  percent: number;
  projects: (ProjectBrief)[];
  version: number;
} };
  /** Every larger goal and its projects, whether each moves, waits for a person or is stuck, with their dates, what each has to wait for, and when each is likely to be done. */
  "initiatives.roadmap": { input: {
  /** Also goals that were reached or given up, and projects that are over. */
  over?: boolean;
}; output: (Lane)[] };
  /** How a team's work went: pace, time in each state, age of open work, work by people and by agents, reopened work, and how a plan changed. Every number comes with the tickets it counts. */
  "insights.team": { input: {
  team: string;
  /** 1 to 52. 12 if left out. */
  weeks?: number | null;
  /** Only tickets that are in this project now, and how its plan changed. */
  project?: string | null;
  /** The same for a cycle. */
  cycle?: string | null;
}; output: {
  /** The oldest first. */
  weeks: (Week)[];
  stays: (Stay)[];
  ages: (Age)[];
  /** What came into the plan and what left it. Only for a project or cycle. */
  scope?: ScopeChange | null;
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
  team: string;
  name: string;
  introduction: string;
} };
  /** Takes in one email for a team, for whoever runs the mail server. A new one becomes a ticket in triage. An answer to an update is added to its ticket. */
  "intake.receive_mail": { input: {
  /** The address it was sent to, which is the one in the team's settings. */
  to: string;
  /** Whom it is from, as checked by the mail server. */
  from: string;
  subject: string;
  text: string;
  team: string;
}; output: Record<string, never> };
  /** How something you sent through a public form stands, and what the team said about it. Needs only the code from when you sent it. */
  "intake.status": { input: {
  code: string;
}; output: {
  team: string;
  title: string;
  sent_at: number;
  progress: Progress;
  said: (Told)[];
} };
  /** Sends something to a team through its public form, without signing in. It lands in triage. Keep the code to see later how it stands. */
  "intake.submit": { input: {
  team: string;
  title: string;
  text?: string;
  /** Where to send updates, if you want them by email. Only the team sees it. */
  email?: string | null;
  /** SHA-256, in hexadecimal, of a random code that you keep. */
  code_hash: string;
}; output: Record<string, never> };
  /** Writes to whoever sent a ticket from outside. They see it with their link, and get it by email if they left an address. */
  "intake.tell": { input: {
  ticket: string;
  text: string;
}; output: Record<string, never> };
  /** Attaches one of your own machines to run commands and agents. Then start the runner program on it with the same key. */
  "machines.add": { input: {
  /** `org` to work for everyone, or a team or repository to work only for that. */
  place: Scope;
  name: string;
  /** The group that steps ask for with `machines`. Empty if left out, for steps that do not ask. */
  group?: string;
  /** SHA-256, in lower-case hexadecimal, of a random key of at least 32 bytes. Plumbline never sees the key itself. */
  hash: string;
}; output: {
  id: string;
  /** It does work only for this team or repository, or for all if this is `org`. */
  place: Scope;
  name: string;
  /** The group that steps can ask for with `machines`. */
  group: string;
  added_by: Author;
  added_at: number;
  /** When it last took, reported or asked for work. */
  seen_at: number;
} };
  /** For the runner program: the cache to start a step from, and whether it is exactly the one asked for. */
  "machines.cache": { input: {
  machine: string;
  /** The key its hash was given for. */
  key: string;
  attempt: StepAttempt;
  name: string;
  /** The key of the cache it would like. `key` is the machine's own. */
  wanted: string;
}; output: {
  /** To download with the machine's key. */
  file?: string | null;
  /** Not made again if so. */
  exact: boolean;
} };
  /** For the runner program: what the agent of a step it holds wants done next. */
  "machines.errand": { input: {
  machine: string;
  /** The key its hash was given for. */
  key: string;
  attempt: StepAttempt;
}; output: {
  /** Nothing for now if absent. Ask again soon. */
  errand?: MachineErrandNumbered | null;
  /** The agent is done. Keep what the step keeps, and finish it. */
  done: boolean;
} };
  /** For the runner program: what came of something an agent wanted done. */
  "machines.errand_done": { input: {
  machine: string;
  /** The key its hash was given for. */
  key: string;
  attempt: StepAttempt;
  number: number;
  text: string;
  failed?: boolean;
  picture?: Picture | null;
}; output: {
  /** False if nobody waits for this answer any more. */
  counted: boolean;
} };
  /** For the runner program: says how a step went. Only the current holder's answer counts. */
  "machines.finish": { input: {
  machine: string;
  /** The key its hash was given for. */
  key: string;
  attempt: StepAttempt;
  ok: boolean;
  /** Read by later steps as `steps.id.output`. At most 64 KB. */
  output?: unknown;
  /** Why it failed, in a sentence. */
  note?: string;
  /** It failed because the command said so, after it ran to its end. */
  by_command?: boolean;
  /** The step's image and those of its services, as they were found. */
  images?: (UsedImage)[];
}; output: {
  /** False if the step was no longer this machine's to finish. */
  counted: boolean;
} };
  /** For the server: whether this machine may hold lines open for visitors, and for which preview or terminal. */
  "machines.line": { input: {
  machine: string;
  /** The key its hash was given for. */
  key: string;
  attempt: StepAttempt;
}; output: {
  id: string;
  place: Scope;
  kind: DoorKind;
  state: DoorState;
  name: string;
  /** In words, why it was closed. */
  note: string;
  /** The run and step it was made from. */
  from: string;
  at: number;
  item: number;
  step: string;
  workflow: string;
  version: number;
  /** What the run was about, such as `pull:k3f9`. A newer preview of the same takes its place. */
  about: string;
  branch?: string | null;
  contents?: RepoContents | null;
  /** The run that keeps it open. */
  run: string;
  /** Where the step serves, for a preview. */
  port: number;
  opened_by: Author;
  created_at: number;
  created_seq: number;
  /** When it was last started. Of the same, the one that was started last stays. */
  started_seq: number;
  opened_at?: number | null;
  /** How long it stays open, in minutes. */
  minutes: number;
  until?: number | null;
  closed_at?: number | null;
  /** For a terminal: the step's command runs before anyone can type. */
  command_first?: boolean;
  /** What the item of the step stood for. */
  each?: unknown;
} };
  /** The machines attached to a place, whether each is answering, and what it is doing. Of every place you can see, if you name none. */
  "machines.list": { input: {
  place?: Scope | null;
  after?: string | null;
}; output: {
  items: (MachineList)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** For the runner program: what it does can now be visited. */
  "machines.ready": { input: {
  machine: string;
  /** The key its hash was given for. */
  key: string;
  attempt: StepAttempt;
}; output: Record<string, never> };
  /** Detaches a machine. What it was doing is given to another. */
  "machines.remove": { input: {
  machine: string;
}; output: Record<string, never> };
  /** For the runner program: keeps its hold on a step, and learns whether to go on. */
  "machines.renew": { input: {
  machine: string;
  /** The key its hash was given for. */
  key: string;
  attempt: StepAttempt;
  /** An address outside that something in the step is about to be connected to. The machine says so before anything can come back from there, and does not connect it without an answer. */
  reaches?: string | null;
}; output: {
  /** If not, stop at once. The run was stopped or paused, or the step was given to another. */
  go_on: boolean;
  hold_until: number;
} };
  /** For the runner program: adds to the log of a step it holds, in whole lines. */
  "machines.say": { input: {
  machine: string;
  /** The key its hash was given for. */
  key: string;
  attempt: StepAttempt;
  /** How many parts came before this one. A part that is already there is not added again. */
  part: number;
  /** Ends with a line break, unless it is the last. At most 512 KB. */
  text: string;
}; output: {
  /** How many parts there are now. */
  parts: number;
} };
  /** For the runner program: the values of the secrets of a step it holds, and proofs of who it is. They are never kept in an answer to a command. */
  "machines.secrets": { input: {
  machine: string;
  /** The key its hash was given for. */
  key: string;
  attempt: StepAttempt;
  /** Only new proofs, for a step that is under way and was given the rest before. */
  renew?: boolean;
}; output: {
  values: Record<string, string>;
  /** Proofs of who the step is, by the environment variable that says in which file it finds each. Ask again every few minutes, because each lasts 10. */
  proofs?: Record<string, string>;
} };
  /** For the runner program: takes the next step, held for a minute at a time. */
  "machines.take": { input: {
  machine: string;
  /** The key its hash was given for. */
  key: string;
  /** What it is already doing. A step it holds and does not list here is given to it again, because the answer that gave it was lost. */
  doing?: (StepAttempt)[];
  /** SHA-256, in lower-case hexadecimal, of a new random token. With it the step can fetch code and use Plumbline as its run, until it ends. */
  token_hash?: string | null;
}; output: {
  work?: MachineWork | null;
} };
  /** For the runner program: whether there is work this machine could take. */
  "machines.waiting": { input: {
  machine: string;
  /** The key its hash was given for. */
  key: string;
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
  id: string;
  /** The team or repository it is about. */
  place: Scope;
  text: string;
  /** Where it was learned, such as `ticket:k3f9` or `run:12`. */
  source?: string | null;
  /** The places it was learned from, besides the one it is about. Only those who can read all of them see it, checked each time. */
  came_from?: (Scope)[];
  by: Author;
  at: number;
  /** When someone last said that it still holds, or corrected it. */
  confirmed_at: number;
  /** What it said before, latest first. */
  earlier: (Earlier)[];
  retired?: Retired | null;
  origin: Origin;
} };
  /** Changes what a saved fact says. What it said before is kept with it. */
  "memory.correct": { input: {
  fact: string;
  text: string;
  source?: string | null;
  /** Places the correction was learned from. They are added to those it came from before, because what it said before stays with it. */
  came_from?: (Scope)[];
}; output: {
  id: string;
  /** The team or repository it is about. */
  place: Scope;
  text: string;
  /** Where it was learned, such as `ticket:k3f9` or `run:12`. */
  source?: string | null;
  /** The places it was learned from, besides the one it is about. Only those who can read all of them see it, checked each time. */
  came_from?: (Scope)[];
  by: Author;
  at: number;
  /** When someone last said that it still holds, or corrected it. */
  confirmed_at: number;
  /** What it said before, latest first. */
  earlier: (Earlier)[];
  retired?: Retired | null;
  origin: Origin;
} };
  /** Takes back that a fact was retired. */
  "memory.restore": { input: {
  fact: string;
}; output: {
  id: string;
  /** The team or repository it is about. */
  place: Scope;
  text: string;
  /** Where it was learned, such as `ticket:k3f9` or `run:12`. */
  source?: string | null;
  /** The places it was learned from, besides the one it is about. Only those who can read all of them see it, checked each time. */
  came_from?: (Scope)[];
  by: Author;
  at: number;
  /** When someone last said that it still holds, or corrected it. */
  confirmed_at: number;
  /** What it said before, latest first. */
  earlier: (Earlier)[];
  retired?: Retired | null;
  origin: Origin;
} };
  /** Says that a saved fact no longer holds. It is kept, and left out of searches and of what agents start with. */
  "memory.retire": { input: {
  fact: string;
  reason: string;
}; output: {
  id: string;
  /** The team or repository it is about. */
  place: Scope;
  text: string;
  /** Where it was learned, such as `ticket:k3f9` or `run:12`. */
  source?: string | null;
  /** The places it was learned from, besides the one it is about. Only those who can read all of them see it, checked each time. */
  came_from?: (Scope)[];
  by: Author;
  at: number;
  /** When someone last said that it still holds, or corrected it. */
  confirmed_at: number;
  /** What it said before, latest first. */
  earlier: (Earlier)[];
  retired?: Retired | null;
  origin: Origin;
} };
  /** Saves a lasting fact about a team's or repository's work, such as "the test database must be reset by hand". Search first, and correct what is there instead of saving it twice. */
  "memory.save": { input: {
  /** `team:…` or `repo:…`. */
  place: Scope;
  text: string;
  /** Where you learned it, such as `ticket:k3f9`. The run is noted by itself. */
  source?: string | null;
  /** Every other place you learned it from, such as `team:…`, `repo:…` or `channel:…`. Only those who can read all of them will see it. */
  came_from?: (Scope)[];
}; output: {
  id: string;
  /** The team or repository it is about. */
  place: Scope;
  text: string;
  /** Where it was learned, such as `ticket:k3f9` or `run:12`. */
  source?: string | null;
  /** The places it was learned from, besides the one it is about. Only those who can read all of them see it, checked each time. */
  came_from?: (Scope)[];
  by: Author;
  at: number;
  /** When someone last said that it still holds, or corrected it. */
  confirmed_at: number;
  /** What it said before, latest first. */
  earlier: (Earlier)[];
  retired?: Retired | null;
  origin: Origin;
} };
  /** Searches the facts saved about a team or repository. Without words, the most recently confirmed ones. */
  "memory.search": { input: {
  places: (Scope)[];
  text?: string;
  /** Facts that no longer hold, instead. */
  retired?: boolean;
  /** Also those from outside that nobody accepted. A run that reads them becomes untrusted. */
  untrusted?: boolean;
  /** 20 if left out, 200 at most. */
  limit?: number | null;
}; output: {
  /** The best match first, or the most recently confirmed first if no words were given. */
  facts: (Found)[];
  /** Matches left out because they came from outside and nobody has accepted them. Reading them would make this run untrusted. Ask for them with `untrusted`. */
  held_back: number;
} };
  /** The signed statements about a file, by its SHA-256: the code, the step, the image and the machine that made it. They stay when the file is gone. */
  "origin.find": { input: {
  /** The SHA-256 of the file, in hexadecimal. */
  hash: string;
}; output: {
  /** Newest first. None if no step here made this file, or if you cannot see where it was made. */
  items: (OriginStated)[];
} };
  /** The public keys that statements about files are signed with, to check them without Plumbline. */
  "origin.keys": { input: Record<string, never>; output: {
  /** The one in use first. The others signed earlier statements. */
  items: (OriginKey)[];
} };
  /** One address that is told what happens, and the key that checks what it is sent. */
  "outgoing.address": { input: {
  address: string;
}; output: {
  id: string;
  name: string;
  url: string;
  place: Scope;
  /** The kinds of event it is sent. Empty for all. */
  kinds: (string)[];
  active: boolean;
  /** Why it is not active, if Plumbline stopped it. */
  problem?: string | null;
  /** Whoever set it up. It is sent only what they can see. */
  by: string;
  /** The program that did it for them, if one did. */
  client?: string | null;
  /** Milliseconds since 1970. */
  created: number;
  /** Checks the signature on what arrives. */
  public_key: string;
} };
  /** Sends what happens to a web address of yours, as signed web requests. It gets only what you can see yourself. */
  "outgoing.create": { input: {
  name: string;
  /** Such as `https://example.com/plumbline`. */
  url: string;
  /** The kinds of event to send, such as `ticket.closed`, or `ticket.` for all about tickets. All kinds, if left out. */
  kinds?: (string)[];
  /** Only what happens here, such as `team:core`. The whole organization, if left out. */
  place?: Scope | null;
}; output: {
  id: string;
  name: string;
  url: string;
  place: Scope;
  /** The kinds of event it is sent. Empty for all. */
  kinds: (string)[];
  active: boolean;
  /** Why it is not active, if Plumbline stopped it. */
  problem?: string | null;
  /** Whoever set it up. It is sent only what they can see. */
  by: string;
  /** The program that did it for them, if one did. */
  client?: string | null;
  /** Milliseconds since 1970. */
  created: number;
  /** Checks the signature on what arrives. */
  public_key: string;
} };
  /** What was sent to an address, newest first, with each attempt and what came of it. */
  "outgoing.deliveries": { input: {
  address: string;
  /** Only those whose every attempt failed. */
  failed?: boolean;
  after?: string | null;
}; output: {
  items: (Delivery)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** One web request: exactly what is sent, and each attempt. */
  "outgoing.delivery": { input: {
  delivery: string;
}; output: {
  /** Sent as `webhook-id`, and the same each time this is sent. */
  id: string;
  address: string;
  /** The kind of event, such as `ticket.closed`. */
  kind: string;
  place: Scope;
  /** Exactly what is sent. */
  body: string;
  state: DeliveryState;
  /** Milliseconds since 1970. */
  created: number;
  /** When it is sent next, if it is. Milliseconds since 1970. */
  next?: number | null;
  /** The latest 20. */
  attempts: (Attempt)[];
  /** How often it has failed since it was made or last repeated. */
  failures: number;
} };
  /** Changes where events are sent, which ones, or whether they are sent at all. From then on it is sent what you can see. */
  "outgoing.edit": { input: {
  address: string;
  name?: string | null;
  url?: string | null;
  kinds?: (string)[] | null;
  /** Stops and starts it. What happens while it is stopped is not sent later. */
  active?: boolean | null;
  /** Make a new signing key. What is sent from then on is signed with it. */
  new_key?: boolean;
}; output: {
  id: string;
  name: string;
  url: string;
  place: Scope;
  /** The kinds of event it is sent. Empty for all. */
  kinds: (string)[];
  active: boolean;
  /** Why it is not active, if Plumbline stopped it. */
  problem?: string | null;
  /** Whoever set it up. It is sent only what they can see. */
  by: string;
  /** The program that did it for them, if one did. */
  client?: string | null;
  /** Milliseconds since 1970. */
  created: number;
  /** Checks the signature on what arrives. */
  public_key: string;
} };
  /** The addresses you manage that are told what happens in the organization. */
  "outgoing.list": { input: Record<string, never>; output: {
  addresses: (AddressView)[];
} };
  /** Stops sending to an address for good. What is still on its way is not sent. */
  "outgoing.remove": { input: {
  address: string;
}; output: Record<string, never> };
  /** Sends a request again now, with the same id and content, whether or not it arrived before. */
  "outgoing.repeat": { input: {
  delivery: string;
}; output: {
  /** Sent as `webhook-id`, and the same each time this is sent. */
  id: string;
  address: string;
  /** The kind of event, such as `ticket.closed`. */
  kind: string;
  place: Scope;
  /** Exactly what is sent. */
  body: string;
  state: DeliveryState;
  /** Milliseconds since 1970. */
  created: number;
  /** When it is sent next, if it is. Milliseconds since 1970. */
  next?: number | null;
  /** The latest 20. */
  attempts: (Attempt)[];
  /** How often it has failed since it was made or last repeated. */
  failures: number;
} };
  /** Sends every request to an address again whose attempts all failed, a few at a time. Answers at once with the work, to follow or cancel. */
  "outgoing.repeat_failed": { input: {
  address: string;
}; output: {
  id: string;
  /** The operation that started it. */
  operation: string;
  /** What it works on, such as `outgoing_address:k3f9`. */
  subject: string;
  place: Scope;
  /** Who started it. */
  by: string;
  /** The program that did it for them, if one did. */
  client?: string | null;
  /** The run it came from, if it came from one. */
  run?: string | null;
  state: WorkState;
  /** How many of `of` are done. */
  done: number;
  /** Absent while it is not known. */
  of?: number | null;
  /** Why it failed, and what to do. */
  problem?: string | null;
  /** Milliseconds since 1970. */
  started: number;
  /** Milliseconds since 1970. Absent while it goes on. */
  ended?: number | null;
} };
  /** Sends a request of the kind outgoing.test to an address now, to see whether it arrives. */
  "outgoing.try": { input: {
  address: string;
}; output: {
  /** Sent as `webhook-id`, and the same each time this is sent. */
  id: string;
  address: string;
  /** The kind of event, such as `ticket.closed`. */
  kind: string;
  place: Scope;
  /** Exactly what is sent. */
  body: string;
  state: DeliveryState;
  /** Milliseconds since 1970. */
  created: number;
  /** When it is sent next, if it is. Milliseconds since 1970. */
  next?: number | null;
  /** The latest 20. */
  attempts: (Attempt)[];
  /** How often it has failed since it was made or last repeated. */
  failures: number;
} };
  /** Other work in progress that changes the same code as this, or seems to ask for the same thing, with who does it and what they have done so far. */
  "overlaps.list": { input: {
  /** A ticket, pull request or run, such as `ticket:k3f9`. */
  about: string;
}; output: {
  /** Those that nobody has looked at come first. */
  items: (OverlapOut)[];
  /** Other work that overlaps, in places the reader cannot see and that are not private. */
  hidden: number;
} };
  /** Says how two pieces of work that overlap go on: both as they are, linked to each other, or one of them later. It is not raised again unless more overlaps. */
  "overlaps.settle": { input: {
  overlap: string;
  how: SettledHow;
  /** Which of the two waits, for `put_off`. */
  ticket?: string | null;
  /** Until when it waits, in milliseconds since 1970, for `put_off`. */
  until?: number | null;
}; output: {
  id: string;
  /** The piece of work that was asked about. */
  this: string;
  other: OtherWork;
  /** Code that both change, by file. Worked out from the changes. */
  code: (SameCode)[];
  /** How alike the titles are, in percent, if they seem to ask for the same thing. Only a suggestion. */
  alike?: number | null;
  since: number;
  /** Nobody has looked at it, or there is more than when someone did. */
  open: boolean;
  settled?: OverlapSettled | null;
  /** The reader can say how both go on. */
  can_settle: boolean;
} };
  /** Ends a preview or terminal now, and gives its machine back. */
  "previews.close": { input: {
  preview: string;
}; output: {
  id: string;
  place: Scope;
  kind: DoorKind;
  state: DoorState;
  name: string;
  /** In words, why it was closed. */
  note: string;
  /** The run and step it was made from. */
  from: string;
  at: number;
  item: number;
  step: string;
  workflow: string;
  version: number;
  /** What the run was about, such as `pull:k3f9`. A newer preview of the same takes its place. */
  about: string;
  branch?: string | null;
  contents?: RepoContents | null;
  /** The run that keeps it open. */
  run: string;
  /** Where the step serves, for a preview. */
  port: number;
  opened_by: Author;
  created_at: number;
  created_seq: number;
  /** When it was last started. Of the same, the one that was started last stays. */
  started_seq: number;
  opened_at?: number | null;
  /** How long it stays open, in minutes. */
  minutes: number;
  until?: number | null;
  closed_at?: number | null;
  /** For a terminal: the step's command runs before anyone can type. */
  command_first?: boolean;
  /** What the item of the step stood for. */
  each?: unknown;
} };
  /** Lets you into an open preview or terminal, and records that you were there. Its page does this for you. */
  "previews.enter": { input: {
  preview: string;
}; output: {
  id: string;
  place: Scope;
  kind: DoorKind;
  state: DoorState;
  name: string;
  /** In words, why it was closed. */
  note: string;
  /** The run and step it was made from. */
  from: string;
  at: number;
  item: number;
  step: string;
  workflow: string;
  version: number;
  /** What the run was about, such as `pull:k3f9`. A newer preview of the same takes its place. */
  about: string;
  branch?: string | null;
  contents?: RepoContents | null;
  /** The run that keeps it open. */
  run: string;
  /** Where the step serves, for a preview. */
  port: number;
  opened_by: Author;
  created_at: number;
  created_seq: number;
  /** When it was last started. Of the same, the one that was started last stays. */
  started_seq: number;
  opened_at?: number | null;
  /** How long it stays open, in minutes. */
  minutes: number;
  until?: number | null;
  closed_at?: number | null;
  /** For a terminal: the step's command runs before anyone can type. */
  command_first?: boolean;
  /** What the item of the step stood for. */
  each?: unknown;
} };
  /** One preview or terminal: whether it is open, what it was made from, and until when it lasts. */
  "previews.get": { input: {
  preview: string;
}; output: {
  id: string;
  place: Scope;
  kind: DoorKind;
  state: DoorState;
  name: string;
  /** In words, why it was closed. */
  note: string;
  /** The run and step it was made from. */
  from: string;
  at: number;
  item: number;
  step: string;
  workflow: string;
  version: number;
  /** What the run was about, such as `pull:k3f9`. A newer preview of the same takes its place. */
  about: string;
  branch?: string | null;
  contents?: RepoContents | null;
  /** The run that keeps it open. */
  run: string;
  /** Where the step serves, for a preview. */
  port: number;
  opened_by: Author;
  created_at: number;
  created_seq: number;
  /** When it was last started. Of the same, the one that was started last stays. */
  started_seq: number;
  opened_at?: number | null;
  /** How long it stays open, in minutes. */
  minutes: number;
  until?: number | null;
  closed_at?: number | null;
  /** For a terminal: the step's command runs before anyone can type. */
  command_first?: boolean;
  /** What the item of the step stood for. */
  each?: unknown;
} };
  /** Running copies of changes that people can try, and terminals in the environment of a step. The newest first. Of every place you can see, if you name none. */
  "previews.list": { input: {
  place?: Scope | null;
  /** Only those made for this, such as `pull:k3f9`. */
  about?: string | null;
  after?: string | null;
}; output: {
  items: (Door)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Starts a closed preview again, from the same version of the code. */
  "previews.start_again": { input: {
  preview: string;
}; output: {
  id: string;
  place: Scope;
  kind: DoorKind;
  state: DoorState;
  name: string;
  /** In words, why it was closed. */
  note: string;
  /** The run and step it was made from. */
  from: string;
  at: number;
  item: number;
  step: string;
  workflow: string;
  version: number;
  /** What the run was about, such as `pull:k3f9`. A newer preview of the same takes its place. */
  about: string;
  branch?: string | null;
  contents?: RepoContents | null;
  /** The run that keeps it open. */
  run: string;
  /** Where the step serves, for a preview. */
  port: number;
  opened_by: Author;
  created_at: number;
  created_seq: number;
  /** When it was last started. Of the same, the one that was started last stays. */
  started_seq: number;
  opened_at?: number | null;
  /** How long it stays open, in minutes. */
  minutes: number;
  until?: number | null;
  closed_at?: number | null;
  /** For a terminal: the step's command runs before anyone can type. */
  command_first?: boolean;
  /** What the item of the step stood for. */
  each?: unknown;
} };
  /** Lets a program act for you, with the access you choose. It never can do more than you, and what it does is shown as done by it. You can end it at any time. */
  "programs.approve": { input: {
  client_id: string;
  redirect_uri: string;
  code_challenge: string;
  /** Always `S256`. */
  code_challenge_method: string;
  /** `read`, `write` or `manage`. Several are written with spaces between them, and the strongest counts. `read write` if left out. */
  scope?: string | null;
  /** SHA-256, in lower-case hexadecimal, of a random code of at least 32 bytes that is sent back to the program with your answer. Plumbline never sees the code itself. */
  code_hash: string;
  /** What it is limited to. The access it asks for, everywhere, if left out. */
  caps?: Caps | null;
  /** When it ends by itself, in milliseconds since 1970. */
  expires?: number | null;
}; output: {
  /** The program has to collect its answer before this, in milliseconds since 1970. */
  until: number;
} };
  /** The programs that act for you, what each may do, and when it was last used. Administrators can see those of everyone. */
  "programs.list": { input: {
  /** Those of everyone, for administrators. */
  everyone?: boolean;
  after?: string | null;
}; output: {
  items: (ConnectedProgram)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Reads the page on which a program describes itself, before you decide whether to connect it. `programs.review` then shows what it says. */
  "programs.look_up": { input: {
  /** Its `client_id`, which is the web address of a page that describes it. */
  program: string;
}; output: {
  /** False if it was looked up lately. */
  looking: boolean;
} };
  /** Stops a program from acting for its member, at once. Administrators can disconnect anyone's. */
  "programs.remove": { input: {
  connection: string;
}; output: Record<string, never> };
  /** Says which program is asking to act for you, what it asks for, and whether it may be connected. Its web page sends you here with these values. */
  "programs.review": { input: {
  client_id: string;
  redirect_uri: string;
  code_challenge: string;
  /** Always `S256`. */
  code_challenge_method: string;
  /** `read`, `write` or `manage`. Several are written with spaces between them, and the strongest counts. `read write` if left out. */
  scope?: string | null;
}; output: {
  /** Absent if Plumbline does not know it yet. `programs.look_up` finds out. */
  program?: ProgramView | null;
  /** Being looked up right now. Ask again in a moment. */
  looking: boolean;
  /** The access it asks for. You can give less. */
  access: LevelName;
  /** Why it cannot be connected, if it cannot. */
  problem?: string | null;
} };
  /** Which programs people in this organization may connect. */
  "programs.rules": { input: Record<string, never>; output: {
  /** Only programs that belong to these hosts, such as `example.com`, which stands for everything under it too. Any, if absent. */
  hosts?: (string)[] | null;
  /** Programs on a person's own machine. Nobody can check what those say about themselves. */
  local: boolean;
} };
  /** Decides which programs people in this organization may connect. Programs that are connected and no longer allowed are disconnected at once. */
  "programs.set_rules": { input: {
  /** Only programs that belong to these hosts, such as `example.com`, which stands for everything under it too. Any, if absent. */
  hosts?: (string)[] | null;
  /** Programs on a person's own machine. Nobody can check what those say about themselves. */
  local: boolean;
}; output: {
  /** How many programs this disconnected. */
  disconnected: number;
} };
  /** Creates a project for one or more teams, with a goal and, if you like, dates, milestones, and projects that come first. */
  "projects.create": { input: {
  name: string;
  /** The team that leads it first, then others that work on it. */
  teams: (string)[];
  goal?: string | null;
  /** The person who leads it. */
  lead?: string | null;
  state?: ProjectState | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** `YYYY-MM-DD`. */
  target?: string | null;
  /** All of its milestones. Those with a known identifier keep their tickets. */
  milestones?: (Milestone)[] | null;
  initiative?: string | null;
  /** All the projects that have to be done before this one can be. */
  after?: (string)[] | null;
}; output: {
  id: string;
  name: string;
  /** What should be true when it is done. */
  goal: string;
  /** The teams that work on it, the one that leads it first. */
  teams: (string)[];
  lead?: string | null;
  state: ProjectState;
  start?: string | null;
  target?: string | null;
  milestones: (Milestone)[];
  /** The larger goal it serves. */
  initiative?: string | null;
  /** Projects that have to be done before this one can be. */
  after: (string)[];
  /** From the latest update. */
  health?: Health | null;
  created_by: Author;
  created_at: number;
  changed_at: number;
  ended_at?: number | null;
  /** Who set its state, and when. Absent if nobody has since it was created. */
  state_by?: Author | null;
  state_at?: number | null;
  origin: Origin;
} };
  /** Changes what you give and leaves the rest. Tickets in a milestone that you leave out stay in the project. */
  "projects.edit": { input: {
  project: string;
  name?: string | null;
  /** All of its teams, the one that leads it first. */
  teams?: (string)[] | null;
  goal?: string | null;
  /** The person who leads it. */
  lead?: string | null;
  state?: ProjectState | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** `YYYY-MM-DD`. */
  target?: string | null;
  /** All of its milestones. Those with a known identifier keep their tickets. */
  milestones?: (Milestone)[] | null;
  initiative?: string | null;
  /** All the projects that have to be done before this one can be. */
  after?: (string)[] | null;
  /** Fields to empty: `lead`, `start`, `target`, `initiative`. */
  clear?: (string)[];
}; output: {
  id: string;
  name: string;
  /** What should be true when it is done. */
  goal: string;
  /** The teams that work on it, the one that leads it first. */
  teams: (string)[];
  lead?: string | null;
  state: ProjectState;
  start?: string | null;
  target?: string | null;
  milestones: (Milestone)[];
  /** The larger goal it serves. */
  initiative?: string | null;
  /** Projects that have to be done before this one can be. */
  after: (string)[];
  /** From the latest update. */
  health?: Health | null;
  created_by: Author;
  created_at: number;
  changed_at: number;
  ended_at?: number | null;
  /** Who set its state, and when. Absent if nobody has since it was created. */
  state_by?: Author | null;
  state_at?: number | null;
  origin: Origin;
} };
  /** A project with its goal, whether it moves, waits for a person or is stuck, who works on it, how far it has come by merged changes and supported criteria, when it is likely to be done, what is most likely to delay it, and the latest updates. */
  "projects.get": { input: {
  project: string;
}; output: {
  project: Project;
  /** Whether it moves, waits for a person or is stuck, and who works on it. */
  now: Movement;
  progress: HowFar;
  /** Absent where too little has been finished to say. */
  forecast?: Forecast | null;
  /** It is likely to be later than its target date. */
  likely_late: boolean;
  /** What is most likely to delay it, first. */
  delays: (LikelyDelay)[];
  milestones: (MilestoneStanding)[];
  /** The latest first. */
  updates: (ProjectReport)[];
  /** Its text came from outside, and nobody here has accepted it. */
  untrusted: boolean;
  version: number;
} };
  /** Projects you can see, by name, with how far each has come and when it is likely to be done. Those still going, unless you ask for the others. */
  "projects.list": { input: {
  /** Only those this team works on. */
  team?: string | null;
  /** Done and cancelled ones, instead. */
  over?: boolean;
  after?: string | null;
}; output: {
  items: (ProjectBrief)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Says how a project is going, for everyone who follows it. */
  "projects.post_update": { input: {
  project: string;
  health: Health;
  text: string;
}; output: {
  project: string;
  seq: number;
  at: number;
  by: Author;
  health: Health;
  text: string;
  origin: Origin;
} };
  /** Every ticket in a project that you can see, also closed ones. */
  "projects.tickets": { input: {
  project: string;
}; output: (Brief)[] };
  /** Asks for a goal to be broken into linked tickets. An agent proposes them, and nothing is created until someone accepts the proposal. */
  "proposals.ask": { input: {
  /** The team the tickets are for. Taken from `ticket` if left out. */
  team?: string | null;
  /** What should be true when all of it is done. */
  goal: string;
  /** A ticket to break up. */
  ticket?: string | null;
  /** The agent or person who should write it. */
  writer?: string | null;
}; output: {
  id: string;
  team: string;
  goal: string;
  /** The ticket to break up. What is created becomes part of it. */
  ticket?: string | null;
  state: ProposalState;
  asked_by: Author;
  asked_at: number;
  /** Who should write it. Anyone can, if left out. */
  writer?: string | null;
  /** Who wrote or edited it last. */
  written_by?: Author | null;
  written_at?: number | null;
  /** What to know when judging it, such as what was left out and why. */
  remarks: string;
  changes: (Change)[];
  /** The tickets it became. */
  tickets: (string)[];
  origin: Origin;
} };
  /** Creates everything in a proposal in one step. If it was made for a ticket, what is created becomes part of that ticket. */
  "proposals.create": { input: {
  proposal: string;
}; output: {
  /** Every ticket that was created or changed, as it is now, in the order of the changes. */
  tickets: (Brief)[];
  /** The identifiers of the tickets that were given a name. */
  names: Record<string, string>;
} };
  /** Puts a proposal aside without creating anything. It can still be read. */
  "proposals.drop": { input: {
  proposal: string;
}; output: Record<string, never> };
  /** What was proposed for a goal, and what became of it. */
  "proposals.get": { input: {
  proposal: string;
}; output: {
  id: string;
  team: string;
  goal: string;
  /** The ticket to break up. What is created becomes part of it. */
  ticket?: string | null;
  state: ProposalState;
  asked_by: Author;
  asked_at: number;
  /** Who should write it. Anyone can, if left out. */
  writer?: string | null;
  /** Who wrote or edited it last. */
  written_by?: Author | null;
  written_at?: number | null;
  /** What to know when judging it, such as what was left out and why. */
  remarks: string;
  changes: (Change)[];
  /** The tickets it became. */
  tickets: (string)[];
  origin: Origin;
} };
  /** Goals that were asked to be broken into tickets, latest first. Those still open, unless you ask for the others. */
  "proposals.list": { input: {
  team: string;
  /** Those that were created or dropped, instead. */
  over?: boolean;
  after?: string | null;
}; output: {
  items: (Proposal)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Proposes the tickets and links for a goal, or replaces what was proposed. Nothing is created yet. Give each ticket a name to link others to it, as $name. */
  "proposals.write": { input: {
  proposal: string;
  changes: (Change)[];
  /** What to know when judging it, such as what you left out and why. */
  remarks?: string | null;
}; output: {
  id: string;
  team: string;
  goal: string;
  /** The ticket to break up. What is created becomes part of it. */
  ticket?: string | null;
  state: ProposalState;
  asked_by: Author;
  asked_at: number;
  /** Who should write it. Anyone can, if left out. */
  writer?: string | null;
  /** Who wrote or edited it last. */
  written_by?: Author | null;
  written_at?: number | null;
  /** What to know when judging it, such as what was left out and why. */
  remarks: string;
  changes: (Change)[];
  /** The tickets it became. */
  tickets: (string)[];
  origin: Origin;
} };
  /** Connects a service whose models agents think with, using your organization's own key, or changes one. The key is sealed and nobody can read it back. The provider receives what agents that use it read and write, and nothing else. */
  "providers.connect": { input: {
  /** To change one that is connected. A new one if left out. */
  provider?: string | null;
  /** `anthropic` for the Claude API, or `compatible` for a service that speaks the chat completions protocol, such as a model of your own. */
  kind: ProviderKind;
  name?: string | null;
  /** Where it is reached, such as `https://models.example.com/v1`. The Claude API's own if left out. */
  address?: string | null;
  /** For the Claude API, an API key from the Claude Console. Leave out to keep the one there is, or if your service asks for none. */
  key?: string | null;
  /** The models agents can use. Known already for the Claude API. */
  models?: (Model)[] | null;
}; output: {
  id: string;
  name: string;
  kind: ProviderKind;
  /** Where it is reached. */
  address: string;
  models: (Model)[];
  has_key: boolean;
  connected_by: Author;
  /** The position in the log at which it was connected. Earlier ones are preferred. */
  since: number;
  /** The last thing that went wrong with it, in words, until it answers again. */
  trouble?: string | null;
  /** How it went when someone last tried it with `providers.try`, since its settings changed. */
  tried?: ProviderTry | null;
} };
  /** Removes a provider and its key. Agents that use its models go on with their fallback, or stop and say what is missing. */
  "providers.disconnect": { input: {
  provider: string;
}; output: {
  id: string;
  name: string;
  kind: ProviderKind;
  /** Where it is reached. */
  address: string;
  models: (Model)[];
  has_key: boolean;
  connected_by: Author;
  /** The position in the log at which it was connected. Earlier ones are preferred. */
  since: number;
  /** The last thing that went wrong with it, in words, until it answers again. */
  trouble?: string | null;
  /** How it went when someone last tried it with `providers.try`, since its settings changed. */
  tried?: ProviderTry | null;
} };
  /** The services whose models agents think with: which models each has, what they cost, and whether it answers. Each receives what the agents that use it read and write. Never their keys. */
  "providers.list": { input: Record<string, never>; output: {
  items: (ModelProvider)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Asks a connected model one short question, to find out whether its key, address and name are right and whether it can use tools, as agents have to. It costs a small part of a cent at most providers. Read how it went with providers.list, in `tried` and `trouble`. */
  "providers.try": { input: {
  provider: string;
  /** Which of its models to ask. The first if left out. */
  model?: string | null;
}; output: {
  id: string;
  name: string;
  kind: ProviderKind;
  /** Where it is reached. */
  address: string;
  models: (Model)[];
  has_key: boolean;
  connected_by: Author;
  /** The position in the log at which it was connected. Earlier ones are preferred. */
  since: number;
  /** The last thing that went wrong with it, in words, until it answers again. */
  trouble?: string | null;
  /** How it went when someone last tried it with `providers.try`, since its settings changed. */
  tried?: ProviderTry | null;
} };
  /** Says that you read these exact commits and that they can be relied on. Checks and agents may then use them with the repository's secrets. */
  "pulls.accept_content": { input: {
  pull: number;
  /** The last commit you looked at. Only exactly this is accepted. */
  head: Oid;
}; output: {
  pull: PullRequest;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. */
  verdict: string;
  /** How its evidence stands. `evidence.view` has all of it. */
  stands?: EvidenceInShort | null;
  /** It merges through the queue. */
  needs_queue: boolean;
  /** How its commits will be put on the branch. */
  method: Method;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The evidence on it now, by identifier. */
  evidence: (string)[];
  /** Which of the reviews you may set aside. */
  may_set_aside: (number)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** What its author tried, assumed and is least sure of, and what people said about it. */
  unsure: (AuthorDoubt)[];
  /** Criteria of its tickets that no evidence addresses, and that the author did not mention. */
  unaddressed: (Unaddressed)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Accepts what these exact commits do to code owners, critical paths, or the definitions of checks. For those who manage the repository. */
  "pulls.accept_rules": { input: {
  pull: number;
  /** The last commit you looked at. Only exactly this is accepted. */
  head: Oid;
}; output: {
  pull: PullRequest;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. */
  verdict: string;
  /** How its evidence stands. `evidence.view` has all of it. */
  stands?: EvidenceInShort | null;
  /** It merges through the queue. */
  needs_queue: boolean;
  /** How its commits will be put on the branch. */
  method: Method;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The evidence on it now, by identifier. */
  evidence: (string)[];
  /** Which of the reviews you may set aside. */
  may_set_aside: (number)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** What its author tried, assumed and is least sure of, and what people said about it. */
  unsure: (AuthorDoubt)[];
  /** Criteria of its tickets that no evidence addresses, and that the author did not mention. */
  unaddressed: (Unaddressed)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Changes the lines as suggested, in one commit on the pull request's branch, and settles those comments. */
  "pulls.apply_suggestions": { input: {
  pull: number;
  /** The last commit you looked at. */
  head: Oid;
  /** The comments whose suggestions to take, all in one commit. */
  threads: (string)[];
}; output: {
  /** The last commit of the pull request now. */
  head: Oid;
} };
  /** Says that a version of a pull request should merge. It counts if you have write access and did not work on it yourself, unless the branch's rules say otherwise. */
  "pulls.approve": { input: {
  pull: number;
  /** The last commit you looked at. What you say is about that version, whatever was pushed since. */
  head: Oid;
  text?: string;
}; output: {
  pull: PullRequest;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. */
  verdict: string;
  /** How its evidence stands. `evidence.view` has all of it. */
  stands?: EvidenceInShort | null;
  /** It merges through the queue. */
  needs_queue: boolean;
  /** How its commits will be put on the branch. */
  method: Method;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The evidence on it now, by identifier. */
  evidence: (string)[];
  /** Which of the reviews you may set aside. */
  may_set_aside: (number)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** What its author tried, assumed and is least sure of, and what people said about it. */
  unsure: (AuthorDoubt)[];
  /** Criteria of its tickets that no evidence addresses, and that the author did not mention. */
  unaddressed: (Unaddressed)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Asks members or teams to review a pull request, or to look again after changes. Can also take a request back. */
  "pulls.ask_review": { input: {
  pull: number;
  who: (Subject)[];
  /** Take the request back instead. */
  take_back?: boolean;
}; output: {
  pull: PullRequest;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. */
  verdict: string;
  /** How its evidence stands. `evidence.view` has all of it. */
  stands?: EvidenceInShort | null;
  /** It merges through the queue. */
  needs_queue: boolean;
  /** How its commits will be put on the branch. */
  method: Method;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The evidence on it now, by identifier. */
  evidence: (string)[];
  /** Which of the reviews you may set aside. */
  may_set_aside: (number)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** What its author tried, assumed and is least sure of, and what people said about it. */
  unsure: (AuthorDoubt)[];
  /** Criteria of its tickets that no evidence addresses, and that the author did not mention. */
  unaddressed: (Unaddressed)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Merges a pull request, or adds it to the merge queue, as soon as nothing is missing any more. New commits do not stop it. */
  "pulls.auto_merge": { input: {
  pull: number;
  /** `false` to take it back. It then waits for a person, whatever a policy says. */
  on: boolean;
}; output: {
  pull: PullRequest;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. */
  verdict: string;
  /** How its evidence stands. `evidence.view` has all of it. */
  stands?: EvidenceInShort | null;
  /** It merges through the queue. */
  needs_queue: boolean;
  /** How its commits will be put on the branch. */
  method: Method;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The evidence on it now, by identifier. */
  evidence: (string)[];
  /** Which of the reviews you may set aside. */
  may_set_aside: (number)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** What its author tried, assumed and is least sure of, and what people said about it. */
  unsure: (AuthorDoubt)[];
  /** Criteria of its tickets that no evidence addresses, and that the author did not mention. */
  unaddressed: (Unaddressed)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Takes what is new on the target branch into the branch of a pull request, with a commit that joins the two. */
  "pulls.catch_up": { input: {
  pull: number;
}; output: {
  /** The last commit of the pull request now. */
  head: Oid;
} };
  /** The files a pull request changes, most worth reading first, or only what changed since one of its versions. */
  "pulls.changes": { input: {
  pull: number;
  /** Only what changed after this version, such as the one that a review was about. */
  since?: number | null;
}; output: {
  /** The last commit of the pull request. */
  head: Oid;
  /** The commit on the target branch that the files are compared with. With `since`, the last commit of that version. */
  from?: Oid | null;
  /** Most worth reading first: critical code, then by what a file is for. */
  files: (Changed)[];
  /** How many files changed in all, if not all are listed. */
  total: number;
  moved: (MovedLines)[];
  /** With `since`: what came from the target branch meanwhile could not be told apart in these files, so some of it may be shown too. */
  mixed: (string)[];
} };
  /** How each check settled on exactly what this pull request would leave on its target branch, and which ones are required. */
  "pulls.checks": { input: {
  pull: number;
}; output: {
  /** All the files as they would be on the target branch, or as they were when it merged. Absent while the two sides do not go together. */
  tree?: Oid | null;
  /** Where the target branch was for that. */
  onto?: Oid | null;
  checks: (PullCheck)[];
} };
  /** Closes a pull request without merging it. It can be reopened while its branch exists. */
  "pulls.close": { input: {
  pull: number;
}; output: {
  pull: PullRequest;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. */
  verdict: string;
  /** How its evidence stands. `evidence.view` has all of it. */
  stands?: EvidenceInShort | null;
  /** It merges through the queue. */
  needs_queue: boolean;
  /** How its commits will be put on the branch. */
  method: Method;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The evidence on it now, by identifier. */
  evidence: (string)[];
  /** Which of the reviews you may set aside. */
  may_set_aside: (number)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** What its author tried, assumed and is least sure of, and what people said about it. */
  unsure: (AuthorDoubt)[];
  /** Criteria of its tickets that no evidence addresses, and that the author did not mention. */
  unaddressed: (Unaddressed)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Comments on a pull request, or on some of its lines, perhaps with what they should be instead. To reply, use chat.post with thread: and the comment's identifier. */
  "pulls.comment": { input: {
  pull: number;
  /** Markdown. */
  text?: string;
  /** The lines it is about. The whole pull request, if left out. */
  on?: ChangedLinesAt | null;
  /** What those lines should be instead. It can be applied with one action. */
  suggestion?: string | null;
  /** For programs and agents: what you report on, such as `coverage`. Reporting on it again changes your earlier comment and does not add another. */
  topic?: string | null;
}; output: {
  pull: number;
  repo: string;
  /** The identifier of the message that began it. */
  id: string;
  by: Author;
  /** Written by a person on screen, and not by an agent or a program. */
  by_person: boolean;
  /** Milliseconds since 1970. */
  at: number;
  on?: ChangedLinesAt | null;
  /** Where the file was at that time, for lines as they were before the change. */
  base?: Oid | null;
  /** What those lines should be instead. */
  suggestion?: string | null;
  origin: Origin;
  /** The commit that took the suggestion. */
  applied?: Oid | null;
  /** What a program reports about here. It has one comment for each, and changes it. */
  topic?: string | null;
  /** How often it was changed since. */
  updates: number;
  /** The person who thought it worth everyone's attention. */
  promoted?: Author | null;
  resolved?: ThreadResolved | null;
} };
  /** The commits of a pull request that its target branch does not have, oldest first. */
  "pulls.commits": { input: {
  pull: number;
}; output: {
  /** Oldest first, 500 at most. */
  commits: (Brought)[];
} };
  /** What a pull request and its target branch both changed in ways that do not go together, and which merged pull requests that comes from. */
  "pulls.conflicts": { input: {
  pull: number;
}; output: {
  /** The last commit of each side that this is about. Give both back when settling it. */
  head: Oid;
  onto?: Oid | null;
  conflicts: (PullConflict)[];
} };
  /** Proposes the commits of a branch for another branch. Say what was asked and what changes, or link the ticket. */
  "pulls.create": { input: {
  /** The repository the change goes into, by name or identifier. */
  repo: string;
  /** The branch with the change. */
  branch: string;
  /** The repository that branch is in, if it is a fork. */
  from_repo?: string | null;
  /** The branch it goes into. The default branch if left out. */
  into?: string | null;
  title: string;
  description?: string;
  /** Tickets that are done when this merges. */
  closes?: (string)[];
  /** Pull requests that have to merge first. */
  after?: (number)[];
  /** Not ready for review yet. */
  draft?: boolean;
  /** What you tried and gave up, assumed, and are least sure of. An agent has to say this before its pull request can be reviewed. Give empty lists if there is nothing to say. */
  unsure?: Unsure | null;
}; output: {
  pull: PullRequest;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. */
  verdict: string;
  /** How its evidence stands. `evidence.view` has all of it. */
  stands?: EvidenceInShort | null;
  /** It merges through the queue. */
  needs_queue: boolean;
  /** How its commits will be put on the branch. */
  method: Method;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The evidence on it now, by identifier. */
  evidence: (string)[];
  /** Which of the reviews you may set aside. */
  may_set_aside: (number)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** What its author tried, assumed and is least sure of, and what people said about it. */
  unsure: (AuthorDoubt)[];
  /** Criteria of its tickets that no evidence addresses, and that the author did not mention. */
  unaddressed: (Unaddressed)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** The lines of one file that a pull request changes, or only what changed since one of its versions. */
  "pulls.diff": { input: {
  pull: number;
  /** Only what changed after this version. */
  since?: number | null;
  /** Where the file is now, or was if it is gone. */
  path: string;
  /** How many lines to show around each change. 3 if left out. */
  around?: number | null;
  /** Do not show lines where only spaces changed. */
  ignore_space?: boolean;
}; output: {
  path: string;
  moved_from?: string | null;
  /** Groups of lines that changed, each with some around it. Absent if the file is not text or too large. */
  parts?: ((Line)[])[] | null;
  /** Not all changed lines are here. */
  cut: boolean;
} };
  /** Changes what a pull request says, the branch it goes into, the tickets it closes, or what it waits for. Leave out what stays. Sending the description again confirms that it fits the latest commits. */
  "pulls.edit": { input: {
  pull: number;
  title?: string | null;
  description?: string | null;
  into?: string | null;
  closes?: (string)[] | null;
  /** Pull requests that have to merge first. */
  after?: (number)[] | null;
}; output: {
  pull: PullRequest;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. */
  verdict: string;
  /** How its evidence stands. `evidence.view` has all of it. */
  stands?: EvidenceInShort | null;
  /** It merges through the queue. */
  needs_queue: boolean;
  /** How its commits will be put on the branch. */
  method: Method;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The evidence on it now, by identifier. */
  evidence: (string)[];
  /** Which of the reviews you may set aside. */
  may_set_aside: (number)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** What its author tried, assumed and is least sure of, and what people said about it. */
  unsure: (AuthorDoubt)[];
  /** Criteria of its tickets that no evidence addresses, and that the author did not mention. */
  unaddressed: (Unaddressed)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** One pull request: what it is for, its reviews, and everything it still needs before it can merge. */
  "pulls.get": { input: {
  pull: number;
}; output: {
  pull: PullRequest;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. */
  verdict: string;
  /** How its evidence stands. `evidence.view` has all of it. */
  stands?: EvidenceInShort | null;
  /** It merges through the queue. */
  needs_queue: boolean;
  /** How its commits will be put on the branch. */
  method: Method;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The evidence on it now, by identifier. */
  evidence: (string)[];
  /** Which of the reviews you may set aside. */
  may_set_aside: (number)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** What its author tried, assumed and is least sure of, and what people said about it. */
  unsure: (AuthorDoubt)[];
  /** Criteria of its tickets that no evidence addresses, and that the author did not mention. */
  unaddressed: (Unaddressed)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Asks an agent to settle a comment, what a reviewer asked for, a failed check, missing evidence, or conflicts. What it does comes back as new commits. */
  "pulls.hand_over": { input: {
  pull: number;
  /** The agent to ask. */
  to: string;
  about: HandedOver;
  /** Anything it should know. */
  note?: string;
}; output: {
  pull: number;
  repo: string;
  /** The log position it was asked at. */
  id: number;
  about: HandedOver;
  /** The agent that was asked. */
  to: string;
  by: Author;
  /** In the words of whoever asked. */
  note: string;
  origin: Origin;
  /** The last commit at that time. */
  head: Oid;
  /** Milliseconds since 1970. */
  at: number;
  state: HandedOverState;
  /** The version that answered it. */
  version?: number | null;
} };
  /** Everything that happened to a pull request, latest first, with who did it, for whom, and through which route. */
  "pulls.history": { input: {
  pull: number;
  /** Continue before this log position, from the last one you saw. */
  before?: number | null;
}; output: (Happened)[] };
  /** Pull requests you can see, newest first: open ones, or finished ones. Narrow them by repository, author or reviewer. */
  "pulls.list": { input: {
  /** Only this repository. */
  repo?: string | null;
  /** Only by this member. */
  author?: string | null;
  /** Only those this member or team was asked to review. */
  reviewer?: Subject | null;
  /** Merged and closed ones instead of open ones. */
  finished?: boolean;
  after?: string | null;
}; output: {
  items: (Listed)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Notes for yourself that you have looked at a file as it is now. The mark goes when the file changes. */
  "pulls.mark_viewed": { input: {
  pull: number;
  path: string;
  /** What was in it, as `code.compare` names it. Absent if the pull request deletes it. */
  id?: Oid | null;
  viewed: boolean;
}; output: {
  files: (Viewed)[];
} };
  /** Merges a pull request into its branch, if nothing is missing any more. Where the branch has a merge queue, add it to that instead. */
  "pulls.merge": { input: {
  pull: number;
  /** The last commit you looked at. Refused if there are newer ones. */
  head: Oid;
  /** Merge without the approvals or evidence that are missing, for this reason. Only people whom the branch's rules name can do this. Checks cannot be skipped. */
  bypass?: string | null;
}; output: {
  pull: PullRequest;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. */
  verdict: string;
  /** How its evidence stands. `evidence.view` has all of it. */
  stands?: EvidenceInShort | null;
  /** It merges through the queue. */
  needs_queue: boolean;
  /** How its commits will be put on the branch. */
  method: Method;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The evidence on it now, by identifier. */
  evidence: (string)[];
  /** Which of the reviews you may set aside. */
  may_set_aside: (number)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** What its author tried, assumed and is least sure of, and what people said about it. */
  unsure: (AuthorDoubt)[];
  /** Criteria of its tickets that no evidence addresses, and that the author did not mention. */
  unaddressed: (Unaddressed)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Puts a comment by a program or agent among those of people, with your name on it. */
  "pulls.promote_comment": { input: {
  pull: number;
  thread: string;
  /** `false` to fold it away again. */
  on: boolean;
}; output: {
  pull: number;
  repo: string;
  /** The identifier of the message that began it. */
  id: string;
  by: Author;
  /** Written by a person on screen, and not by an agent or a program. */
  by_person: boolean;
  /** Milliseconds since 1970. */
  at: number;
  on?: ChangedLinesAt | null;
  /** Where the file was at that time, for lines as they were before the change. */
  base?: Oid | null;
  /** What those lines should be instead. */
  suggestion?: string | null;
  origin: Origin;
  /** The commit that took the suggestion. */
  applied?: Oid | null;
  /** What a program reports about here. It has one comment for each, and changes it. */
  topic?: string | null;
  /** How often it was changed since. */
  updates: number;
  /** The person who thought it worth everyone's attention. */
  promoted?: Author | null;
  resolved?: ThreadResolved | null;
} };
  /** Says that a draft is ready for review. */
  "pulls.ready": { input: {
  pull: number;
}; output: {
  pull: PullRequest;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. */
  verdict: string;
  /** How its evidence stands. `evidence.view` has all of it. */
  stands?: EvidenceInShort | null;
  /** It merges through the queue. */
  needs_queue: boolean;
  /** How its commits will be put on the branch. */
  method: Method;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The evidence on it now, by identifier. */
  evidence: (string)[];
  /** Which of the reviews you may set aside. */
  may_set_aside: (number)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** What its author tried, assumed and is least sure of, and what people said about it. */
  unsure: (AuthorDoubt)[];
  /** Criteria of its tickets that no evidence addresses, and that the author did not mention. */
  unaddressed: (Unaddressed)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Says what you think of a version without approving it or asking for changes. */
  "pulls.remark": { input: {
  pull: number;
  /** The last commit you looked at. What you say is about that version, whatever was pushed since. */
  head: Oid;
  text?: string;
}; output: {
  pull: PullRequest;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. */
  verdict: string;
  /** How its evidence stands. `evidence.view` has all of it. */
  stands?: EvidenceInShort | null;
  /** It merges through the queue. */
  needs_queue: boolean;
  /** How its commits will be put on the branch. */
  method: Method;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The evidence on it now, by identifier. */
  evidence: (string)[];
  /** Which of the reviews you may set aside. */
  may_set_aside: (number)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** What its author tried, assumed and is least sure of, and what people said about it. */
  unsure: (AuthorDoubt)[];
  /** Criteria of its tickets that no evidence addresses, and that the author did not mention. */
  unaddressed: (Unaddressed)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Ends a policy. What waits to merge because of it waits for a person again. What it said stays on record. Only a person can do this. Anyone else can propose it with `rules.propose`. */
  "pulls.remove_unattended": { input: {
  repo: string;
  id: string;
  /** Why it is not needed any more. */
  reason: string;
}; output: Record<string, never> };
  /** Opens a closed pull request again, with whatever its branch has now. */
  "pulls.reopen": { input: {
  pull: number;
}; output: {
  pull: PullRequest;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. */
  verdict: string;
  /** How its evidence stands. `evidence.view` has all of it. */
  stands?: EvidenceInShort | null;
  /** It merges through the queue. */
  needs_queue: boolean;
  /** How its commits will be put on the branch. */
  method: Method;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The evidence on it now, by identifier. */
  evidence: (string)[];
  /** Which of the reviews you may set aside. */
  may_set_aside: (number)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** What its author tried, assumed and is least sure of, and what people said about it. */
  unsure: (AuthorDoubt)[];
  /** Criteria of its tickets that no evidence addresses, and that the author did not mention. */
  unaddressed: (Unaddressed)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Says that a comment is not settled after all. */
  "pulls.reopen_thread": { input: {
  pull: number;
  /** The identifier of the message that began it. */
  thread: string;
}; output: {
  pull: number;
  repo: string;
  /** The identifier of the message that began it. */
  id: string;
  by: Author;
  /** Written by a person on screen, and not by an agent or a program. */
  by_person: boolean;
  /** Milliseconds since 1970. */
  at: number;
  on?: ChangedLinesAt | null;
  /** Where the file was at that time, for lines as they were before the change. */
  base?: Oid | null;
  /** What those lines should be instead. */
  suggestion?: string | null;
  origin: Origin;
  /** The commit that took the suggestion. */
  applied?: Oid | null;
  /** What a program reports about here. It has one comment for each, and changes it. */
  topic?: string | null;
  /** How often it was changed since. */
  updates: number;
  /** The person who thought it worth everyone's attention. */
  promoted?: Author | null;
  resolved?: ThreadResolved | null;
} };
  /** Says what has to change first. If you have write access, this holds up the merge until you approve or someone who manages the repository sets it aside. */
  "pulls.request_changes": { input: {
  pull: number;
  /** The last commit you looked at. What you say is about that version, whatever was pushed since. */
  head: Oid;
  text?: string;
}; output: {
  pull: PullRequest;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. */
  verdict: string;
  /** How its evidence stands. `evidence.view` has all of it. */
  stands?: EvidenceInShort | null;
  /** It merges through the queue. */
  needs_queue: boolean;
  /** How its commits will be put on the branch. */
  method: Method;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The evidence on it now, by identifier. */
  evidence: (string)[];
  /** Which of the reviews you may set aside. */
  may_set_aside: (number)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** What its author tried, assumed and is least sure of, and what people said about it. */
  unsure: (AuthorDoubt)[];
  /** Criteria of its tickets that no evidence addresses, and that the author did not mention. */
  unaddressed: (Unaddressed)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** What agents were asked to settle on a pull request, and what came of it. */
  "pulls.requests": { input: {
  pull: number;
}; output: {
  /** Oldest first. */
  requests: (Handoff)[];
} };
  /** Says that a comment and its replies are settled. */
  "pulls.resolve_thread": { input: {
  pull: number;
  /** The identifier of the message that began it. */
  thread: string;
}; output: {
  pull: number;
  repo: string;
  /** The identifier of the message that began it. */
  id: string;
  by: Author;
  /** Written by a person on screen, and not by an agent or a program. */
  by_person: boolean;
  /** Milliseconds since 1970. */
  at: number;
  on?: ChangedLinesAt | null;
  /** Where the file was at that time, for lines as they were before the change. */
  base?: Oid | null;
  /** What those lines should be instead. */
  suggestion?: string | null;
  origin: Origin;
  /** The commit that took the suggestion. */
  applied?: Oid | null;
  /** What a program reports about here. It has one comment for each, and changes it. */
  topic?: string | null;
  /** How often it was changed since. */
  updates: number;
  /** The person who thought it worth everyone's attention. */
  promoted?: Author | null;
  resolved?: ThreadResolved | null;
} };
  /** Opens a pull request that takes back what a merged one did, and nothing that came after it. Say why. */
  "pulls.revert": { input: {
  pull: number;
  /** Why it has to go. The new pull request says so. */
  reason: string;
}; output: {
  pull: PullRequest;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. */
  verdict: string;
  /** How its evidence stands. `evidence.view` has all of it. */
  stands?: EvidenceInShort | null;
  /** It merges through the queue. */
  needs_queue: boolean;
  /** How its commits will be put on the branch. */
  method: Method;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The evidence on it now, by identifier. */
  evidence: (string)[];
  /** Which of the reviews you may set aside. */
  may_set_aside: (number)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** What its author tried, assumed and is least sure of, and what people said about it. */
  unsure: (AuthorDoubt)[];
  /** Criteria of its tickets that no evidence addresses, and that the author did not mention. */
  unaddressed: (Unaddressed)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Adds what you tried and gave up, what you assumed because nobody had said, and what you are least sure of. People see your assumptions first, and confirm or correct them. */
  "pulls.say_unsure": { input: {
  pull: number;
  /** What was tried and given up, and why. */
  tried?: (string)[];
  /** What was assumed about what people want, where nobody had said. */
  assumed?: (string)[];
  /** What is most likely to be wrong, or was hardest to check. */
  least_sure?: (string)[];
  /** Numbers of those you take back. Only your own, and only while nobody has answered them. */
  remove?: (number)[];
}; output: {
  pull: PullRequest;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. */
  verdict: string;
  /** How its evidence stands. `evidence.view` has all of it. */
  stands?: EvidenceInShort | null;
  /** It merges through the queue. */
  needs_queue: boolean;
  /** How its commits will be put on the branch. */
  method: Method;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The evidence on it now, by identifier. */
  evidence: (string)[];
  /** Which of the reviews you may set aside. */
  may_set_aside: (number)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** What its author tried, assumed and is least sure of, and what people said about it. */
  unsure: (AuthorDoubt)[];
  /** Criteria of its tickets that no evidence addresses, and that the author did not mention. */
  unaddressed: (Unaddressed)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Makes a review stop counting, with a reason. Reviewers can do this with their own, and those who manage the repository with any. If an agent asked for changes, anyone whose approval would count can too. */
  "pulls.set_aside_review": { input: {
  pull: number;
  review: number;
  reason: string;
}; output: {
  pull: PullRequest;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. */
  verdict: string;
  /** How its evidence stands. `evidence.view` has all of it. */
  stands?: EvidenceInShort | null;
  /** It merges through the queue. */
  needs_queue: boolean;
  /** How its commits will be put on the branch. */
  method: Method;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The evidence on it now, by identifier. */
  evidence: (string)[];
  /** Which of the reviews you may set aside. */
  may_set_aside: (number)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** What its author tried, assumed and is least sure of, and what people said about it. */
  unsure: (AuthorDoubt)[];
  /** Criteria of its tickets that no evidence addresses, and that the author did not mention. */
  unaddressed: (Unaddressed)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Hands each review a team is asked for to its members who have the fewest waiting. */
  "pulls.set_team_reviews": { input: {
  team: string;
  /** How many members review each pull request. `0` leaves it to the team as a whole. */
  each: number;
  /** Members who are not chosen for now. */
  skip: (string)[];
}; output: {
  team: string;
  /** How many members review each pull request. `0` leaves it to the team as a whole. */
  each: number;
  /** Members who are not chosen for now. */
  skip: (string)[];
} };
  /** Lets changes merge with no person involved, within limits on what they touch, how large and risky they are, their evidence, and who made them. It takes away nothing that the branch asks for. Try it first: a preview says what it means. Only a person can set it. Anyone else can propose it with `rules.propose`. */
  "pulls.set_unattended": { input: {
  repo: string;
  /** The policy to change. A new one, if left out. */
  id?: string | null;
  policy: UnattendedRule;
  /** Why, for whoever wonders how a change got in. */
  reason: string;
}; output: {
  policy: UnattendedPolicy;
  tried: UnattendedTried;
} };
  /** Says whether something the author assumed is right. The ticket then says so too, and a correction becomes one of its acceptance criteria and sends the pull request back to its author. Takes a person who can write to the ticket. */
  "pulls.settle_assumption": { input: {
  pull: number;
  /** The number of the assumption. */
  n?: number | null;
  /** Instead of a number: a criterion that no evidence addresses. Confirming says that it may stay open. */
  about?: CriterionOf | null;
  /** What holds instead. Leave it out if the assumption is right. */
  correction?: string | null;
  /** The ticket that is to say so. Needed only if the pull request finishes several. */
  ticket?: string | null;
}; output: {
  pull: PullRequest;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. */
  verdict: string;
  /** How its evidence stands. `evidence.view` has all of it. */
  stands?: EvidenceInShort | null;
  /** It merges through the queue. */
  needs_queue: boolean;
  /** How its commits will be put on the branch. */
  method: Method;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The evidence on it now, by identifier. */
  evidence: (string)[];
  /** Which of the reviews you may set aside. */
  may_set_aside: (number)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** What its author tried, assumed and is least sure of, and what people said about it. */
  unsure: (AuthorDoubt)[];
  /** Criteria of its tickets that no evidence addresses, and that the author did not mention. */
  unaddressed: (Unaddressed)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Decides what each file in conflict should have in it, and commits that to the pull request's branch, joined with the target branch. */
  "pulls.settle_conflicts": { input: {
  pull: number;
  /** Both as `pulls.conflicts` gave them. Refused if either side moved since. */
  head: Oid;
  onto: Oid;
  /** An answer for every conflict. */
  files: (SettledFile)[];
}; output: {
  /** The last commit of the pull request now. */
  head: Oid;
} };
  /** The pull requests that build on each other around one of them, in the order in which they have to merge. */
  "pulls.stack": { input: {
  pull: number;
}; output: {
  /** From the lowest up. One layer if nothing is stacked. */
  layers: (Layer)[];
} };
  /** People who own or know the files a pull request changes and are not too busy with other reviews, with the reasons. */
  "pulls.suggest_reviewers": { input: {
  pull: number;
}; output: {
  /** Best first, 5 at most. */
  reviewers: (SuggestedReviewer)[];
} };
  /** Tells an agent that it does not have to settle this any more. */
  "pulls.take_back": { input: {
  pull: number;
  request: number;
}; output: {
  pull: number;
  repo: string;
  /** The log position it was asked at. */
  id: number;
  about: HandedOver;
  /** The agent that was asked. */
  to: string;
  by: Author;
  /** In the words of whoever asked. */
  note: string;
  origin: Origin;
  /** The last commit at that time. */
  head: Oid;
  /** Milliseconds since 1970. */
  at: number;
  state: HandedOverState;
  /** The version that answered it. */
  version?: number | null;
} };
  /** Whether a team hands reviews to its members by itself, and to how many. */
  "pulls.team_reviews": { input: {
  team: string;
}; output: {
  team: string;
  /** How many members review each pull request. `0` leaves it to the team as a whole. */
  each: number;
  /** Members who are not chosen for now. */
  skip: (string)[];
} };
  /** What is known about each comment on a pull request: its lines, its suggestion, and whether it is settled. The words are in chat.read, with pull: and the number. */
  "pulls.threads": { input: {
  pull: number;
}; output: {
  /** Oldest first. */
  threads: (PullThreadView)[];
} };
  /** Puts the pull request together with its target branch as that is now, so that checks run on exactly what would land. */
  "pulls.try_merge": { input: {
  pull: number;
}; output: {
  pull: PullRequest;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. */
  verdict: string;
  /** How its evidence stands. `evidence.view` has all of it. */
  stands?: EvidenceInShort | null;
  /** It merges through the queue. */
  needs_queue: boolean;
  /** How its commits will be put on the branch. */
  method: Method;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The evidence on it now, by identifier. */
  evidence: (string)[];
  /** Which of the reviews you may set aside. */
  may_set_aside: (number)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** What its author tried, assumed and is least sure of, and what people said about it. */
  unsure: (AuthorDoubt)[];
  /** Criteria of its tickets that no evidence addresses, and that the author did not mention. */
  unaddressed: (Unaddressed)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** What a policy for merging without a person would have done with the latest pull requests that merged, and what it means to turn it on. It changes nothing. */
  "pulls.try_unattended": { input: {
  repo: string;
  policy: UnattendedRule;
}; output: {
  /** What this means, in plain words, the most serious first. */
  consequences: (string)[];
  /** The latest pull requests that merged into these branches, latest first. */
  past: (UnattendedPast)[];
  /** How many of those would have merged by themselves. */
  would: number;
  /** How many of those that would have were taken back later. */
  reverted: number;
} };
  /** The policies of a repository that let changes merge with no person involved. There are none to begin with. */
  "pulls.unattended": { input: {
  repo: string;
}; output: {
  items: (UnattendedPolicy)[];
  can_manage: boolean;
} };
  /** Says that a pull request is not ready after all. It leaves the merge queue if it is in it. */
  "pulls.unready": { input: {
  pull: number;
}; output: {
  pull: PullRequest;
  /** How many tickets and pull requests it is linked to that you cannot see. */
  hidden_links: number;
  /** What is still needed before it can merge. Empty when nothing is, or when it is finished. */
  needed: (Needed)[];
  /** Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. */
  verdict: string;
  /** How its evidence stands. `evidence.view` has all of it. */
  stands?: EvidenceInShort | null;
  /** It merges through the queue. */
  needs_queue: boolean;
  /** How its commits will be put on the branch. */
  method: Method;
  /** Approvals, and whether they count. */
  approvals: (Counted)[];
  /** Reviews, oldest first. */
  reviews: (Review)[];
  /** The evidence on it now, by identifier. */
  evidence: (string)[];
  /** Which of the reviews you may set aside. */
  may_set_aside: (number)[];
  /** The description was written for an earlier version. */
  description_is_old: boolean;
  /** What its author tried, assumed and is least sure of, and what people said about it. */
  unsure: (AuthorDoubt)[];
  /** Criteria of its tickets that no evidence addresses, and that the author did not mention. */
  unaddressed: (Unaddressed)[];
  /** The commits come from outside and nobody has accepted them. */
  untrusted: boolean;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Pull requests that take this one back. */
  reverted_by: (number)[];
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
  /** Which files of a pull request you have marked as viewed, and what was in them then. */
  "pulls.viewed": { input: {
  pull: number;
}; output: {
  files: (Viewed)[];
} };
  /** What each policy for merging without a person says about a pull request, and why it does not cover it. */
  "pulls.why_unattended": { input: {
  pull: number;
}; output: {
  /** Someone wants a person to merge it, so no policy does. */
  by_hand: boolean;
  policies: (UnattendedJudged)[];
} };
  /** Puts a pull request in line to merge, once nothing else is missing. It is tested exactly as it will land, together with everything ahead of it. */
  "queue.add": { input: {
  pull: number;
  /** The last commit you looked at. Refused if there are newer ones. */
  head: Oid;
  /** Also queue the pull requests that this one builds on. All of them land in one move, or none. */
  stack?: boolean;
  /** Merge without the approvals or evidence that are missing, for this reason. Only people whom the branch's rules name can do this. It is tested all the same. */
  bypass?: string | null;
}; output: {
  entry: QueueEntry;
  pulls: (QueuePull)[];
  /** Its place in line, from 1. Absent once it is out. */
  place?: number | null;
  /** Why it is where it is. */
  why: string;
  /** When it should merge, in milliseconds since 1970, if everything passes and tests take as long as they usually do. Absent while nobody can tell. */
  expected?: number | null;
  /** Every test it was in, oldest first, and those that looked for the cause of its failure. */
  tests: (QueueTestShown)[];
  /** How many times it had to leave before because a check failed or took too long, with the same contents of its own. */
  failed_before: number;
  /** After how many times it is refused until its contents change. */
  limit?: number | null;
  /** Why it cannot be queued again with these contents, if it cannot. `queue.allow_try` lets it. */
  too_often?: string | null;
  /** Tests that failed before and kept it out because they were not tried again, by name, the first 20. They have to pass, or `queue.let_cases_go` accepts that they are gone. */
  lost: (string)[];
} };
  /** Lets a pull request into the merge queue once more although it failed too often with the same contents, for example because the machines that run checks had failed. If that try fails too, it is refused again. */
  "queue.allow_try": { input: {
  pull: number;
  /** Kept on record. */
  reason: string;
}; output: {
  pull: number;
  /** The commit it can be queued at. */
  head: Oid;
} };
  /** One entry of a merge queue: where it stands and why, every test it was in, and everything that happened to it. */
  "queue.entry": { input: {
  /** The entry, by identifier. */
  entry?: string | null;
  /** Or the latest entry of this pull request. */
  pull?: number | null;
}; output: {
  entry: QueueEntry;
  pulls: (QueuePull)[];
  /** Its place in line, from 1. Absent once it is out. */
  place?: number | null;
  /** Why it is where it is. */
  why: string;
  /** When it should merge, in milliseconds since 1970, if everything passes and tests take as long as they usually do. Absent while nobody can tell. */
  expected?: number | null;
  /** Every test it was in, oldest first, and those that looked for the cause of its failure. */
  tests: (QueueTestShown)[];
  /** How many times it had to leave before because a check failed or took too long, with the same contents of its own. */
  failed_before: number;
  /** After how many times it is refused until its contents change. */
  limit?: number | null;
  /** Why it cannot be queued again with these contents, if it cannot. `queue.allow_try` lets it. */
  too_often?: string | null;
  /** Tests that failed before and kept it out because they were not tried again, by name, the first 20. They have to pass, or `queue.let_cases_go` accepts that they are gone. */
  lost: (string)[];
} };
  /** Merges nothing through the queue until a time you set. Testing goes on, so whatever passed merges when the freeze ends. Freezing again while it lasts changes its end, which only a person can do if an agent is involved. A freeze by an agent ends after a day at most, unless the settings say otherwise, and only a person can let an agent set another within a day of it. */
  "queue.freeze": { input: {
  repo: string;
  branch?: string | null;
  /** Milliseconds since 1970, at most 90 days from now. For an agent, at most as far away as the settings allow, which is a day unless a person changed it. */
  until: number;
  /** Everyone who has something in line sees this. */
  reason: string;
}; output: {
  repo: string;
  repo_name: string;
  branch: string;
  /** The branch changes only through the queue. */
  required: boolean;
  /** The checks that have to pass. */
  checks: (string)[];
  settings: QueueSettings;
  paused?: QueueHalt | null;
  frozen?: QueueHalt | null;
  /** Until then no agent can pause it or freeze its merges, because one did so. Absent if they can. */
  agents_from?: number | null;
  /** Everyone in line, the first to merge first. */
  entries: (QueueRow)[];
  /** What is being tested, in the same order. */
  tests: (QueueTestShown)[];
  /** The latest that merged or left. */
  recent: (QueueRow)[];
  /** How long a test usually takes, in milliseconds. */
  usual?: number | null;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** The merge queue of a branch: who is in line and why, what is being tested on top of what, when each should merge, and what happened last. */
  "queue.get": { input: {
  /** The repository, by name or identifier. */
  repo: string;
  /** The default branch if left out. */
  branch?: string | null;
}; output: {
  repo: string;
  repo_name: string;
  branch: string;
  /** The branch changes only through the queue. */
  required: boolean;
  /** The checks that have to pass. */
  checks: (string)[];
  settings: QueueSettings;
  paused?: QueueHalt | null;
  frozen?: QueueHalt | null;
  /** Until then no agent can pause it or freeze its merges, because one did so. Absent if they can. */
  agents_from?: number | null;
  /** Everyone in line, the first to merge first. */
  entries: (QueueRow)[];
  /** What is being tested, in the same order. */
  tests: (QueueTestShown)[];
  /** The latest that merged or left. */
  recent: (QueueRow)[];
  /** How long a test usually takes, in milliseconds. */
  usual?: number | null;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** What merged through a queue and what left it, newest first, with the reasons. */
  "queue.history": { input: {
  repo: string;
  branch?: string | null;
  after?: string | null;
}; output: {
  items: (QueueRow)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Lets an agent pause the queue or freeze its merges once more, though one did so within the last day. Only a person who manages the repository can do this. */
  "queue.let_agents_pause": { input: {
  /** The repository, by name or identifier. */
  repo: string;
  /** The default branch if left out. */
  branch?: string | null;
}; output: {
  repo: string;
  repo_name: string;
  branch: string;
  /** The branch changes only through the queue. */
  required: boolean;
  /** The checks that have to pass. */
  checks: (string)[];
  settings: QueueSettings;
  paused?: QueueHalt | null;
  frozen?: QueueHalt | null;
  /** Until then no agent can pause it or freeze its merges, because one did so. Absent if they can. */
  agents_from?: number | null;
  /** Everyone in line, the first to merge first. */
  entries: (QueueRow)[];
  /** What is being tested, in the same order. */
  tests: (QueueTestShown)[];
  /** The latest that merged or left. */
  recent: (QueueRow)[];
  /** How long a test usually takes, in milliseconds. */
  usual?: number | null;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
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
  repo: string;
  branch?: string | null;
  /** How many days back, from 1 to 90. 14 if left out. */
  days?: number | null;
}; output: {
  /** Milliseconds since 1970. */
  since: number;
  all: QueueTotals;
  /** The same for each day, oldest first. Days begin at midnight UTC. */
  days: (QueueDay)[];
  causes: (QueueCauseCount)[];
  /** Checks that failed and then passed on the same contents, most often first. */
  unreliable: (QueueCheckCount)[];
} };
  /** Stops testing and merging until a time you set, or until someone resumes the queue. Everyone keeps their place, and tests that run already go on. A pause by an agent ends after a day at most, unless the settings say otherwise. Only a person can make it longer, by pausing again while it lasts, or let an agent set another within a day of it. */
  "queue.pause": { input: {
  repo: string;
  branch?: string | null;
  /** When the queue goes on by itself, in milliseconds since 1970, at most 90 days from now. An agent has to give this, at most as far away as the settings allow, which is a day unless a person changed it. Left out by a person, the pause lasts until someone ends it. */
  until?: number | null;
  /** Everyone who has something in line sees this. */
  reason: string;
}; output: {
  repo: string;
  repo_name: string;
  branch: string;
  /** The branch changes only through the queue. */
  required: boolean;
  /** The checks that have to pass. */
  checks: (string)[];
  settings: QueueSettings;
  paused?: QueueHalt | null;
  frozen?: QueueHalt | null;
  /** Until then no agent can pause it or freeze its merges, because one did so. Absent if they can. */
  agents_from?: number | null;
  /** Everyone in line, the first to merge first. */
  entries: (QueueRow)[];
  /** What is being tested, in the same order. */
  tests: (QueueTestShown)[];
  /** The latest that merged or left. */
  recent: (QueueRow)[];
  /** How long a test usually takes, in milliseconds. */
  usual?: number | null;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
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
  /** Its place afterwards. */
  to: number;
  /** How many entries have to be tested again. */
  retested: number;
} };
  /** Gives an entry another priority, or puts an urgent fix ahead of everything, for a reason. An entry passes only those with a lower priority, and each of them only so many times. */
  "queue.prioritize": { input: {
  entry: string;
  priority?: QueuePriority | null;
  /** Ahead of everything, whatever the limits. */
  urgent?: boolean | null;
  reason: string;
}; output: {
  /** Its place now, from 1. */
  place: number;
  /** Its place afterwards. */
  to: number;
  /** How many entries have to be tested again. */
  retested: number;
} };
  /** Takes an entry out of the queue. What is behind it is tested again without it. The pull request stays open. */
  "queue.remove": { input: {
  entry: string;
  /** Shown to its author. */
  reason?: string | null;
}; output: {
  entry: QueueEntry;
  pulls: (QueuePull)[];
  /** Its place in line, from 1. Absent once it is out. */
  place?: number | null;
  /** Why it is where it is. */
  why: string;
  /** When it should merge, in milliseconds since 1970, if everything passes and tests take as long as they usually do. Absent while nobody can tell. */
  expected?: number | null;
  /** Every test it was in, oldest first, and those that looked for the cause of its failure. */
  tests: (QueueTestShown)[];
  /** How many times it had to leave before because a check failed or took too long, with the same contents of its own. */
  failed_before: number;
  /** After how many times it is refused until its contents change. */
  limit?: number | null;
  /** Why it cannot be queued again with these contents, if it cannot. `queue.allow_try` lets it. */
  too_often?: string | null;
  /** Tests that failed before and kept it out because they were not tried again, by name, the first 20. They have to pass, or `queue.let_cases_go` accepts that they are gone. */
  lost: (string)[];
} };
  /** Lets a paused queue go on where it was. */
  "queue.resume": { input: {
  /** The repository, by name or identifier. */
  repo: string;
  /** The default branch if left out. */
  branch?: string | null;
}; output: {
  repo: string;
  repo_name: string;
  branch: string;
  /** The branch changes only through the queue. */
  required: boolean;
  /** The checks that have to pass. */
  checks: (string)[];
  settings: QueueSettings;
  paused?: QueueHalt | null;
  frozen?: QueueHalt | null;
  /** Until then no agent can pause it or freeze its merges, because one did so. Absent if they can. */
  agents_from?: number | null;
  /** Everyone in line, the first to merge first. */
  entries: (QueueRow)[];
  /** What is being tested, in the same order. */
  tests: (QueueTestShown)[];
  /** The latest that merged or left. */
  recent: (QueueRow)[];
  /** How long a test usually takes, in milliseconds. */
  usual?: number | null;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Sets how many entries are tested together, how long they wait for company, how often a failed check is tried again, and the other limits. Leave out what stays. Only a person can do this. Anyone else can propose it with `rules.propose`. */
  "queue.set": { input: {
  repo: string;
  branch?: string | null;
  /** The most entries tested and merged together, from 1 to 50. */
  most?: number | null;
  /** Wait until there are this many to test together. At most `most`. */
  least?: number | null;
  /** But no longer than this many minutes. At most a day. */
  wait_minutes?: number | null;
  /** How many groups are tested at the same time, from 1 to 20. */
  at_once?: number | null;
  /** How many times a failed check is tried again on the same contents, up to 10. */
  retries?: number | null;
  /** How many times later entries may go ahead of one, up to 100. */
  overtakes?: number | null;
  /** How many times a pull request can leave because a check failed or took too long, before its own contents have to change. 0 for no limit, except for those that merge with no person involved. */
  failures?: number | null;
  /** A test that takes longer than this has failed. At most a day. */
  test_minutes?: number | null;
  /** How many hours a pause or a freeze by an agent can last, up to 2160, which is 90 days. 0 so that agents cannot set one. */
  agent_hours?: number | null;
  /** Why, for whoever it affects. */
  reason: string;
}; output: {
  repo: string;
  repo_name: string;
  branch: string;
  /** The branch changes only through the queue. */
  required: boolean;
  /** The checks that have to pass. */
  checks: (string)[];
  settings: QueueSettings;
  paused?: QueueHalt | null;
  frozen?: QueueHalt | null;
  /** Until then no agent can pause it or freeze its merges, because one did so. Absent if they can. */
  agents_from?: number | null;
  /** Everyone in line, the first to merge first. */
  entries: (QueueRow)[];
  /** What is being tested, in the same order. */
  tests: (QueueTestShown)[];
  /** The latest that merged or left. */
  recent: (QueueRow)[];
  /** How long a test usually takes, in milliseconds. */
  usual?: number | null;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** Lets the queue merge again before the freeze would have ended. */
  "queue.thaw": { input: {
  /** The repository, by name or identifier. */
  repo: string;
  /** The default branch if left out. */
  branch?: string | null;
}; output: {
  repo: string;
  repo_name: string;
  branch: string;
  /** The branch changes only through the queue. */
  required: boolean;
  /** The checks that have to pass. */
  checks: (string)[];
  settings: QueueSettings;
  paused?: QueueHalt | null;
  frozen?: QueueHalt | null;
  /** Until then no agent can pause it or freeze its merges, because one did so. Absent if they can. */
  agents_from?: number | null;
  /** Everyone in line, the first to merge first. */
  entries: (QueueRow)[];
  /** What is being tested, in the same order. */
  tests: (QueueTestShown)[];
  /** The latest that merged or left. */
  recent: (QueueRow)[];
  /** How long a test usually takes, in milliseconds. */
  usual?: number | null;
  /** What you may do here: `read`, `write` or `manage`. */
  access: LevelName;
  /** Pass as `expect` when changing it, to be refused if it changed in between. */
  version: number;
} };
  /** One ticket that a team creates on a schedule: what it says, its days, the tickets it made, and why none came the last time if something has to be changed. */
  "recurring.get": { input: {
  schedule: string;
}; output: {
  id: string;
  team: string;
  title: string;
  set: unknown;
  rhythm: Rhythm;
  /** The first day, from which the rhythm is counted. */
  from: string;
  /** The next day on which a ticket is created. Days begin at midnight UTC. */
  next: string;
  /** Skip a time while the ticket before is still open. */
  wait: boolean;
  paused: boolean;
  owner: string;
  /** The tickets it made, latest first, 20 at most. */
  made: (string)[];
  /** Why no ticket came the last time, if something has to be changed first. */
  problem?: string | null;
  origin: Origin;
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
  /** Changes this one. Leave it out for a new one. */
  schedule?: string | null;
  team: string;
  title: string;
  /** What else each ticket says. */
  set?: Fields;
  rhythm: Rhythm;
  /** The first day, `YYYY-MM-DD`. Today, if left out. */
  from?: string | null;
  /** Skip a time while the ticket before is still open. */
  wait?: boolean;
  paused?: boolean;
}; output: {
  id: string;
  team: string;
  title: string;
  set: unknown;
  rhythm: Rhythm;
  /** The first day, from which the rhythm is counted. */
  from: string;
  /** The next day on which a ticket is created. Days begin at midnight UTC. */
  next: string;
  /** Skip a time while the ticket before is still open. */
  wait: boolean;
  paused: boolean;
  owner: string;
  /** The tickets it made, latest first, 20 at most. */
  made: (string)[];
  /** Why no ticket came the last time, if something has to be changed first. */
  problem?: string | null;
  origin: Origin;
} };
  /** Makes a proposed rule count from now on, exactly as you read it. Refused if its text changed since, or the rule that it changes did. */
  "rules.agree": { input: {
  proposal: string;
  /** The version of the text that you read. */
  version: number;
}; output: {
  /** Its kind, and which one, such as `branch_rule:k3f9a`. */
  id: string;
  place: Scope;
  /** Every version, the one in force last. */
  steps: (RuleStep)[];
  reads: RuleReads;
  /** Whoever can change it is asked to say why it is there, or to end it: it came without a reason, or the person who agreed to it is gone. */
  to_confirm: boolean;
  can_change: boolean;
  /** What was asked about it, the latest last. */
  questions: (RuleQuestion)[];
} };
  /** Changes the text of a proposal, or brings it up to date with the rule that it changes. Whoever looks at it has to look again. */
  "rules.amend": { input: {
  proposal: string;
  /** All of what the operation takes, as it should be now. */
  input: unknown;
  reason: string;
}; output: {
  id: string;
  place: Scope;
  /** Goes up by one with each change to the text. */
  version: number;
  /** The operation that sets it, and what it takes. */
  op: string;
  input: unknown;
  reason: string;
  /** The rule that it changes, and the version of it that the text was written for. */
  rule?: string | null;
  written_for?: number | null;
  by: Author;
  at: number;
  state: RuleProposalState;
  /** Who closed it, and what they said. */
  closed?: RuleProposalClosed | null;
  /** How it would read. */
  reads: RuleReads;
  /** How the rule that it changes reads now. */
  now?: RuleReads | null;
  /** The rule it changes is not the one it was written for any more, so nobody can agree to it before its text is brought up to date. */
  out_of_date: boolean;
  can_agree: boolean;
} };
  /** Answers someone who asked about a rule. To change the rule, do that where it is set. */
  "rules.answer": { input: {
  rule: string;
  question: string;
  text: string;
}; output: {
  /** Its kind, and which one, such as `branch_rule:k3f9a`. */
  id: string;
  place: Scope;
  /** Every version, the one in force last. */
  steps: (RuleStep)[];
  reads: RuleReads;
  /** Whoever can change it is asked to say why it is there, or to end it: it came without a reason, or the person who agreed to it is gone. */
  to_confirm: boolean;
  can_change: boolean;
  /** What was asked about it, the latest last. */
  questions: (RuleQuestion)[];
} };
  /** Says that a rule should stay as it is, and that you stand behind it from now on. For rules whose person is gone, and those that were brought in without a reason. */
  "rules.confirm": { input: {
  rule: string;
  /** Why it is there. The reason it had, if left out. */
  reason?: string | null;
}; output: {
  /** Its kind, and which one, such as `branch_rule:k3f9a`. */
  id: string;
  place: Scope;
  /** Every version, the one in force last. */
  steps: (RuleStep)[];
  reads: RuleReads;
  /** Whoever can change it is asked to say why it is there, or to end it: it came without a reason, or the person who agreed to it is gone. */
  to_confirm: boolean;
  can_change: boolean;
  /** What was asked about it, the latest last. */
  questions: (RuleQuestion)[];
} };
  /** Closes a proposal without making it a rule, with a reason. Whoever proposed it can take it back in the same way. */
  "rules.decline": { input: {
  proposal: string;
  /** Why not, for whoever proposed it. */
  reason: string;
}; output: {
  id: string;
  place: Scope;
  /** Goes up by one with each change to the text. */
  version: number;
  /** The operation that sets it, and what it takes. */
  op: string;
  input: unknown;
  reason: string;
  /** The rule that it changes, and the version of it that the text was written for. */
  rule?: string | null;
  written_for?: number | null;
  by: Author;
  at: number;
  state: RuleProposalState;
  /** Who closed it, and what they said. */
  closed?: RuleProposalClosed | null;
  /** How it would read. */
  reads: RuleReads;
  /** How the rule that it changes reads now. */
  now?: RuleReads | null;
  /** The rule it changes is not the one it was written for any more, so nobody can agree to it before its text is brought up to date. */
  out_of_date: boolean;
  can_agree: boolean;
} };
  /** A rule or a proposed rule: what it says, why, who proposed it, which person agreed, and what was asked about it. */
  "rules.get": { input: {
  /** Such as `branch_rule:k3f9a`, or the identifier of a proposal. */
  rule: string;
}; output: {
  rule?: RuleOut | null;
  proposal?: ProposalOut | null;
} };
  /** The rules that people set for organizations, teams and repositories, each in plain words with its reason, who proposed it and which person agreed. Also the rules that are proposed and bind nobody yet. */
  "rules.list": { input: {
  /** Only those that count here, such as `repo:k3f9a`. All that you can see, if left out. */
  place?: Scope | null;
}; output: {
  /** Rules that are proposed and bind nobody yet, the latest first. */
  proposed: (ProposalOut)[];
  /** Rules in force, those that need someone to confirm them first. */
  rules: (RuleOut)[];
} };
  /** Proposes a new rule, or a change to one, stricter or looser. It binds nobody until a person who may set that rule agrees to exactly this text. Until then the rule in force stays as it is. */
  "rules.propose": { input: {
  /** The operation that sets or ends such a rule, such as `code.set_rule`. */
  op: string;
  /** What that operation takes. The reason is given beside it. */
  input: unknown;
  /** What the rule is for, in words that whoever it stops can understand. */
  reason: string;
}; output: {
  id: string;
  place: Scope;
  /** Goes up by one with each change to the text. */
  version: number;
  /** The operation that sets it, and what it takes. */
  op: string;
  input: unknown;
  reason: string;
  /** The rule that it changes, and the version of it that the text was written for. */
  rule?: string | null;
  written_for?: number | null;
  by: Author;
  at: number;
  state: RuleProposalState;
  /** Who closed it, and what they said. */
  closed?: RuleProposalClosed | null;
  /** How it would read. */
  reads: RuleReads;
  /** How the rule that it changes reads now. */
  now?: RuleReads | null;
  /** The rule it changes is not the one it was written for any more, so nobody can agree to it before its text is brought up to date. */
  out_of_date: boolean;
  can_agree: boolean;
} };
  /** Asks whoever can change a rule about it. The rule stays in force meanwhile. */
  "rules.question": { input: {
  rule: string;
  /** What you do not understand about it, or why you think that it is wrong. */
  text: string;
}; output: {
  /** Its kind, and which one, such as `branch_rule:k3f9a`. */
  id: string;
  place: Scope;
  /** Every version, the one in force last. */
  steps: (RuleStep)[];
  reads: RuleReads;
  /** Whoever can change it is asked to say why it is there, or to end it: it came without a reason, or the person who agreed to it is gone. */
  to_confirm: boolean;
  can_change: boolean;
  /** What was asked about it, the latest last. */
  questions: (RuleQuestion)[];
} };
  /** Stops a run. Its cleanup steps still run. */
  "runs.cancel": { input: {
  run: string;
}; output: {
  id: string;
  /** Failures of earlier runs that this one has to try again (MQ-5). */
  cases?: (FailedCase)[];
  /** The part of a deployment that it carries out, if it was started for one. */
  deploys?: RunForDeployment | null;
  /** For a run that keeps a preview or a terminal open. */
  behind?: RunForDoor | null;
  /** For a test, which shows what the workflow would do. */
  trial?: RunTrial | null;
  workflow: string;
  version: number;
  place: Scope;
  name: string;
  state: RunState;
  /** In words, why it is where it is: what it waits for, or how it ended. */
  note: string;
  cause: RunCause;
  /** Runs about the same subject take turns (WF-11). */
  about: string;
  /** The earlier run that has to end before this one starts. */
  ahead?: string | null;
  /** The contents its checks speak about. */
  contents?: RepoContents | null;
  inputs: Record<string, unknown>;
  /** What it gives back to a run that started it. */
  output?: unknown;
  /** It succeeded, but an agent in it said that it did only a part of its work, or could not do it at all and the run went on without (FAC-11). */
  partly?: boolean;
  /** How many runs led to this one (WF-13). */
  depth: number;
  /** Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. */
  asked_by?: string | null;
  /** Who answered for its workflow when it started, or for the agent outside Plumbline that asked for it. It stays so when someone takes over, so a run always leads back to the same (G17). */
  answers?: Subject | null;
  /** Where its result will be read, if it sees only what everyone there may see (CHAT-8). */
  audience?: Scope | null;
  /** It is help for another run, and stays within what that could do (FAC-10). */
  within?: RunWithin | null;
  /** The workflows behind the run that started this one, each with its version. Whatever limits those because of who made them limits this too (CODE-18). */
  under?: ((unknown)[])[];
  /** It has executed or read untrusted content (ACC-14). */
  untrusted: boolean;
  /** It was so from its beginning, by what started it or the version it is about. Doing all of it again begins the same way, and not with what its own steps read later. */
  began_untrusted?: boolean;
  /** Its version is one that only a branch has, and not the one in force. */
  edited?: boolean;
  /** It only shows what would happen: no other workflow starts because of it. */
  rehearsal?: boolean;
  /** Any step was started, so stopping it cleans up. */
  started: boolean;
  pause?: RunPause | null;
  created_at: number;
  created_seq: number;
  started_at?: number | null;
  ended_at?: number | null;
  /** Milliseconds spent running, up to `since`. Waiting and pauses do not count. */
  worked: number;
  /** Milliseconds that its steps were ready and waited for a machine. */
  waited?: number;
  since?: number | null;
  limits: WorkflowLimits;
  /** The budgets it draws on, its own first. */
  draws: (string)[];
  /** Set aside for cleanup and not used yet, in millionths of a dollar. */
  cleanup_aside: number;
  /** Has a step run by an agent, so an emergency stop covers it. */
  has_agent: boolean;
  /** When it next looks at its own time limits. */
  alarm?: number | null;
} };
  /** The likely cause of each failed step, with the log lines, tests and changed files that support it. It is a suggestion and can be wrong. */
  "runs.explain": { input: {
  run: string;
  /** The version to look for changes since, such as where the branch began. The one before the run's own, if left out. */
  base?: string | null;
}; output: {
  /** Always true: this was worked out from signs, and nobody has confirmed it. */
  suggestion: boolean;
  causes: (LikelyCause)[];
} };
  /** The files that the steps of a run left behind, and until when each is kept. */
  "runs.files": { input: {
  run: string;
  after?: string | null;
}; output: {
  items: (Artifact)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** One run: what started it, every step with its state and output, what it cost, and the runs it led to. */
  "runs.get": { input: {
  run: string;
}; output: {
  run: Run;
  steps: (StepRun)[];
  definition: WorkflowDefinition;
  /** What it spent and what is set aside, in millionths of a dollar. */
  money?: Budget | null;
  led_to: (Run)[];
  /** The runs that led to this one, the first of them first. */
  led_by: (LedBy)[];
  /** The run read something you cannot, so what its steps put out is left out here. */
  hidden: boolean;
  /** Pass as `expect` when changing the run. */
  at: number;
} };
  /** The workflows that let an agent look at a run that failed. Start one with workflows.start, and give it the run's identifier as the input called run. */
  "runs.helpers": { input: {
  run: string;
}; output: {
  items: (Workflow)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Runs of a workflow or of a place, newest first. All that you can see, if you name neither. */
  "runs.list": { input: {
  workflow?: string | null;
  place?: Scope | null;
  /** Only those that have not ended, oldest first. */
  open?: boolean;
  after?: string | null;
}; output: {
  items: (Run)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** What a step wrote, by line. Starts at its first error if asked, and can search. */
  "runs.log": { input: {
  run: string;
  /** The step's position, from `runs.get`. */
  at: number;
  item?: number;
  /** The newest attempt if left out. */
  attempt?: number | null;
  /** The first line to show, counted from 1. */
  from?: number | null;
  /** Start a little before the first error instead, if there is one. */
  at_error?: boolean;
  /** Only lines with this text, or that fit it as a pattern with `*`. Capitals do not matter. */
  search?: string | null;
  /** At most 5000 lines. 1000 if left out. */
  limit?: number | null;
}; output: {
  lines: (LogLine)[];
  total: number;
  first_error?: number | null;
  /** Ask again from here for more. Absent when the step has ended and this was all of it. */
  next?: number | null;
  cut: boolean;
} };
  /** The tickets, pull requests, messages and other things that a run made or changed, as far as you can see them. */
  "runs.made": { input: {
  run: string;
  after?: string | null;
}; output: {
  items: (MadeByRun)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Opens a terminal in the environment of a step that has ended: the same image, code, files and services, but none of its secrets. Who opens it, and when, is recorded. */
  "runs.open_terminal": { input: {
  run: string;
  /** The step's position, from `runs.get`. */
  at: number;
  item?: number;
  /** How long it stays open. 30 if left out, and 240 at most. */
  minutes?: number | null;
  /** Runs the step's command first, so that what it left behind can be looked at. */
  command_first?: boolean;
}; output: {
  id: string;
  place: Scope;
  kind: DoorKind;
  state: DoorState;
  name: string;
  /** In words, why it was closed. */
  note: string;
  /** The run and step it was made from. */
  from: string;
  at: number;
  item: number;
  step: string;
  workflow: string;
  version: number;
  /** What the run was about, such as `pull:k3f9`. A newer preview of the same takes its place. */
  about: string;
  branch?: string | null;
  contents?: RepoContents | null;
  /** The run that keeps it open. */
  run: string;
  /** Where the step serves, for a preview. */
  port: number;
  opened_by: Author;
  created_at: number;
  created_seq: number;
  /** When it was last started. Of the same, the one that was started last stays. */
  started_seq: number;
  opened_at?: number | null;
  /** How long it stays open, in minutes. */
  minutes: number;
  until?: number | null;
  closed_at?: number | null;
  /** For a terminal: the step's command runs before anyone can type. */
  command_first?: boolean;
  /** What the item of the step stood for. */
  each?: unknown;
} };
  /** Stops a run for now. What was being done starts again when it is resumed. */
  "runs.pause": { input: {
  run: string;
}; output: {
  id: string;
  /** Failures of earlier runs that this one has to try again (MQ-5). */
  cases?: (FailedCase)[];
  /** The part of a deployment that it carries out, if it was started for one. */
  deploys?: RunForDeployment | null;
  /** For a run that keeps a preview or a terminal open. */
  behind?: RunForDoor | null;
  /** For a test, which shows what the workflow would do. */
  trial?: RunTrial | null;
  workflow: string;
  version: number;
  place: Scope;
  name: string;
  state: RunState;
  /** In words, why it is where it is: what it waits for, or how it ended. */
  note: string;
  cause: RunCause;
  /** Runs about the same subject take turns (WF-11). */
  about: string;
  /** The earlier run that has to end before this one starts. */
  ahead?: string | null;
  /** The contents its checks speak about. */
  contents?: RepoContents | null;
  inputs: Record<string, unknown>;
  /** What it gives back to a run that started it. */
  output?: unknown;
  /** It succeeded, but an agent in it said that it did only a part of its work, or could not do it at all and the run went on without (FAC-11). */
  partly?: boolean;
  /** How many runs led to this one (WF-13). */
  depth: number;
  /** Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. */
  asked_by?: string | null;
  /** Who answered for its workflow when it started, or for the agent outside Plumbline that asked for it. It stays so when someone takes over, so a run always leads back to the same (G17). */
  answers?: Subject | null;
  /** Where its result will be read, if it sees only what everyone there may see (CHAT-8). */
  audience?: Scope | null;
  /** It is help for another run, and stays within what that could do (FAC-10). */
  within?: RunWithin | null;
  /** The workflows behind the run that started this one, each with its version. Whatever limits those because of who made them limits this too (CODE-18). */
  under?: ((unknown)[])[];
  /** It has executed or read untrusted content (ACC-14). */
  untrusted: boolean;
  /** It was so from its beginning, by what started it or the version it is about. Doing all of it again begins the same way, and not with what its own steps read later. */
  began_untrusted?: boolean;
  /** Its version is one that only a branch has, and not the one in force. */
  edited?: boolean;
  /** It only shows what would happen: no other workflow starts because of it. */
  rehearsal?: boolean;
  /** Any step was started, so stopping it cleans up. */
  started: boolean;
  pause?: RunPause | null;
  created_at: number;
  created_seq: number;
  started_at?: number | null;
  ended_at?: number | null;
  /** Milliseconds spent running, up to `since`. Waiting and pauses do not count. */
  worked: number;
  /** Milliseconds that its steps were ready and waited for a machine. */
  waited?: number;
  since?: number | null;
  limits: WorkflowLimits;
  /** The budgets it draws on, its own first. */
  draws: (string)[];
  /** Set aside for cleanup and not used yet, in millionths of a dollar. */
  cleanup_aside: number;
  /** Has a step run by an agent, so an emergency stop covers it. */
  has_agent: boolean;
  /** When it next looks at its own time limits. */
  alarm?: number | null;
} };
  /** For a step whose result nobody knows, such as an interrupted call: records whether it was done, so the run can go on. */
  "runs.record_step": { input: {
  run: string;
  /** The step's position, from `runs.get`. */
  at: number;
  item?: number;
  done: boolean;
}; output: {
  id: string;
  /** Failures of earlier runs that this one has to try again (MQ-5). */
  cases?: (FailedCase)[];
  /** The part of a deployment that it carries out, if it was started for one. */
  deploys?: RunForDeployment | null;
  /** For a run that keeps a preview or a terminal open. */
  behind?: RunForDoor | null;
  /** For a test, which shows what the workflow would do. */
  trial?: RunTrial | null;
  workflow: string;
  version: number;
  place: Scope;
  name: string;
  state: RunState;
  /** In words, why it is where it is: what it waits for, or how it ended. */
  note: string;
  cause: RunCause;
  /** Runs about the same subject take turns (WF-11). */
  about: string;
  /** The earlier run that has to end before this one starts. */
  ahead?: string | null;
  /** The contents its checks speak about. */
  contents?: RepoContents | null;
  inputs: Record<string, unknown>;
  /** What it gives back to a run that started it. */
  output?: unknown;
  /** It succeeded, but an agent in it said that it did only a part of its work, or could not do it at all and the run went on without (FAC-11). */
  partly?: boolean;
  /** How many runs led to this one (WF-13). */
  depth: number;
  /** Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. */
  asked_by?: string | null;
  /** Who answered for its workflow when it started, or for the agent outside Plumbline that asked for it. It stays so when someone takes over, so a run always leads back to the same (G17). */
  answers?: Subject | null;
  /** Where its result will be read, if it sees only what everyone there may see (CHAT-8). */
  audience?: Scope | null;
  /** It is help for another run, and stays within what that could do (FAC-10). */
  within?: RunWithin | null;
  /** The workflows behind the run that started this one, each with its version. Whatever limits those because of who made them limits this too (CODE-18). */
  under?: ((unknown)[])[];
  /** It has executed or read untrusted content (ACC-14). */
  untrusted: boolean;
  /** It was so from its beginning, by what started it or the version it is about. Doing all of it again begins the same way, and not with what its own steps read later. */
  began_untrusted?: boolean;
  /** Its version is one that only a branch has, and not the one in force. */
  edited?: boolean;
  /** It only shows what would happen: no other workflow starts because of it. */
  rehearsal?: boolean;
  /** Any step was started, so stopping it cleans up. */
  started: boolean;
  pause?: RunPause | null;
  created_at: number;
  created_seq: number;
  started_at?: number | null;
  ended_at?: number | null;
  /** Milliseconds spent running, up to `since`. Waiting and pauses do not count. */
  worked: number;
  /** Milliseconds that its steps were ready and waited for a machine. */
  waited?: number;
  since?: number | null;
  limits: WorkflowLimits;
  /** The budgets it draws on, its own first. */
  draws: (string)[];
  /** Set aside for cleanup and not used yet, in millionths of a dollar. */
  cleanup_aside: number;
  /** Has a step run by an agent, so an emergency stop covers it. */
  has_agent: boolean;
  /** When it next looks at its own time limits. */
  alarm?: number | null;
} };
  /** Makes a new run like a finished one, from the start or only from what did not succeed. The first run's record does not change. */
  "runs.rerun": { input: {
  run: string;
  /** Keep the results of the steps that succeeded. */
  from_failed?: boolean;
}; output: {
  id: string;
  /** Failures of earlier runs that this one has to try again (MQ-5). */
  cases?: (FailedCase)[];
  /** The part of a deployment that it carries out, if it was started for one. */
  deploys?: RunForDeployment | null;
  /** For a run that keeps a preview or a terminal open. */
  behind?: RunForDoor | null;
  /** For a test, which shows what the workflow would do. */
  trial?: RunTrial | null;
  workflow: string;
  version: number;
  place: Scope;
  name: string;
  state: RunState;
  /** In words, why it is where it is: what it waits for, or how it ended. */
  note: string;
  cause: RunCause;
  /** Runs about the same subject take turns (WF-11). */
  about: string;
  /** The earlier run that has to end before this one starts. */
  ahead?: string | null;
  /** The contents its checks speak about. */
  contents?: RepoContents | null;
  inputs: Record<string, unknown>;
  /** What it gives back to a run that started it. */
  output?: unknown;
  /** It succeeded, but an agent in it said that it did only a part of its work, or could not do it at all and the run went on without (FAC-11). */
  partly?: boolean;
  /** How many runs led to this one (WF-13). */
  depth: number;
  /** Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. */
  asked_by?: string | null;
  /** Who answered for its workflow when it started, or for the agent outside Plumbline that asked for it. It stays so when someone takes over, so a run always leads back to the same (G17). */
  answers?: Subject | null;
  /** Where its result will be read, if it sees only what everyone there may see (CHAT-8). */
  audience?: Scope | null;
  /** It is help for another run, and stays within what that could do (FAC-10). */
  within?: RunWithin | null;
  /** The workflows behind the run that started this one, each with its version. Whatever limits those because of who made them limits this too (CODE-18). */
  under?: ((unknown)[])[];
  /** It has executed or read untrusted content (ACC-14). */
  untrusted: boolean;
  /** It was so from its beginning, by what started it or the version it is about. Doing all of it again begins the same way, and not with what its own steps read later. */
  began_untrusted?: boolean;
  /** Its version is one that only a branch has, and not the one in force. */
  edited?: boolean;
  /** It only shows what would happen: no other workflow starts because of it. */
  rehearsal?: boolean;
  /** Any step was started, so stopping it cleans up. */
  started: boolean;
  pause?: RunPause | null;
  created_at: number;
  created_seq: number;
  started_at?: number | null;
  ended_at?: number | null;
  /** Milliseconds spent running, up to `since`. Waiting and pauses do not count. */
  worked: number;
  /** Milliseconds that its steps were ready and waited for a machine. */
  waited?: number;
  since?: number | null;
  limits: WorkflowLimits;
  /** The budgets it draws on, its own first. */
  draws: (string)[];
  /** Set aside for cleanup and not used yet, in millionths of a dollar. */
  cleanup_aside: number;
  /** Has a step run by an agent, so an emergency stop covers it. */
  has_agent: boolean;
  /** When it next looks at its own time limits. */
  alarm?: number | null;
} };
  /** Lets a paused run go on from where it was. If something else keeps it paused too, it goes on once that is gone, and the answer says what it is. */
  "runs.resume": { input: {
  run: string;
}; output: {
  id: string;
  /** Failures of earlier runs that this one has to try again (MQ-5). */
  cases?: (FailedCase)[];
  /** The part of a deployment that it carries out, if it was started for one. */
  deploys?: RunForDeployment | null;
  /** For a run that keeps a preview or a terminal open. */
  behind?: RunForDoor | null;
  /** For a test, which shows what the workflow would do. */
  trial?: RunTrial | null;
  workflow: string;
  version: number;
  place: Scope;
  name: string;
  state: RunState;
  /** In words, why it is where it is: what it waits for, or how it ended. */
  note: string;
  cause: RunCause;
  /** Runs about the same subject take turns (WF-11). */
  about: string;
  /** The earlier run that has to end before this one starts. */
  ahead?: string | null;
  /** The contents its checks speak about. */
  contents?: RepoContents | null;
  inputs: Record<string, unknown>;
  /** What it gives back to a run that started it. */
  output?: unknown;
  /** It succeeded, but an agent in it said that it did only a part of its work, or could not do it at all and the run went on without (FAC-11). */
  partly?: boolean;
  /** How many runs led to this one (WF-13). */
  depth: number;
  /** Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. */
  asked_by?: string | null;
  /** Who answered for its workflow when it started, or for the agent outside Plumbline that asked for it. It stays so when someone takes over, so a run always leads back to the same (G17). */
  answers?: Subject | null;
  /** Where its result will be read, if it sees only what everyone there may see (CHAT-8). */
  audience?: Scope | null;
  /** It is help for another run, and stays within what that could do (FAC-10). */
  within?: RunWithin | null;
  /** The workflows behind the run that started this one, each with its version. Whatever limits those because of who made them limits this too (CODE-18). */
  under?: ((unknown)[])[];
  /** It has executed or read untrusted content (ACC-14). */
  untrusted: boolean;
  /** It was so from its beginning, by what started it or the version it is about. Doing all of it again begins the same way, and not with what its own steps read later. */
  began_untrusted?: boolean;
  /** Its version is one that only a branch has, and not the one in force. */
  edited?: boolean;
  /** It only shows what would happen: no other workflow starts because of it. */
  rehearsal?: boolean;
  /** Any step was started, so stopping it cleans up. */
  started: boolean;
  pause?: RunPause | null;
  created_at: number;
  created_seq: number;
  started_at?: number | null;
  ended_at?: number | null;
  /** Milliseconds spent running, up to `since`. Waiting and pauses do not count. */
  worked: number;
  /** Milliseconds that its steps were ready and waited for a machine. */
  waited?: number;
  since?: number | null;
  limits: WorkflowLimits;
  /** The budgets it draws on, its own first. */
  draws: (string)[];
  /** Set aside for cleanup and not used yet, in millionths of a dollar. */
  cleanup_aside: number;
  /** Has a step run by an agent, so an emergency stop covers it. */
  has_agent: boolean;
  /** When it next looks at its own time limits. */
  alarm?: number | null;
} };
  /** The answer to a question you asked, as far as it is known, with the sources of everything it says. */
  "search.answer": { input: {
  /** The identifier that asking gave. */
  question: string;
}; output: {
  id: string;
  question: string;
  /** The object you were looking at when you asked. */
  about?: string | null;
  /** Milliseconds since 1970. */
  at: number;
  state: AnswerState;
  /** What was searched for. */
  searches: (string)[];
  answer: (AnswerPart)[];
  sources: (AnswerSource)[];
  /** Parts are left out, because you cannot read what they rest on any more. */
  withheld: boolean;
} };
  /** Asks a question in plain language about anything you can read, such as why something was changed. A model answers from what it finds, with its sources, or says that they do not answer it. Read the answer with search.answer. */
  "search.ask": { input: {
  /** The question, as you would ask a colleague. */
  question: string;
  /** The object you are looking at, such as `ticket:k3f9`. It is the first source, so you can ask about "this". */
  about?: string | null;
}; output: {
  id: string;
  question: string;
  /** The object you were looking at when you asked. */
  about?: string | null;
  /** Milliseconds since 1970. */
  at: number;
  state: AnswerState;
  /** What was searched for. */
  searches: (string)[];
  answer: (AnswerPart)[];
  sources: (AnswerSource)[];
  /** Parts are left out, because you cannot read what they rest on any more. */
  withheld: boolean;
} };
  /** Finds tickets, pull requests, documents, runs, people and everything else that you can read, by their words. What is written now is found within a minute. */
  "search.find": { input: {
  /** Words to look for. Each has to be there, or be the beginning of a word there. Words in quotes have to be there exactly so. Can be empty, to see the latest that the filters let by. */
  text?: string;
  /** Only these kinds, such as `ticket` or `pull`. All kinds if left out. */
  kinds?: (string)[];
  /** Only in this place, such as `team:core` or `repo:k3f9`. */
  place?: Scope | null;
  /** Only what this member made or works on. */
  who?: string | null;
  /** Only what is still open, or only what is closed. */
  open?: boolean | null;
  /** Only what changed since this time, in milliseconds since 1970. */
  since?: number | null;
  /** The object you are looking at, such as `ticket:k3f9`. Up to 5 things that are directly connected to it come first, if they fit. Everything else that fits is still found. */
  about?: string | null;
  /** From the previous page. Everything else has to be the same as it was there. */
  after?: string | null;
  /** How many at most, up to 50. 20 if left out. */
  limit?: number | null;
}; output: {
  /** Best first: those with every word in the title, then the latest. Before them comes what is connected to `about`. */
  items: (FoundThing)[];
  /** Pass as `after` to go on. Absent when nothing else fits. */
  next?: string | null;
} };
  /** What you asked in the last 90 days. Nobody else sees it. */
  "search.questions": { input: Record<string, never>; output: {
  /** The latest first, at most 20. */
  items: (AskedBefore)[];
  /** Someone connected a model, so questions can be answered. */
  ready: boolean;
} };
  /** Works out from your own words which one action you mean. A model picks it and Plumbline checks that you could do it. Nothing is carried out until you agree. Read what came of it with search.suggestion. */
  "search.suggest": { input: {
  /** What you want done, as you would tell a colleague. */
  words: string;
  /** The object you are looking at, such as `ticket:k3f9`, so that you can say "this". */
  about?: string | null;
}; output: {
  id: string;
  words: string;
  /** The object you were looking at. */
  about?: string | null;
  /** Milliseconds since 1970. */
  at: number;
  state: SuggestionState;
  action?: SuggestedAction | null;
} };
  /** The action that was worked out from your words: the operation, its exact input, what would happen and what it touches, or why there is none. Nothing has changed until you carry it out. */
  "search.suggestion": { input: {
  /** The identifier that you were given for your words. */
  suggestion: string;
}; output: {
  id: string;
  words: string;
  /** The object you were looking at. */
  about?: string | null;
  /** Milliseconds since 1970. */
  at: number;
  state: SuggestionState;
  action?: SuggestedAction | null;
} };
  /** The secrets of a place, with their limits and when each was last used. Never their values. Of every place you can see, if you name none. */
  "secrets.list": { input: {
  place?: Scope | null;
  after?: string | null;
}; output: {
  items: (Secret)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Removes a secret and its value. Steps that name it fail from then on. */
  "secrets.remove": { input: {
  place: Scope;
  name: string;
  target?: string | null;
}; output: Record<string, never> };
  /** Adds a secret for workflows to use, or replaces its value. Nobody can read the value back. Everyone who can change the code that runs with it, including scripts that a step calls, is trusted with it. */
  "secrets.set": { input: {
  /** `org`, or the team or repository whose workflows use it. */
  place: Scope;
  /** In capitals, such as `NPM_TOKEN`. A step reads it from the environment variable of this name. */
  name: string;
  /** At least 8 characters. Leave out to change only the limits. */
  value?: string | null;
  branches?: (string)[];
  only_for?: (Scope)[];
  /** A target of this place, such as `production`, whose deployments alone are given it. */
  target?: string | null;
}; output: {
  id: string;
  place: Scope;
  name: string;
  /** The target it belongs to. Only deployments to it are given it, once its policy allows them. */
  target?: string | null;
  /** Only runs for these branches are given it, such as `main` or `release/*`. Any, if empty. */
  branches: (string)[];
  /** For a secret of the organization: the only teams and repositories whose workflows are given it. All of them, if empty. */
  only_for: (Scope)[];
  set_by: Author;
  set_at: number;
  used_at?: number | null;
} };
  /** Says that a private report needs no fix, with the reason. It stays private, and can be opened again. */
  "security.close_report": { input: {
  report: string;
  /** Why nothing has to be fixed. Whoever wrote the report reads it. */
  reason: string;
}; output: {
  id: string;
  /** The repository it is about, by identifier. */
  repo: string;
  title: string;
  /** Markdown: what goes wrong, how to see it, and what someone could do with it. */
  description: string;
  /** Reports count as written outside, whoever wrote them, until a person accepts them (ACC-14). */
  origin: Origin;
  by: Author;
  /** Milliseconds since 1970. */
  at: number;
  /** How bad it is, as far as anyone has said. */
  severity?: Severity | null;
  /** Members who were let in, apart from the reporter and those who manage the repository. */
  people: (string)[];
  closed?: SecurityReportClosed | null;
  /** The name to thank in the advisory. The reporter decides, and nobody is named without it. */
  credit?: string | null;
  /** The name of the repository. */
  repo_name: string;
  /** You manage the repository, so you decide what happens with this. */
  can_manage: boolean;
  /** You wrote it, so you decide whether you are thanked. */
  yours: boolean;
} };
  /** Changes the title, the text or the severity of a private report. Whoever wrote it can do this, and those who manage the repository. */
  "security.edit_report": { input: {
  report: string;
  title?: string | null;
  description?: string | null;
  severity?: Severity | null;
}; output: {
  id: string;
  /** The repository it is about, by identifier. */
  repo: string;
  title: string;
  /** Markdown: what goes wrong, how to see it, and what someone could do with it. */
  description: string;
  /** Reports count as written outside, whoever wrote them, until a person accepts them (ACC-14). */
  origin: Origin;
  by: Author;
  /** Milliseconds since 1970. */
  at: number;
  /** How bad it is, as far as anyone has said. */
  severity?: Severity | null;
  /** Members who were let in, apart from the reporter and those who manage the repository. */
  people: (string)[];
  closed?: SecurityReportClosed | null;
  /** The name to thank in the advisory. The reporter decides, and nobody is named without it. */
  credit?: string | null;
  /** The name of the repository. */
  repo_name: string;
  /** You manage the repository, so you decide what happens with this. */
  can_manage: boolean;
  /** You wrote it, so you decide whether you are thanked. */
  yours: boolean;
} };
  /** One private report of a vulnerability. What was said about it is in chat.read, with report: and its identifier. */
  "security.get": { input: {
  report: string;
}; output: {
  id: string;
  /** The repository it is about, by identifier. */
  repo: string;
  title: string;
  /** Markdown: what goes wrong, how to see it, and what someone could do with it. */
  description: string;
  /** Reports count as written outside, whoever wrote them, until a person accepts them (ACC-14). */
  origin: Origin;
  by: Author;
  /** Milliseconds since 1970. */
  at: number;
  /** How bad it is, as far as anyone has said. */
  severity?: Severity | null;
  /** Members who were let in, apart from the reporter and those who manage the repository. */
  people: (string)[];
  closed?: SecurityReportClosed | null;
  /** The name to thank in the advisory. The reporter decides, and nobody is named without it. */
  credit?: string | null;
  /** The name of the repository. */
  repo_name: string;
  /** You manage the repository, so you decide what happens with this. */
  can_manage: boolean;
  /** You wrote it, so you decide whether you are thanked. */
  yours: boolean;
} };
  /** Lets a member see a private report and work on its fix, or takes that away. Those who manage the repository see it anyway. */
  "security.let_in": { input: {
  report: string;
  member: string;
  /** Takes the access away instead. */
  remove?: boolean;
}; output: {
  id: string;
  /** The repository it is about, by identifier. */
  repo: string;
  title: string;
  /** Markdown: what goes wrong, how to see it, and what someone could do with it. */
  description: string;
  /** Reports count as written outside, whoever wrote them, until a person accepts them (ACC-14). */
  origin: Origin;
  by: Author;
  /** Milliseconds since 1970. */
  at: number;
  /** How bad it is, as far as anyone has said. */
  severity?: Severity | null;
  /** Members who were let in, apart from the reporter and those who manage the repository. */
  people: (string)[];
  closed?: SecurityReportClosed | null;
  /** The name to thank in the advisory. The reporter decides, and nobody is named without it. */
  credit?: string | null;
  /** The name of the repository. */
  repo_name: string;
  /** You manage the repository, so you decide what happens with this. */
  can_manage: boolean;
  /** You wrote it, so you decide whether you are thanked. */
  yours: boolean;
} };
  /** Opens a private report that was closed. */
  "security.reopen_report": { input: {
  report: string;
}; output: {
  id: string;
  /** The repository it is about, by identifier. */
  repo: string;
  title: string;
  /** Markdown: what goes wrong, how to see it, and what someone could do with it. */
  description: string;
  /** Reports count as written outside, whoever wrote them, until a person accepts them (ACC-14). */
  origin: Origin;
  by: Author;
  /** Milliseconds since 1970. */
  at: number;
  /** How bad it is, as far as anyone has said. */
  severity?: Severity | null;
  /** Members who were let in, apart from the reporter and those who manage the repository. */
  people: (string)[];
  closed?: SecurityReportClosed | null;
  /** The name to thank in the advisory. The reporter decides, and nobody is named without it. */
  credit?: string | null;
  /** The name of the repository. */
  repo_name: string;
  /** You manage the repository, so you decide what happens with this. */
  can_manage: boolean;
  /** You wrote it, so you decide whether you are thanked. */
  yours: boolean;
} };
  /** Tells those who manage a repository about a vulnerability in private. Only you, they, and those they let in can see it. Answers come in the discussion of the report. Do not open a ticket for it, because others could read that. */
  "security.report": { input: {
  /** The repository, by name or identifier. */
  repo: string;
  /** What is wrong, in a few words. */
  title: string;
  /** Markdown: what goes wrong, how to see it, and what someone could do with it. */
  description: string;
  severity?: Severity | null;
}; output: {
  id: string;
  /** The repository it is about, by identifier. */
  repo: string;
  title: string;
  /** Markdown: what goes wrong, how to see it, and what someone could do with it. */
  description: string;
  /** Reports count as written outside, whoever wrote them, until a person accepts them (ACC-14). */
  origin: Origin;
  by: Author;
  /** Milliseconds since 1970. */
  at: number;
  /** How bad it is, as far as anyone has said. */
  severity?: Severity | null;
  /** Members who were let in, apart from the reporter and those who manage the repository. */
  people: (string)[];
  closed?: SecurityReportClosed | null;
  /** The name to thank in the advisory. The reporter decides, and nobody is named without it. */
  credit?: string | null;
  /** The name of the repository. */
  repo_name: string;
  /** You manage the repository, so you decide what happens with this. */
  can_manage: boolean;
  /** You wrote it, so you decide whether you are thanked. */
  yours: boolean;
} };
  /** The private reports of vulnerabilities that you can see, newest first. */
  "security.reports": { input: {
  /** Only those about one repository, by name or identifier. */
  repo?: string | null;
  /** Those that are closed, and not those that are open. */
  closed?: boolean;
  after?: string | null;
}; output: {
  items: (SecurityReportView)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Says which name the advisory thanks for a report, or that it names nobody. Only whoever wrote the report decides that. */
  "security.set_credit": { input: {
  report: string;
  /** As it should stand in the advisory. Nobody is named if you leave it out. */
  name?: string | null;
}; output: {
  id: string;
  /** The repository it is about, by identifier. */
  repo: string;
  title: string;
  /** Markdown: what goes wrong, how to see it, and what someone could do with it. */
  description: string;
  /** Reports count as written outside, whoever wrote them, until a person accepts them (ACC-14). */
  origin: Origin;
  by: Author;
  /** Milliseconds since 1970. */
  at: number;
  /** How bad it is, as far as anyone has said. */
  severity?: Severity | null;
  /** Members who were let in, apart from the reporter and those who manage the repository. */
  people: (string)[];
  closed?: SecurityReportClosed | null;
  /** The name to thank in the advisory. The reporter decides, and nobody is named without it. */
  credit?: string | null;
  /** The name of the repository. */
  repo_name: string;
  /** You manage the repository, so you decide what happens with this. */
  can_manage: boolean;
  /** You wrote it, so you decide whether you are thanked. */
  yours: boolean;
} };
  /** Where a place deploys to: what is live on each, what is on its way, and what waits. Of every place you can see, if you name none. */
  "targets.list": { input: {
  place?: Scope | null;
}; output: {
  targets: (TargetNow)[];
} };
  /** Removes a target with its secrets. What runs there goes on, and its history is kept. */
  "targets.remove": { input: {
  place: Scope;
  name: string;
}; output: {
  /** No other target ever has it, also not one of the same name later. Empty for one from before there were ids, until something needs it. */
  id?: string;
  place: Scope;
  name: string;
  /** Where it can be seen. */
  url?: string | null;
  policy: DeployPolicy;
  /** The deployment that is running there. */
  live?: string | null;
  /** The one that has the target to itself now. */
  busy?: string | null;
  /** In words, if what runs there is not certain. */
  note?: string;
} };
  /** Adds somewhere to deploy to, such as production, or changes who approves deployments to it and which branches they can come from. */
  "targets.set": { input: {
  /** `org`, or the team or repository whose workflows deploy to it. */
  place: Scope;
  /** In small letters, such as `production`. */
  name: string;
  url?: string | null;
  policy?: DeployPolicy;
}; output: {
  /** No other target ever has it, also not one of the same name later. Empty for one from before there were ids, until something needs it. */
  id?: string;
  place: Scope;
  name: string;
  /** Where it can be seen. */
  url?: string | null;
  policy: DeployPolicy;
  /** The deployment that is running there. */
  live?: string | null;
  /** The one that has the target to itself now. */
  busy?: string | null;
  /** In words, if what runs there is not certain. */
  note?: string;
} };
  /** Replaces how a team works. Read it first, change what you want, and send all of it back. */
  "teams.set_workflow": { input: {
  team?: string;
  /** In the order they are shown. Each category has at least one, and Plumbline uses the first. */
  statuses?: (StatusDef)[];
  types?: (TypeDef)[];
  fields?: (FieldDef)[];
  /** How long an agent's hold lasts without a sign of life. */
  agent_minutes?: number;
  /** The same for people. Absent, as it is at first, if theirs do not run out (TKT-12). */
  person_minutes?: number | null;
  /** What new tickets ask of their acceptance criteria. */
  proof?: Proof;
  /** Opening a pull request that closes a ticket puts it in review. */
  review_on_open?: boolean;
  /** A ticket completes by itself once its pull requests merged and nothing is missing. */
  complete_on_merge?: boolean;
  /** Reverting a change reopens the tickets it closed. */
  reopen_on_revert?: boolean;
  /** Flag a ticket whose pull request waited on others for longer than this. */
  review_hours?: number | null;
  /** Summarize tickets closed this many days ago (TKT-17). Absent to keep them as they are. */
  compact_days?: number | null;
  targets?: (Target)[];
  cycles?: CyclePlan | null;
  intake?: Intake | null;
}; output: {
  team?: string;
  /** In the order they are shown. Each category has at least one, and Plumbline uses the first. */
  statuses?: (StatusDef)[];
  types?: (TypeDef)[];
  fields?: (FieldDef)[];
  /** How long an agent's hold lasts without a sign of life. */
  agent_minutes?: number;
  /** The same for people. Absent, as it is at first, if theirs do not run out (TKT-12). */
  person_minutes?: number | null;
  /** What new tickets ask of their acceptance criteria. */
  proof?: Proof;
  /** Opening a pull request that closes a ticket puts it in review. */
  review_on_open?: boolean;
  /** A ticket completes by itself once its pull requests merged and nothing is missing. */
  complete_on_merge?: boolean;
  /** Reverting a change reopens the tickets it closed. */
  reopen_on_revert?: boolean;
  /** Flag a ticket whose pull request waited on others for longer than this. */
  review_hours?: number | null;
  /** Summarize tickets closed this many days ago (TKT-17). Absent to keep them as they are. */
  compact_days?: number | null;
  targets?: (Target)[];
  cycles?: CyclePlan | null;
  intake?: Intake | null;
} };
  /** How a team works: its statuses, types and fields, how long holds last, and what happens by itself. */
  "teams.workflow": { input: {
  team: string;
}; output: {
  team?: string;
  /** In the order they are shown. Each category has at least one, and Plumbline uses the first. */
  statuses?: (StatusDef)[];
  types?: (TypeDef)[];
  fields?: (FieldDef)[];
  /** How long an agent's hold lasts without a sign of life. */
  agent_minutes?: number;
  /** The same for people. Absent, as it is at first, if theirs do not run out (TKT-12). */
  person_minutes?: number | null;
  /** What new tickets ask of their acceptance criteria. */
  proof?: Proof;
  /** Opening a pull request that closes a ticket puts it in review. */
  review_on_open?: boolean;
  /** A ticket completes by itself once its pull requests merged and nothing is missing. */
  complete_on_merge?: boolean;
  /** Reverting a change reopens the tickets it closed. */
  reopen_on_revert?: boolean;
  /** Flag a ticket whose pull request waited on others for longer than this. */
  review_hours?: number | null;
  /** Summarize tickets closed this many days ago (TKT-17). Absent to keep them as they are. */
  compact_days?: number | null;
  targets?: (Target)[];
  cycles?: CyclePlan | null;
  intake?: Intake | null;
  version: number;
} };
  /** A ticket template: what it asks for and what it creates. */
  "templates.get": { input: {
  template: string;
}; output: {
  id: string;
  team: string;
  name: string;
  about: string;
  parameters: (Parameter)[];
  changes: (Change)[];
  changed_by: Author;
  changed_at: number;
  origin: Origin;
  version: number;
} };
  /** The ticket templates of a team, by name. */
  "templates.list": { input: {
  team: string;
  after?: string | null;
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
  /** Changes this one. Leave it out for a new template. */
  template?: string | null;
  team: string;
  name: string;
  about?: string;
  parameters?: (Parameter)[];
  /** Only new tickets and links between them. */
  changes: (Change)[];
}; output: {
  id: string;
  team: string;
  name: string;
  about: string;
  parameters: (Parameter)[];
  changes: (Change)[];
  changed_by: Author;
  changed_at: number;
  origin: Origin;
} };
  /** Saves a ticket, all its parts, and the links among them as a template. Edit it afterwards to say what differs each time. */
  "templates.save_ticket": { input: {
  ticket: string;
  name: string;
  about?: string;
}; output: {
  id: string;
  team: string;
  name: string;
  about: string;
  parameters: (Parameter)[];
  changes: (Change)[];
  changed_by: Author;
  changed_at: number;
  origin: Origin;
} };
  /** Creates every ticket and link of a template in one step. */
  "templates.use": { input: {
  template: string;
  /** What to fill in, by the name of the parameter. */
  values?: Record<string, string>;
  /** Makes everything in it part of this ticket. */
  parent?: string | null;
}; output: {
  /** Every ticket that was created or changed, as it is now, in the order of the changes. */
  tickets: (Brief)[];
  /** The identifiers of the tickets that were given a name. */
  names: Record<string, string>;
} };
  /** Says who looks after an unreliable test, and which ticket is about it. */
  "tests.assign": { input: {
  workflow: string;
  step: string;
  test: string;
  /** A member's identifier. */
  owner?: string | null;
  ticket?: string | null;
}; output: {
  workflow: string;
  step: string;
  test: string;
  place: Scope;
  first_at: number;
  last_at: number;
  /** On how many versions it did both. */
  times: number;
  /** The latest of them, with a run in which it failed and one in which it passed. */
  contents: RepoContents;
  failed_in: string;
  passed_in: string;
  /** Who looks after it. */
  owner: string;
  /** The ticket about it, once there is one. */
  ticket?: string | null;
  aside?: TestSetAside | null;
} };
  /** How one test did in the latest runs of its step, newest first. */
  "tests.history": { input: {
  workflow: string;
  step: string;
  test: string;
}; output: {
  results: (TestPastResult)[];
  unreliable?: UnreliableTest | null;
} };
  /** What each test of a run did, failures first, and what changed since an earlier version. */
  "tests.results": { input: {
  run: string;
  /** The step's position, from `runs.get`. All steps if left out. */
  at?: number | null;
  /** The commit to compare with, such as where the branch began. If left out, or if that commit has no results: the latest run before this one for the default branch, or else the one before. */
  base?: string | null;
  /** Only tests with this in their name. */
  search?: string | null;
  /** The slowest first, instead of the failures. */
  slowest?: boolean;
  /** At most this many. 200 if left out. */
  limit?: number | null;
}; output: {
  passed: number;
  failed: number;
  skipped: number;
  millis: number;
  /** Tests that the base had and this run does not. */
  gone: (string)[];
  /** The run it was compared with. */
  compared_with?: TestBase | null;
  tests: (TestLine)[];
  /** How many match, of which `tests` shows the first. */
  matching: number;
} };
  /** Lets a step pass although this unreliable test fails, until a date and for a reason. It is shown as a weakened check. */
  "tests.set_aside": { input: {
  workflow: string;
  step: string;
  test: string;
  reason: string;
  /** Milliseconds since 1970, at most 90 days from now. */
  until: number;
}; output: {
  workflow: string;
  step: string;
  test: string;
  place: Scope;
  first_at: number;
  last_at: number;
  /** On how many versions it did both. */
  times: number;
  /** The latest of them, with a run in which it failed and one in which it passed. */
  contents: RepoContents;
  failed_in: string;
  passed_in: string;
  /** Who looks after it. */
  owner: string;
  /** The ticket about it, once there is one. */
  ticket?: string | null;
  aside?: TestSetAside | null;
} };
  /** Ends the time in which a test's failures do not count. */
  "tests.take_back": { input: {
  workflow: string;
  step: string;
  test: string;
}; output: {
  workflow: string;
  step: string;
  test: string;
  place: Scope;
  first_at: number;
  last_at: number;
  /** On how many versions it did both. */
  times: number;
  /** The latest of them, with a run in which it failed and one in which it passed. */
  contents: RepoContents;
  failed_in: string;
  passed_in: string;
  /** Who looks after it. */
  owner: string;
  /** The ticket about it, once there is one. */
  ticket?: string | null;
  aside?: TestSetAside | null;
} };
  /** Tests that passed and failed on the same contents, with who looks after each and whether it is set aside. Of every place you can see, if you name none. */
  "tests.unreliable": { input: {
  place?: Scope | null;
  after?: string | null;
}; output: {
  items: (UnreliableTest)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Says that a ticket's text, exactly as it is now, can be relied on, although it came from outside. Runs that read it may then use secrets. Takes a person with write access. */
  "tickets.accept": { input: {
  ticket: string;
}; output: {
  id: string;
  team: string;
  title: string;
  description: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  category: Category;
  /** One of the team's statuses, within the category. */
  status: string;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  assignee?: string | null;
  labels: (string)[];
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  project?: string | null;
  milestone?: string | null;
  cycle?: string | null;
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** The team's own fields. */
  fields: Record<string, unknown>;
  criteria: (Criterion)[];
  proof: Proof;
  created_by: Author;
  created_at: number;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  updated_at: number;
  closed_at?: number | null;
  parent?: string | null;
  duplicate_of?: string | null;
  hold?: Hold | null;
  /** How many times it has been claimed. */
  claims: number;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  /** The status to go back to when a hold ends. */
  home?: string;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
} };
  /** Creates, edits and links up to 500 tickets in one request. Either all of it happens or none of it. Give a new ticket a name to link others to it, as $name. */
  "tickets.apply": { input: {
  /** Where new tickets go that do not say otherwise. */
  team?: string | null;
  /** In order. A change can name tickets that those before it create. */
  changes: (Change)[];
}; output: {
  /** Every ticket that was created or changed, as it is now, in the order of the changes. */
  tickets: (Brief)[];
  /** The identifiers of the tickets that were given a name. */
  names: Record<string, string>;
} };
  /** Closes a ticket without doing it. Whoever waits on it is told. */
  "tickets.cancel": { input: {
  ticket: string;
  reason: string;
  /** Needed when you hold it. */
  epoch?: number | null;
}; output: {
  id: string;
  team: string;
  title: string;
  description: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  category: Category;
  /** One of the team's statuses, within the category. */
  status: string;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  assignee?: string | null;
  labels: (string)[];
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  project?: string | null;
  milestone?: string | null;
  cycle?: string | null;
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** The team's own fields. */
  fields: Record<string, unknown>;
  criteria: (Criterion)[];
  proof: Proof;
  created_by: Author;
  created_at: number;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  updated_at: number;
  closed_at?: number | null;
  parent?: string | null;
  duplicate_of?: string | null;
  hold?: Hold | null;
  /** How many times it has been claimed. */
  claims: number;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  /** The status to go back to when a hold ends. */
  home?: string;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
} };
  /** Takes a ticket that is ready and assigns it to you, so that nobody else works on it. The answer has the epoch to quote when changing its status. */
  "tickets.claim": { input: {
  ticket: string;
  /** How long to hold it without a sign of life. Left out, it is what the team set: at first 30 for agents, and no limit for people. */
  minutes?: number | null;
}; output: {
  id: string;
  team: string;
  title: string;
  description: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  category: Category;
  /** One of the team's statuses, within the category. */
  status: string;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  assignee?: string | null;
  labels: (string)[];
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  project?: string | null;
  milestone?: string | null;
  cycle?: string | null;
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** The team's own fields. */
  fields: Record<string, unknown>;
  criteria: (Criterion)[];
  proof: Proof;
  created_by: Author;
  created_at: number;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  updated_at: number;
  closed_at?: number | null;
  parent?: string | null;
  duplicate_of?: string | null;
  hold?: Hold | null;
  /** How many times it has been claimed. */
  claims: number;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  /** The status to go back to when a hold ends. */
  home?: string;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
} };
  /** Claims the first ready ticket of a team in one step. No ticket in the answer means nothing is ready for you. */
  "tickets.claim_next": { input: {
  team: string;
  /** Only work in this repository. */
  repository?: string | null;
  /** All of these labels. */
  labels?: (string)[];
  /** What you can do, such as `rust`. Work that needs anything else is left out. If this is left out, so is no work. */
  abilities?: (string)[] | null;
  /** How long to hold it without a sign of life. */
  minutes?: number | null;
}; output: {
  ticket?: Ticket | null;
} };
  /** Edits made offline that could not be combined with what others did, oldest first. Nothing of them is lost. */
  "tickets.conflicts": { input: {
  team?: string | null;
  ticket?: string | null;
  after?: string | null;
}; output: {
  items: (Conflict)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** What you need to begin on a ticket: what it asks for, where the work stands, what it waits on and is part of, decisions, guidance of its repositories, and what is remembered about them. You set how long it may be, and are told what was left out and how to get it. */
  "tickets.context": { input: {
  ticket: string;
  /** The most characters of text to return, from 1,000 to 400,000. 24,000 if left out. A model token is about four characters. */
  limit?: number | null;
}; output: {
  /** The most important first. */
  sections: (Section)[];
  left_out: (LeftOut)[];
  /** How many characters of text the sections have. */
  size: number;
  limit: number;
} };
  /** Creates a ticket in a team, ready to start unless you put it in the backlog. From someone without write access it waits in triage. While you hold another ticket, the new one is linked to it as found along the way. */
  "tickets.create": { input: {
  team: string;
  title: string;
  description?: string | null;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority?: number | null;
  /** A member's identifier. Someone who only assigns a ticket does not hold it. */
  assignee?: string | null;
  /** All of its labels. */
  labels?: (string)[] | null;
  estimate?: number | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  project?: string | null;
  milestone?: string | null;
  cycle?: string | null;
  /** Repositories the work is in. */
  repositories?: (string)[] | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs?: (string)[] | null;
  /** The team's own fields. `null` clears one. */
  fields?: Record<string, unknown> | null;
  /** All of its acceptance criteria, one sentence each. Those whose words do not change keep their evidence. */
  criteria?: (string)[] | null;
  /** What the ticket asks of its criteria before it is done. */
  proof?: Proof | null;
  /** Accepted but not wanted yet, so not ready. */
  backlog?: boolean;
  /** Tickets that have to finish before this one can start. */
  blocked_by?: (string)[];
  /** The ticket this is a part of. */
  parent?: string | null;
  /** The ticket someone was working on when they found this. Worked out from what you hold if left out. */
  found_while?: string | null;
  /** It has nothing to do with the ticket you hold. */
  unrelated?: boolean;
  /** Yours alone for this many hours, then removed, leaving a line on the parent, which it needs. For an agent's own steps. */
  temporary_hours?: number | null;
}; output: {
  id: string;
  team: string;
  title: string;
  description: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  category: Category;
  /** One of the team's statuses, within the category. */
  status: string;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  assignee?: string | null;
  labels: (string)[];
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  project?: string | null;
  milestone?: string | null;
  cycle?: string | null;
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** The team's own fields. */
  fields: Record<string, unknown>;
  criteria: (Criterion)[];
  proof: Proof;
  created_by: Author;
  created_at: number;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  updated_at: number;
  closed_at?: number | null;
  parent?: string | null;
  duplicate_of?: string | null;
  hold?: Hold | null;
  /** How many times it has been claimed. */
  claims: number;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  /** The status to go back to when a hold ends. */
  home?: string;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
} };
  /** Marks a ticket you hold as done. Refused while something is missing, unless you manage the team and say why it is done anyway. */
  "tickets.finish": { input: {
  ticket: string;
  /** From when you claimed it. Not needed to complete it anyway. */
  epoch?: number | null;
  /** Why it is done although something is missing. Stays visible. Needs manage access. */
  anyway?: string | null;
}; output: {
  id: string;
  team: string;
  title: string;
  description: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  category: Category;
  /** One of the team's statuses, within the category. */
  status: string;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  assignee?: string | null;
  labels: (string)[];
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  project?: string | null;
  milestone?: string | null;
  cycle?: string | null;
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** The team's own fields. */
  fields: Record<string, unknown>;
  criteria: (Criterion)[];
  proof: Proof;
  created_by: Author;
  created_at: number;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  updated_at: number;
  closed_at?: number | null;
  parent?: string | null;
  duplicate_of?: string | null;
  hold?: Hold | null;
  /** How many times it has been claimed. */
  claims: number;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  /** The status to go back to when a hold ends. */
  home?: string;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
} };
  /** Tickets that are about to miss a target of the team or already did, and those whose pull request has waited on others for too long. The most pressing first. */
  "tickets.flagged": { input: {
  team: string;
}; output: (Flagged)[] };
  /** One ticket with what it waits on, what waits on it, its parts, its pull requests, and where the work stands. */
  "tickets.get": { input: {
  ticket: string;
  /** The original text of a ticket that was summarized, which is left out otherwise. */
  full?: boolean;
}; output: {
  ticket: Ticket;
  /** It can be started now. */
  ready: boolean;
  parent?: Brief | null;
  blocked_by: (Brief)[];
  blocks: (Brief)[];
  children: (Brief)[];
  /** Links that carry information and hold nothing up, from this ticket and to it. */
  relations: (Related)[];
  /** Pull requests, runs, and decisions it was told to wait on. */
  waits_on: (Shown)[];
  /** Pull requests that close it. */
  pulls: (Pull)[];
  /** What is left of temporary tickets that were removed. */
  steps: (StepDone)[];
  /** The latest note for whoever works on it next. */
  note?: Note | null;
  /** It was closed long ago, and only its summary is here. Ask with `full` for the original. */
  compact: boolean;
  /** Done, although not all of its criteria are supported by evidence (PLAN-8). */
  done_without_support: boolean;
  /** Its text is from outside the team, or from a run that read such text, and nobody here has accepted it (ACC-14). */
  untrusted: boolean;
  /** What it was promised by the team's targets, and whether that was kept (PLAN-12). */
  promises: (Watch)[];
  /** It was sent through the public form or by email, and this was said since (PLAN-15). */
  from_outside?: FromOutside | null;
  /** Pass as `expect` when changing the ticket, to be refused if it changed in between. */
  version: number;
} };
  /** What a repository tells whoever works in it, in full. */
  "tickets.guidance": { input: {
  repository: string;
  path: string;
}; output: {
  /** The repository. */
  place: Scope;
  path: string;
  text: string;
  origin: Origin;
} };
  /** Says that the open pull request for a ticket you hold is ready to be looked at again. */
  "tickets.hand_back": { input: {
  ticket: string;
  /** From when you claimed it. */
  epoch: number;
}; output: {
  id: string;
  team: string;
  title: string;
  description: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  category: Category;
  /** One of the team's statuses, within the category. */
  status: string;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  assignee?: string | null;
  labels: (string)[];
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  project?: string | null;
  milestone?: string | null;
  cycle?: string | null;
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** The team's own fields. */
  fields: Record<string, unknown>;
  criteria: (Criterion)[];
  proof: Proof;
  created_by: Author;
  created_at: number;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  updated_at: number;
  closed_at?: number | null;
  parent?: string | null;
  duplicate_of?: string | null;
  hold?: Hold | null;
  /** How many times it has been claimed. */
  claims: number;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  /** The status to go back to when a hold ends. */
  home?: string;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
} };
  /** Everything that happened to a ticket, latest first, with who did it, for whom, and through which route. */
  "tickets.history": { input: {
  ticket: string;
  /** Continue after this log position, from the last one you saw. */
  before?: number | null;
}; output: (Happened)[] };
  /** Links a ticket to another, or makes it wait on a pull request, a run, or a decision. Refused if work would then wait on itself in a circle. */
  "tickets.link": { input: {
  ticket: string;
  kind: LinkKind;
  other: string;
  /** Needed to close a ticket you hold as a duplicate. */
  epoch?: number | null;
}; output: Record<string, never> };
  /** Tickets without their texts: open ones most urgent first and then oldest first, or closed ones latest first. Name a team, a project, a cycle, a parent, or an assignee to look in. */
  "tickets.list": { input: {
  /** Look in this team. It can be left out if `filter` names a project, cycle, parent, or assignee. */
  team?: string | null;
  /** Closed tickets instead of open ones. */
  closed?: boolean;
  filter?: Filter;
  /** Temporary tickets, which agents make for their own steps, instead of the others. */
  temporary?: boolean;
  /** About how many to return. 100 if left out, 500 at most. */
  limit?: number | null;
  after?: string | null;
}; output: {
  items: (Brief)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Moves a ticket to another team. Its identifier, links and history stay. Fields the new team does not have are dropped. */
  "tickets.move": { input: {
  ticket: string;
  team: string;
  /** Needed when you hold it. */
  epoch?: number | null;
}; output: {
  id: string;
  team: string;
  title: string;
  description: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  category: Category;
  /** One of the team's statuses, within the category. */
  status: string;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  assignee?: string | null;
  labels: (string)[];
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  project?: string | null;
  milestone?: string | null;
  cycle?: string | null;
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** The team's own fields. */
  fields: Record<string, unknown>;
  criteria: (Criterion)[];
  proof: Proof;
  created_by: Author;
  created_at: number;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  updated_at: number;
  closed_at?: number | null;
  parent?: string | null;
  duplicate_of?: string | null;
  hold?: Hold | null;
  /** How many times it has been claimed. */
  claims: number;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  /** The status to go back to when a hold ends. */
  home?: string;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
} };
  /** Records where the work on a ticket stands, for whoever continues it: progress, findings, and what to do next. Only the holder can, and it keeps the hold. */
  "tickets.note": { input: {
  ticket: string;
  epoch: number;
  /** What has been done. */
  progress?: string;
  /** What was learned, including what did not work. */
  findings?: string;
  /** What to do next. */
  next?: string;
}; output: {
  ticket: string;
  team: string;
  seq: number;
  at: number;
  author: Author;
  /** What has been done. */
  progress: string;
  /** What was learned, including what did not work. */
  findings: string;
  /** What to do next. */
  next: string;
  origin: Origin;
} };
  /** The notes on a ticket, latest first. The first says where the work stands now. */
  "tickets.notes": { input: {
  ticket: string;
  after?: string | null;
}; output: {
  items: (Note)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Every ticket of a team with its links, or only what changed since you last asked. Keep `position` and send it next time, and with edits made in between. */
  "tickets.pull": { input: {
  team: string;
  /** Only tickets for this repository. */
  repository?: string | null;
  /** From the last answer. Leave it out to get everything. */
  since?: number | null;
  /** From the last answer, if it said that there is more. */
  after?: string | null;
}; output: {
  tickets: (Copied)[];
  /** Tickets to forget: removed, moved to another team, or no longer yours to see. */
  gone: (string)[];
  /** Send this as `since` next time. When fetching in pages, keep the one from the first page. */
  position: number;
  /** There is more. Ask again with this as `after`, or if it is `now`, with `position` as `since`. */
  next?: string | null;
} };
  /** Keeps a ticket and its parts from being ready until a time. Anyone who holds it keeps it. */
  "tickets.put_off": { input: {
  ticket: string;
  /** Milliseconds since 1970. Leave it out to take the date away. */
  until?: number | null;
}; output: {
  id: string;
  team: string;
  title: string;
  description: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  category: Category;
  /** One of the team's statuses, within the category. */
  status: string;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  assignee?: string | null;
  labels: (string)[];
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  project?: string | null;
  milestone?: string | null;
  cycle?: string | null;
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** The team's own fields. */
  fields: Record<string, unknown>;
  criteria: (Criterion)[];
  proof: Proof;
  created_by: Author;
  created_at: number;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  updated_at: number;
  closed_at?: number | null;
  parent?: string | null;
  duplicate_of?: string | null;
  hold?: Hold | null;
  /** How many times it has been claimed. */
  claims: number;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  /** The status to go back to when a hold ends. */
  home?: string;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
} };
  /** Tickets that you can start now: not started, not held, not put off, and waiting on nothing. Most urgent first, then oldest. */
  "tickets.ready": { input: {
  team: string;
  /** Only work in this repository. */
  repository?: string | null;
  /** All of these labels. */
  labels?: (string)[];
  /** What you can do, such as `rust`. Work that needs anything else is left out. If this is left out, so is no work. */
  abilities?: (string)[] | null;
  /** Show what is ready for this member. You, if left out. */
  member?: string | null;
  /** 20 if left out, 100 at most. */
  limit?: number | null;
}; output: {
  tickets: (Brief)[];
  /** How they are ordered, and what is left out. */
  order: string;
} };
  /** Gives a ticket you hold back, so that someone else can take it. Leave a note first about where it stands. */
  "tickets.release": { input: {
  ticket: string;
  /** From when you claimed it. */
  epoch: number;
}; output: {
  id: string;
  team: string;
  title: string;
  description: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  category: Category;
  /** One of the team's statuses, within the category. */
  status: string;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  assignee?: string | null;
  labels: (string)[];
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  project?: string | null;
  milestone?: string | null;
  cycle?: string | null;
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** The team's own fields. */
  fields: Record<string, unknown>;
  criteria: (Criterion)[];
  proof: Proof;
  created_by: Author;
  created_at: number;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  updated_at: number;
  closed_at?: number | null;
  parent?: string | null;
  duplicate_of?: string | null;
  hold?: Hold | null;
  /** How many times it has been claimed. */
  claims: number;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  /** The status to go back to when a hold ends. */
  home?: string;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
} };
  /** Keeps your hold on a ticket for longer. Editing the ticket and writing notes do so too. */
  "tickets.renew": { input: {
  ticket: string;
  epoch: number;
  minutes?: number | null;
}; output: {
  id: string;
  team: string;
  title: string;
  description: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  category: Category;
  /** One of the team's statuses, within the category. */
  status: string;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  assignee?: string | null;
  labels: (string)[];
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  project?: string | null;
  milestone?: string | null;
  cycle?: string | null;
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** The team's own fields. */
  fields: Record<string, unknown>;
  criteria: (Criterion)[];
  proof: Proof;
  created_by: Author;
  created_at: number;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  updated_at: number;
  closed_at?: number | null;
  parent?: string | null;
  duplicate_of?: string | null;
  hold?: Hold | null;
  /** How many times it has been claimed. */
  claims: number;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  /** The status to go back to when a hold ends. */
  home?: string;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
} };
  /** Opens a closed ticket again. What waited on it waits again. */
  "tickets.reopen": { input: {
  ticket: string;
}; output: {
  id: string;
  team: string;
  title: string;
  description: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  category: Category;
  /** One of the team's statuses, within the category. */
  status: string;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  assignee?: string | null;
  labels: (string)[];
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  project?: string | null;
  milestone?: string | null;
  cycle?: string | null;
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** The team's own fields. */
  fields: Record<string, unknown>;
  criteria: (Criterion)[];
  proof: Proof;
  created_by: Author;
  created_at: number;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  updated_at: number;
  closed_at?: number | null;
  parent?: string | null;
  duplicate_of?: string | null;
  hold?: Hold | null;
  /** How many times it has been claimed. */
  claims: number;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  /** The status to go back to when a hold ends. */
  home?: string;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
} };
  /** Moves a ticket to one of the team's statuses. With write access you can plan it, put it in the backlog, or move it within its category. Any other move needs manage access, and stands until the next event. */
  "tickets.set_status": { input: {
  ticket: string;
  status: string;
  /** Needed when you hold it. */
  epoch?: number | null;
  /** Needed to set it to done while something is missing. */
  reason?: string | null;
}; output: {
  id: string;
  team: string;
  title: string;
  description: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  category: Category;
  /** One of the team's statuses, within the category. */
  status: string;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  assignee?: string | null;
  labels: (string)[];
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  project?: string | null;
  milestone?: string | null;
  cycle?: string | null;
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** The team's own fields. */
  fields: Record<string, unknown>;
  criteria: (Criterion)[];
  proof: Proof;
  created_by: Author;
  created_at: number;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  updated_at: number;
  closed_at?: number | null;
  parent?: string | null;
  duplicate_of?: string | null;
  hold?: Hold | null;
  /** How many times it has been claimed. */
  claims: number;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  /** The status to go back to when a hold ends. */
  home?: string;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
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
  /** Who finished most of the similar tickets and is still here. */
  owner?: Suggested | null;
  /** Labels that at least half of the similar tickets have. */
  labels: (Suggested)[];
  /** The priority that most similar tickets have, 0 to 4. */
  priority?: Suggested | null;
  /** The tickets that owner, labels and priority were taken from. */
  similar: (Alike)[];
} };
  /** Writes a better summary of a closed ticket than the one made by itself. Readers get it instead of the full text, which stays available. */
  "tickets.summarize": { input: {
  ticket: string;
  summary: string;
}; output: {
  id: string;
  team: string;
  title: string;
  description: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  category: Category;
  /** One of the team's statuses, within the category. */
  status: string;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  assignee?: string | null;
  labels: (string)[];
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  project?: string | null;
  milestone?: string | null;
  cycle?: string | null;
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** The team's own fields. */
  fields: Record<string, unknown>;
  criteria: (Criterion)[];
  proof: Proof;
  created_by: Author;
  created_at: number;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  updated_at: number;
  closed_at?: number | null;
  parent?: string | null;
  duplicate_of?: string | null;
  hold?: Hold | null;
  /** How many times it has been claimed. */
  claims: number;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  /** The status to go back to when a hold ends. */
  home?: string;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
} };
  /** Brings in what was done to tickets without a connection. Edits to different fields combine. An edit to a field that someone else changed meanwhile, or a link that would close a circle, is kept as a conflict to settle. */
  "tickets.sync": { input: {
  /** The log position the copy was up to when the edits were made. */
  position: number;
  /** Log positions of your own earlier syncs since then, so that they do not count as changes by someone else. */
  own?: (number)[];
  /** In the order they were made. 500 at most. */
  edits: (Edit)[];
}; output: {
  /** How many edits were taken in full. */
  taken: number;
  conflicts: (Conflict)[];
  /** Edits that were refused for another reason, such as a ticket that is gone. The number of the edit, from 1, and why. */
  refused: ((unknown)[])[];
} };
  /** Ends someone's hold on a ticket and gives it to you or to someone you name. Needs manage access and a reason. */
  "tickets.take_over": { input: {
  ticket: string;
  reason: string;
  /** Who gets it. You, if left out. */
  to?: string | null;
  minutes?: number | null;
}; output: {
  id: string;
  team: string;
  title: string;
  description: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  category: Category;
  /** One of the team's statuses, within the category. */
  status: string;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  assignee?: string | null;
  labels: (string)[];
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  project?: string | null;
  milestone?: string | null;
  cycle?: string | null;
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** The team's own fields. */
  fields: Record<string, unknown>;
  criteria: (Criterion)[];
  proof: Proof;
  created_by: Author;
  created_at: number;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  updated_at: number;
  closed_at?: number | null;
  parent?: string | null;
  duplicate_of?: string | null;
  hold?: Hold | null;
  /** How many times it has been claimed. */
  claims: number;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  /** The status to go back to when a hold ends. */
  home?: string;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
} };
  /** Removes a link of a ticket. A ticket closed as a duplicate is reopened instead. */
  "tickets.unlink": { input: {
  ticket: string;
  kind: LinkKind;
  other: string;
  /** Needed to close a ticket you hold as a duplicate. */
  epoch?: number | null;
}; output: Record<string, never> };
  /** Changes what a ticket says. Only what you send changes, and anyone with write access can do it while someone else holds the ticket. */
  "tickets.update": { input: {
  ticket: string;
  title?: string | null;
  description?: string | null;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type?: string | null;
  /** 0 is urgent, 4 is lowest. */
  priority?: number | null;
  /** A member's identifier. Someone who only assigns a ticket does not hold it. */
  assignee?: string | null;
  /** All of its labels. */
  labels?: (string)[] | null;
  estimate?: number | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  project?: string | null;
  milestone?: string | null;
  cycle?: string | null;
  /** Repositories the work is in. */
  repositories?: (string)[] | null;
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs?: (string)[] | null;
  /** The team's own fields. `null` clears one. */
  fields?: Record<string, unknown> | null;
  /** All of its acceptance criteria, one sentence each. Those whose words do not change keep their evidence. */
  criteria?: (string)[] | null;
  /** What the ticket asks of its criteria before it is done. */
  proof?: Proof | null;
  /** Fields to empty: `assignee`, `estimate`, `start`, `due`, `project`, `milestone`, or `cycle`. */
  clear?: (string)[];
}; output: {
  id: string;
  team: string;
  title: string;
  description: string;
  /** `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. */
  type: string;
  category: Category;
  /** One of the team's statuses, within the category. */
  status: string;
  /** 0 is urgent, 4 is lowest. */
  priority: number;
  assignee?: string | null;
  labels: (string)[];
  /** In whatever unit the team uses. */
  estimate?: number | null;
  /** `YYYY-MM-DD`. */
  start?: string | null;
  /** `YYYY-MM-DD`. */
  due?: string | null;
  project?: string | null;
  milestone?: string | null;
  cycle?: string | null;
  /** How many cycles it was left over from (PLAN-5). */
  rolled_over?: number;
  /** Repositories the work is in. */
  repositories: (string)[];
  /** What someone needs to be able to do to take it, such as `rust` or `design`. */
  needs: (string)[];
  /** The team's own fields. */
  fields: Record<string, unknown>;
  criteria: (Criterion)[];
  proof: Proof;
  created_by: Author;
  created_at: number;
  /** The log position it was created at, which orders tickets of the same priority. */
  created_seq: number;
  updated_at: number;
  closed_at?: number | null;
  parent?: string | null;
  duplicate_of?: string | null;
  hold?: Hold | null;
  /** How many times it has been claimed. */
  claims: number;
  /** Not to be started before this time, in milliseconds since 1970. */
  put_off?: number | null;
  /** It waits on something unfinished. Kept up to date in the commit that changes what it waits on. */
  waiting: boolean;
  /** The latest time it or a parent is put off until. 0 if neither is. */
  later: number;
  /** The log position at which it was last reopened. What merged before then no longer completes it. */
  reopened?: number;
  /** Why it was closed, taken over, or completed anyway. */
  reason?: string | null;
  /** Someone completed it although something was missing (PLAN-10). */
  completed_anyway?: boolean;
  /** Removed at this time, leaving a line on its parent (TKT-19). */
  temporary_until?: number | null;
  /** A short account of an old closed ticket (TKT-17). The ticket itself is kept. */
  summary?: string | null;
  /** Where its title, description and criteria came from (ACC-14). */
  origin: Origin;
  /** The status to go back to when a hold ends. */
  home?: string;
  /** The log position at which each field last changed, for combining edits made offline (TKT-21). */
  changed?: Record<string, number>;
} };
  /** What keeps a ticket from being started: what it waits on directly, and what is at the bottom of that. */
  "tickets.why": { input: {
  ticket: string;
}; output: {
  /** It can be started now. */
  ready: boolean;
  /** Each reason, in words. */
  reasons: (string)[];
  /** What it waits on directly. */
  waits_on: (Shown)[];
  /** The work at the bottom of it all, which waits on nothing itself. Start here. */
  roots: (Shown)[];
  /** How many of either are in places you cannot see. */
  hidden: number;
} };
  /** How one thing came to be and what came of it: who asked, the tickets, the runs, the pull requests, the evidence, the merge, and where it was released and deployed. */
  "trace.show": { input: {
  /** Any object, such as `ticket:k3f9`, `pull:12` or `run:9x2c`. */
  of: string;
}; output: {
  /** In the order in which work goes: request, ticket, runs, pull request, evidence, merge, release, deployment. The oldest of each comes first. */
  items: (TraceItem)[];
  /** There is more than fits. What is nearest to where you look is here. */
  cut: boolean;
} };
  /** Time, cost, waiting time and results of runs, by workflow, place and day, with suggestions for reducing them. */
  "usage.get": { input: {
  /** Everything you can see, if you name neither a place nor a workflow. */
  place?: Scope | null;
  workflow?: string | null;
  /** Up to today. 30 if left out, and 366 at most. */
  days?: number | null;
}; output: {
  all: UsageSum;
  /** The most expensive first, and by time where the cost is the same. */
  by_workflow: (UsageOf)[];
  by_place: (UsageOf)[];
  /** The oldest first. Days without a run are left out. */
  by_day: (UsageOfDay)[];
  suggestions: (UsageSuggestion)[];
} };
  /** A saved view: what it shows and how. */
  "views.get": { input: {
  view: string;
}; output: {
  id: string;
  name: string;
  /** The team it is shared with, or the member it belongs to alone. */
  place: Scope;
  owner: string;
  look: Look;
  changed_at: number;
} };
  /** What waits on what among the open tickets that fit, the longest chain of work that is left, and what finishing each ticket makes ready. */
  "views.graph": { input: {
  /** A saved view. What `look` says is then not used. */
  view?: string | null;
  look?: Look;
  /** At most this many tickets in each group. 100 if left out, 500 at most. */
  limit?: number | null;
}; output: {
  nodes: (TicketNode)[];
  /** The longest chain of work that is left, the one to start with first. Estimates count, and a ticket without one counts as 1. */
  chain: (string)[];
  /** How much work the chain is. */
  length: number;
  cut: boolean;
} };
  /** The saved views you can use: your own and those shared with your teams. Pinned ones come first. */
  "views.list": { input: {
  /** Only those shared with this team, and your own. */
  team?: string | null;
}; output: (ListedView)[] };
  /** Keeps a view within reach for you, or stops doing so. */
  "views.pin": { input: {
  view: string;
  pinned: boolean;
}; output: Record<string, never> };
  /** Removes a saved view for everyone who uses it. The tickets stay as they are. */
  "views.remove": { input: {
  view: string;
}; output: Record<string, never> };
  /** Keeps a way of looking at tickets, for yourself or for a team. */
  "views.save": { input: {
  /** Changes this one. Leave it out for a new view. */
  view?: string | null;
  name: string;
  /** Share it with this team. Otherwise only you see it. */
  share_with?: string | null;
  look: Look;
}; output: {
  id: string;
  name: string;
  /** The team it is shared with, or the member it belongs to alone. */
  place: Scope;
  owner: string;
  look: Look;
  changed_at: number;
} };
  /** Tickets of one or more teams, filtered, grouped and sorted as you say. Give the identifier of a saved view, or say what you want to see. */
  "views.show": { input: {
  /** A saved view. What `look` says is then not used. */
  view?: string | null;
  look?: Look;
  /** At most this many tickets in each group. 100 if left out, 500 at most. */
  limit?: number | null;
}; output: {
  /** In the order to show them. One group without a key if nothing was asked to group by. */
  groups: (TicketGroup)[];
  /** There was too much to look at everything. Narrow it down. */
  cut: boolean;
} };
  /** Open work of agents that nobody asked for, or whose ticket or goal was closed or changed since it began, so that you can stop it, redirect it, or say that you want it. */
  "wish.astray": { input: {
  /** Only the work of agents and workflows that you, or a team of yours, answer for. */
  mine?: boolean;
}; output: {
  /** What began last comes first. */
  items: (WishAstray)[];
  /** How many more there are. */
  more: number;
} };
  /** Whose request a piece of work serves: a person's own words or a workflow and who answers for it, then everyone who passed it on, and the ticket and goals that it is for. It says so if nobody asked, or if what it is for was closed or changed. */
  "wish.show": { input: {
  /** The work, such as `run:9x2c`, `pull:12`, `ticket:k3f9` or `decision:7hd2`. */
  of: string;
}; output: {
  end: WishEnd;
  /** From the wish to what you asked about, which is last. */
  steps: (WishStep)[];
  /** Whom to ask about it: whoever asked, or who answered for the workflow or the agent when the work began. This stays the same for a run, whoever takes over later. */
  accountable?: Subject | null;
  /** Who answers for the workflow or the agent now, if that is someone else. */
  accountable_now?: Subject | null;
  /** The tickets and goals that it is for, the nearest first, as far as you can read them. */
  serves: (WishServed)[];
  /** Why someone should look at it, if it is not done yet. */
  trouble?: WishTrouble | null;
  /** What ended or changed. */
  because?: string | null;
  /** More leads here than was looked at. */
  cut: boolean;
} };
  /** Says that you want a piece of work to go on, although nobody had asked for it, or what it was for was closed or changed. From then on it counts as your wish. Only a person can say so. */
  "wish.want": { input: {
  /** The work, such as `run:9x2c`, `pull:12`, `ticket:k3f9` or `decision:7hd2`. */
  of: string;
}; output: {
  end: WishEnd;
  /** From the wish to what you asked about, which is last. */
  steps: (WishStep)[];
  /** Whom to ask about it: whoever asked, or who answered for the workflow or the agent when the work began. This stays the same for a run, whoever takes over later. */
  accountable?: Subject | null;
  /** Who answers for the workflow or the agent now, if that is someone else. */
  accountable_now?: Subject | null;
  /** The tickets and goals that it is for, the nearest first, as far as you can read them. */
  serves: (WishServed)[];
  /** Why someone should look at it, if it is not done yet. */
  trouble?: WishTrouble | null;
  /** What ended or changed. */
  because?: string | null;
  /** More leads here than was looked at. */
  cut: boolean;
} };
  /** Stops something that takes a while. What it has done already stays done. */
  "work.cancel": { input: {
  work: string;
}; output: {
  id: string;
  /** The operation that started it. */
  operation: string;
  /** What it works on, such as `outgoing_address:k3f9`. */
  subject: string;
  place: Scope;
  /** Who started it. */
  by: string;
  /** The program that did it for them, if one did. */
  client?: string | null;
  /** The run it came from, if it came from one. */
  run?: string | null;
  state: WorkState;
  /** How many of `of` are done. */
  done: number;
  /** Absent while it is not known. */
  of?: number | null;
  /** Why it failed, and what to do. */
  problem?: string | null;
  /** Milliseconds since 1970. */
  started: number;
  /** Milliseconds since 1970. Absent while it goes on. */
  ended?: number | null;
} };
  /** How far something is that takes a while: what is done, whether it goes on, and why it stopped if it failed. */
  "work.get": { input: {
  work: string;
}; output: {
  id: string;
  /** The operation that started it. */
  operation: string;
  /** What it works on, such as `outgoing_address:k3f9`. */
  subject: string;
  place: Scope;
  /** Who started it. */
  by: string;
  /** The program that did it for them, if one did. */
  client?: string | null;
  /** The run it came from, if it came from one. */
  run?: string | null;
  state: WorkState;
  /** How many of `of` are done. */
  done: number;
  /** Absent while it is not known. */
  of?: number | null;
  /** Why it failed, and what to do. */
  problem?: string | null;
  /** Milliseconds since 1970. */
  started: number;
  /** Milliseconds since 1970. Absent while it goes on. */
  ended?: number | null;
} };
  /** What takes a while and was started in places you can see. What still goes on comes first, then the newest. */
  "work.list": { input: {
  /** The `next` value of the page before. */
  after?: string | null;
}; output: {
  items: (Work)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Accepts a change to a workflow that waits, and until then the earlier version runs. Where nothing waits, it accepts the version in force as it stands: the agents and people who made it no longer limit it, and what you may do at this moment does. */
  "workflows.accept": { input: {
  workflow: string;
  /** Exactly the version you looked at. */
  version: number;
}; output: {
  id: string;
  /** The team, repository or organization it belongs to. */
  place: Scope;
  /** Accountable for what it does. It can never do more than they can (ACC-12). */
  owner: string;
  name: string;
  about: string;
  status: WorkflowStatus;
  /** The version that runs. Versions count from 1. */
  version: number;
  /** The number of the newest version. One that waits to be accepted does not run yet. */
  latest?: number;
  /** A change to it waits until someone else accepts it. */
  reviewed?: boolean;
  /** The version that waits, if it is not kept in a repository. */
  waits?: WorkflowWaits | null;
  /** The file in its repository that says what it is, if it is kept there. */
  path?: string | null;
  /** The agent whose own work it is, given to it directly and not by a workflow that someone wrote. Plumbline keeps it in step with the agent, so nobody edits it. */
  of_agent?: string | null;
  /** The event kinds it listens to, and where. */
  listens: ((unknown)[])[];
  /** The components that it uses, so that whoever changes one knows for whom. */
  uses?: (string)[];
  /** Other workflows can run it, or use its step. */
  shared?: boolean;
  /** It is paused because an agent is that added or changed it, and goes on with that agent. */
  held?: boolean;
  /** Whoever paused it by hand. Then it waits for someone to turn it on, whatever else held it. */
  paused_by?: Author | null;
  /** Someone can start it with a run that failed, for an agent to look at (CI-9). */
  repairs?: boolean;
  /** Events that matched while it was paused. */
  missed: number;
  created_at: number;
  created_by: Author;
} };
  /** Lets one workflow put what it reads in a restricted place where people can see it who cannot read that place, or stops letting it. For whoever manages the restricted place. */
  "workflows.allow_publishing": { input: {
  /** The restricted place it reads, such as `repo:web` or `team:core`. */
  from: Scope;
  workflow: string;
  /** The place it may publish to. Write `outside` for services outside Plumbline. */
  to: Scope;
  /** Leave it out to allow it, and give false to stop allowing it. */
  allowed?: boolean;
}; output: {
  /** The workflows that may publish what they read here, and where. */
  items: (PublishingItem)[];
} };
  /** Finds the mistakes in a workflow's text without saving it, and says in words what it could do. */
  "workflows.check": { input: {
  place: Scope;
  /** The workflow in TOML. */
  text: string;
}; output: {
  problems: (WorkflowProblem)[];
  /** The same workflow as data, if the text could be read. */
  definition?: WorkflowDefinition | null;
  /** What it could do if it were turned on. */
  abilities: (string)[];
} };
  /** Writes what a repository runs on GitHub Actions and CircleCI as workflows, and lists each part that needs a person, with the reason and what to do. Nothing is saved: put the text you want in .forge/workflows with `code.edit`, or save it with `workflows.save`. */
  "workflows.convert": { input: {
  repo: string;
  /** The version to read. The newest of the default branch if left out. */
  commit?: string | null;
}; output: {
  /** The version they were read from. None while the repository is empty. */
  commit?: string | null;
  files: (PipelineFile)[];
} };
  /** Turns down a change to a workflow that waits. The version in force stays, and the text of the change can still be read among the versions. */
  "workflows.decline": { input: {
  workflow: string;
  /** Exactly the version you looked at. */
  version: number;
}; output: {
  id: string;
  /** The team, repository or organization it belongs to. */
  place: Scope;
  /** Accountable for what it does. It can never do more than they can (ACC-12). */
  owner: string;
  name: string;
  about: string;
  status: WorkflowStatus;
  /** The version that runs. Versions count from 1. */
  version: number;
  /** The number of the newest version. One that waits to be accepted does not run yet. */
  latest?: number;
  /** A change to it waits until someone else accepts it. */
  reviewed?: boolean;
  /** The version that waits, if it is not kept in a repository. */
  waits?: WorkflowWaits | null;
  /** The file in its repository that says what it is, if it is kept there. */
  path?: string | null;
  /** The agent whose own work it is, given to it directly and not by a workflow that someone wrote. Plumbline keeps it in step with the agent, so nobody edits it. */
  of_agent?: string | null;
  /** The event kinds it listens to, and where. */
  listens: ((unknown)[])[];
  /** The components that it uses, so that whoever changes one knows for whom. */
  uses?: (string)[];
  /** Other workflows can run it, or use its step. */
  shared?: boolean;
  /** It is paused because an agent is that added or changed it, and goes on with that agent. */
  held?: boolean;
  /** Whoever paused it by hand. Then it waits for someone to turn it on, whatever else held it. */
  paused_by?: Author | null;
  /** Someone can start it with a run that failed, for an agent to look at (CI-9). */
  repairs?: boolean;
  /** Events that matched while it was paused. */
  missed: number;
  created_at: number;
  created_by: Author;
} };
  /** One workflow: its text, the same as data, what it may do, and what it may do in words. */
  "workflows.get": { input: {
  workflow: string;
  /** The current one if left out. */
  version?: number | null;
}; output: {
  workflow: Workflow;
  version: WorkflowVersion;
  abilities: (string)[];
  /** Who made it what it is, and what it cannot do because of them. */
  authors: WorkflowAuthors;
  /** When its next schedule is due, if it has one and is on. */
  next_at?: number | null;
  /** Give this back when saving, to not undo what someone else changed meanwhile. */
  at: number;
} };
  /** The events a workflow looked at, newest first, with the run each started or the reason it did not. */
  "workflows.history": { input: {
  workflow: string;
  /** Only events missed while it was paused and not replayed yet, oldest first. */
  missed?: boolean;
  after?: string | null;
}; output: {
  items: (ConsideredEvent)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** The workflows that a repository keeps in its code: which wait to be accepted, which cannot be used and why, and what a branch says differently. */
  "workflows.in_code": { input: {
  repo: string;
  /** Also what this branch says differently. */
  branch?: string | null;
}; output: {
  files: (WorkflowInCode)[];
  on_branch: (WorkflowOnBranch)[];
} };
  /** Everything that the text of a workflow can have, with what each part is for, as a JSON schema. The text is TOML. */
  "workflows.language": { input: Record<string, never>; output: {
  schema: unknown;
} };
  /** The workflows of a team, a repository or the organization, by name. All that you can see, if you name no place. */
  "workflows.list": { input: {
  place?: Scope | null;
  after?: string | null;
}; output: {
  items: (Workflow)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** What happened lately that a workflow listens for, newest first, to test it with. */
  "workflows.past": { input: {
  workflow: string;
  /** A text that is not saved. The version in force if left out. */
  text?: string | null;
}; output: {
  items: (PastEvent)[];
} };
  /** Stops a workflow from starting runs. Runs already started go on. Events it misses are kept, and can be replayed. */
  "workflows.pause": { input: {
  workflow: string;
}; output: {
  id: string;
  /** The team, repository or organization it belongs to. */
  place: Scope;
  /** Accountable for what it does. It can never do more than they can (ACC-12). */
  owner: string;
  name: string;
  about: string;
  status: WorkflowStatus;
  /** The version that runs. Versions count from 1. */
  version: number;
  /** The number of the newest version. One that waits to be accepted does not run yet. */
  latest?: number;
  /** A change to it waits until someone else accepts it. */
  reviewed?: boolean;
  /** The version that waits, if it is not kept in a repository. */
  waits?: WorkflowWaits | null;
  /** The file in its repository that says what it is, if it is kept there. */
  path?: string | null;
  /** The agent whose own work it is, given to it directly and not by a workflow that someone wrote. Plumbline keeps it in step with the agent, so nobody edits it. */
  of_agent?: string | null;
  /** The event kinds it listens to, and where. */
  listens: ((unknown)[])[];
  /** The components that it uses, so that whoever changes one knows for whom. */
  uses?: (string)[];
  /** Other workflows can run it, or use its step. */
  shared?: boolean;
  /** It is paused because an agent is that added or changed it, and goes on with that agent. */
  held?: boolean;
  /** Whoever paused it by hand. Then it waits for someone to turn it on, whatever else held it. */
  paused_by?: Author | null;
  /** Someone can start it with a run that failed, for an agent to look at (CI-9). */
  repairs?: boolean;
  /** Events that matched while it was paused. */
  missed: number;
  created_at: number;
  created_by: Author;
} };
  /** Steps of workflows that failed when they last ran, each with since when and in how many runs. Whoever is accountable for a workflow is told once when a problem begins, and not again for each run. */
  "workflows.problems": { input: {
  workflow?: string | null;
  /** Of every place you can see, if you name neither this nor a workflow. */
  place?: Scope | null;
  after?: string | null;
}; output: {
  items: (FailingStep)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** What to enter at another service, such as a cloud, so that it lets a workflow in without a stored key: who vouches for it, and by which exact subject the service recognises it in each case. Let in only the cases that need it. */
  "workflows.proofs": { input: {
  workflow: string;
  /** A branch of its repository to name in the answer. The default branch, if left out. */
  branch?: string | null;
}; output: {
  /** The address of the issuer, called provider by some. The service has to reach it. Absent where this Plumbline cannot vouch for anything. */
  issuer?: string | null;
  /** For how many minutes each proof can be used. */
  minutes: number;
  /** The services that the workflow names. Each checks that a proof is for it, as its audience. */
  services: (string)[];
  cases: (WorkflowProofCase)[];
} };
  /** Looks at the files of a repository and proposes a workflow that tests it. Nothing is saved: to accept it, save the text with `on` set. */
  "workflows.propose": { input: {
  repo: string;
}; output: {
  /** The workflow, ready to be saved. Absent if nothing in the repository says how to test it. */
  text?: string | null;
  /** What it does, and which file each part comes from. */
  parts: (WorkflowProposalPart)[];
  /** Folders that look like they need a check, but that say nothing about how to test them. */
  without: (string)[];
  /** The version it was made for. Absent while the repository is empty. */
  commit?: string | null;
  /** How many workflows the repository already has. */
  already: number;
} };
  /** The workflows that may put what they read in a place where people can see it who cannot read that place. */
  "workflows.publishing": { input: {
  /** The place they read, such as `repo:web` or `team:core`. */
  from: Scope;
}; output: {
  /** The workflows that may publish what they read here, and where. */
  items: (PublishingItem)[];
} };
  /** For other services: starts the workflow that listens for this request. It is let in by its signature and needs no account. */
  "workflows.receive": { input: {
  workflow: string;
  /** The name of the request in the workflow. */
  name: string;
  /** The request's body, exactly as it was signed. At most 64 KB. */
  body: string;
  /** HMAC-SHA256 of the body with the shared secret, in hexadecimal, with or without `sha256=`. */
  signature: string;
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
  id: string;
  /** Failures of earlier runs that this one has to try again (MQ-5). */
  cases?: (FailedCase)[];
  /** The part of a deployment that it carries out, if it was started for one. */
  deploys?: RunForDeployment | null;
  /** For a run that keeps a preview or a terminal open. */
  behind?: RunForDoor | null;
  /** For a test, which shows what the workflow would do. */
  trial?: RunTrial | null;
  workflow: string;
  version: number;
  place: Scope;
  name: string;
  state: RunState;
  /** In words, why it is where it is: what it waits for, or how it ended. */
  note: string;
  cause: RunCause;
  /** Runs about the same subject take turns (WF-11). */
  about: string;
  /** The earlier run that has to end before this one starts. */
  ahead?: string | null;
  /** The contents its checks speak about. */
  contents?: RepoContents | null;
  inputs: Record<string, unknown>;
  /** What it gives back to a run that started it. */
  output?: unknown;
  /** It succeeded, but an agent in it said that it did only a part of its work, or could not do it at all and the run went on without (FAC-11). */
  partly?: boolean;
  /** How many runs led to this one (WF-13). */
  depth: number;
  /** Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. */
  asked_by?: string | null;
  /** Who answered for its workflow when it started, or for the agent outside Plumbline that asked for it. It stays so when someone takes over, so a run always leads back to the same (G17). */
  answers?: Subject | null;
  /** Where its result will be read, if it sees only what everyone there may see (CHAT-8). */
  audience?: Scope | null;
  /** It is help for another run, and stays within what that could do (FAC-10). */
  within?: RunWithin | null;
  /** The workflows behind the run that started this one, each with its version. Whatever limits those because of who made them limits this too (CODE-18). */
  under?: ((unknown)[])[];
  /** It has executed or read untrusted content (ACC-14). */
  untrusted: boolean;
  /** It was so from its beginning, by what started it or the version it is about. Doing all of it again begins the same way, and not with what its own steps read later. */
  began_untrusted?: boolean;
  /** Its version is one that only a branch has, and not the one in force. */
  edited?: boolean;
  /** It only shows what would happen: no other workflow starts because of it. */
  rehearsal?: boolean;
  /** Any step was started, so stopping it cleans up. */
  started: boolean;
  pause?: RunPause | null;
  created_at: number;
  created_seq: number;
  started_at?: number | null;
  ended_at?: number | null;
  /** Milliseconds spent running, up to `since`. Waiting and pauses do not count. */
  worked: number;
  /** Milliseconds that its steps were ready and waited for a machine. */
  waited?: number;
  since?: number | null;
  limits: WorkflowLimits;
  /** The budgets it draws on, its own first. */
  draws: (string)[];
  /** Set aside for cleanup and not used yet, in millionths of a dollar. */
  cleanup_aside: number;
  /** Has a step run by an agent, so an emergency stop covers it. */
  has_agent: boolean;
  /** When it next looks at its own time limits. */
  alarm?: number | null;
} };
  /** Decides whether changes to a workflow that is on wait until someone other than their author accepts them. For workflows that are not kept in a repository, where pull requests do this. */
  "workflows.review": { input: {
  workflow: string;
  needed: boolean;
}; output: {
  id: string;
  /** The team, repository or organization it belongs to. */
  place: Scope;
  /** Accountable for what it does. It can never do more than they can (ACC-12). */
  owner: string;
  name: string;
  about: string;
  status: WorkflowStatus;
  /** The version that runs. Versions count from 1. */
  version: number;
  /** The number of the newest version. One that waits to be accepted does not run yet. */
  latest?: number;
  /** A change to it waits until someone else accepts it. */
  reviewed?: boolean;
  /** The version that waits, if it is not kept in a repository. */
  waits?: WorkflowWaits | null;
  /** The file in its repository that says what it is, if it is kept there. */
  path?: string | null;
  /** The agent whose own work it is, given to it directly and not by a workflow that someone wrote. Plumbline keeps it in step with the agent, so nobody edits it. */
  of_agent?: string | null;
  /** The event kinds it listens to, and where. */
  listens: ((unknown)[])[];
  /** The components that it uses, so that whoever changes one knows for whom. */
  uses?: (string)[];
  /** Other workflows can run it, or use its step. */
  shared?: boolean;
  /** It is paused because an agent is that added or changed it, and goes on with that agent. */
  held?: boolean;
  /** Whoever paused it by hand. Then it waits for someone to turn it on, whatever else held it. */
  paused_by?: Author | null;
  /** Someone can start it with a run that failed, for an agent to look at (CI-9). */
  repairs?: boolean;
  /** Events that matched while it was paused. */
  missed: number;
  created_at: number;
  created_by: Author;
} };
  /** Gives the text of a workflow that was changed as data, such as on the canvas. Only what changed is written again, so comments and order stay. Saves nothing. */
  "workflows.rewrite": { input: {
  place: Scope;
  /** The text as it was. Empty for a new workflow. */
  text: string;
  /** What the workflow should be. */
  definition: WorkflowDefinition;
}; output: {
  text: string;
} };
  /** Creates a workflow, or saves a new version of one. A new one does nothing until it is turned on. */
  "workflows.save": { input: {
  /** Leave out to create one. */
  workflow?: string | null;
  /** Where to create it, such as `team:core`. It cannot be moved later. */
  place?: Scope | null;
  /** The workflow in TOML. `workflows.check` says what is wrong with it, if anything. */
  text: string;
  /** Also turns a new one on, which takes manage access. */
  on?: boolean;
}; output: {
  id: string;
  /** The team, repository or organization it belongs to. */
  place: Scope;
  /** Accountable for what it does. It can never do more than they can (ACC-12). */
  owner: string;
  name: string;
  about: string;
  status: WorkflowStatus;
  /** The version that runs. Versions count from 1. */
  version: number;
  /** The number of the newest version. One that waits to be accepted does not run yet. */
  latest?: number;
  /** A change to it waits until someone else accepts it. */
  reviewed?: boolean;
  /** The version that waits, if it is not kept in a repository. */
  waits?: WorkflowWaits | null;
  /** The file in its repository that says what it is, if it is kept there. */
  path?: string | null;
  /** The agent whose own work it is, given to it directly and not by a workflow that someone wrote. Plumbline keeps it in step with the agent, so nobody edits it. */
  of_agent?: string | null;
  /** The event kinds it listens to, and where. */
  listens: ((unknown)[])[];
  /** The components that it uses, so that whoever changes one knows for whom. */
  uses?: (string)[];
  /** Other workflows can run it, or use its step. */
  shared?: boolean;
  /** It is paused because an agent is that added or changed it, and goes on with that agent. */
  held?: boolean;
  /** Whoever paused it by hand. Then it waits for someone to turn it on, whatever else held it. */
  paused_by?: Author | null;
  /** Someone can start it with a run that failed, for an agent to look at (CI-9). */
  repairs?: boolean;
  /** Events that matched while it was paused. */
  missed: number;
  created_at: number;
  created_by: Author;
} };
  /** Starts a workflow by hand with values for its inputs, if the workflow allows that. */
  "workflows.start": { input: {
  workflow: string;
  inputs?: Record<string, unknown>;
  /** The exact version it is about. For the workflow of a repository, the newest of the default branch if left out. */
  contents?: RepoContents | null;
}; output: {
  id: string;
  /** Failures of earlier runs that this one has to try again (MQ-5). */
  cases?: (FailedCase)[];
  /** The part of a deployment that it carries out, if it was started for one. */
  deploys?: RunForDeployment | null;
  /** For a run that keeps a preview or a terminal open. */
  behind?: RunForDoor | null;
  /** For a test, which shows what the workflow would do. */
  trial?: RunTrial | null;
  workflow: string;
  version: number;
  place: Scope;
  name: string;
  state: RunState;
  /** In words, why it is where it is: what it waits for, or how it ended. */
  note: string;
  cause: RunCause;
  /** Runs about the same subject take turns (WF-11). */
  about: string;
  /** The earlier run that has to end before this one starts. */
  ahead?: string | null;
  /** The contents its checks speak about. */
  contents?: RepoContents | null;
  inputs: Record<string, unknown>;
  /** What it gives back to a run that started it. */
  output?: unknown;
  /** It succeeded, but an agent in it said that it did only a part of its work, or could not do it at all and the run went on without (FAC-11). */
  partly?: boolean;
  /** How many runs led to this one (WF-13). */
  depth: number;
  /** Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. */
  asked_by?: string | null;
  /** Who answered for its workflow when it started, or for the agent outside Plumbline that asked for it. It stays so when someone takes over, so a run always leads back to the same (G17). */
  answers?: Subject | null;
  /** Where its result will be read, if it sees only what everyone there may see (CHAT-8). */
  audience?: Scope | null;
  /** It is help for another run, and stays within what that could do (FAC-10). */
  within?: RunWithin | null;
  /** The workflows behind the run that started this one, each with its version. Whatever limits those because of who made them limits this too (CODE-18). */
  under?: ((unknown)[])[];
  /** It has executed or read untrusted content (ACC-14). */
  untrusted: boolean;
  /** It was so from its beginning, by what started it or the version it is about. Doing all of it again begins the same way, and not with what its own steps read later. */
  began_untrusted?: boolean;
  /** Its version is one that only a branch has, and not the one in force. */
  edited?: boolean;
  /** It only shows what would happen: no other workflow starts because of it. */
  rehearsal?: boolean;
  /** Any step was started, so stopping it cleans up. */
  started: boolean;
  pause?: RunPause | null;
  created_at: number;
  created_seq: number;
  started_at?: number | null;
  ended_at?: number | null;
  /** Milliseconds spent running, up to `since`. Waiting and pauses do not count. */
  worked: number;
  /** Milliseconds that its steps were ready and waited for a machine. */
  waited?: number;
  since?: number | null;
  limits: WorkflowLimits;
  /** The budgets it draws on, its own first. */
  draws: (string)[];
  /** Set aside for cleanup and not used yet, in millionths of a dollar. */
  cleanup_aside: number;
  /** Has a step run by an agent, so an emergency stop covers it. */
  has_agent: boolean;
  /** When it next looks at its own time limits. */
  alarm?: number | null;
} };
  /** Makes you accountable for a workflow. From then on it can do no more than you can, and runs go on that waited because its owner had left. */
  "workflows.take_over": { input: {
  workflow: string;
}; output: {
  id: string;
  /** The team, repository or organization it belongs to. */
  place: Scope;
  /** Accountable for what it does. It can never do more than they can (ACC-12). */
  owner: string;
  name: string;
  about: string;
  status: WorkflowStatus;
  /** The version that runs. Versions count from 1. */
  version: number;
  /** The number of the newest version. One that waits to be accepted does not run yet. */
  latest?: number;
  /** A change to it waits until someone else accepts it. */
  reviewed?: boolean;
  /** The version that waits, if it is not kept in a repository. */
  waits?: WorkflowWaits | null;
  /** The file in its repository that says what it is, if it is kept there. */
  path?: string | null;
  /** The agent whose own work it is, given to it directly and not by a workflow that someone wrote. Plumbline keeps it in step with the agent, so nobody edits it. */
  of_agent?: string | null;
  /** The event kinds it listens to, and where. */
  listens: ((unknown)[])[];
  /** The components that it uses, so that whoever changes one knows for whom. */
  uses?: (string)[];
  /** Other workflows can run it, or use its step. */
  shared?: boolean;
  /** It is paused because an agent is that added or changed it, and goes on with that agent. */
  held?: boolean;
  /** Whoever paused it by hand. Then it waits for someone to turn it on, whatever else held it. */
  paused_by?: Author | null;
  /** Someone can start it with a run that failed, for an agent to look at (CI-9). */
  repairs?: boolean;
  /** Events that matched while it was paused. */
  missed: number;
  created_at: number;
  created_by: Author;
} };
  /** The tests of a workflow, newest first. They are not among its runs. */
  "workflows.tests": { input: {
  workflow: string;
  after?: string | null;
}; output: {
  items: (Run)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Shows what a workflow would do for a past or a made-up event, without doing it. Each step only says what it would do and cost, unless you let it act or give it a result. */
  "workflows.try": { input: {
  workflow: string;
  /** A text that is not saved. The version in force if left out. */
  text?: string | null;
  /** Something that happened. Started by hand if left out. */
  event?: TryEvent | null;
  inputs?: Record<string, unknown>;
  /** The exact version of a repository it is about, if the event does not say. */
  contents?: RepoContents | null;
  /** Steps that do more than say what they would do, by their `id`. Letting one act needs manage access, and it acts as you. */
  steps?: Record<string, TrialStep>;
}; output: {
  id: string;
  /** Failures of earlier runs that this one has to try again (MQ-5). */
  cases?: (FailedCase)[];
  /** The part of a deployment that it carries out, if it was started for one. */
  deploys?: RunForDeployment | null;
  /** For a run that keeps a preview or a terminal open. */
  behind?: RunForDoor | null;
  /** For a test, which shows what the workflow would do. */
  trial?: RunTrial | null;
  workflow: string;
  version: number;
  place: Scope;
  name: string;
  state: RunState;
  /** In words, why it is where it is: what it waits for, or how it ended. */
  note: string;
  cause: RunCause;
  /** Runs about the same subject take turns (WF-11). */
  about: string;
  /** The earlier run that has to end before this one starts. */
  ahead?: string | null;
  /** The contents its checks speak about. */
  contents?: RepoContents | null;
  inputs: Record<string, unknown>;
  /** What it gives back to a run that started it. */
  output?: unknown;
  /** It succeeded, but an agent in it said that it did only a part of its work, or could not do it at all and the run went on without (FAC-11). */
  partly?: boolean;
  /** How many runs led to this one (WF-13). */
  depth: number;
  /** Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. */
  asked_by?: string | null;
  /** Who answered for its workflow when it started, or for the agent outside Plumbline that asked for it. It stays so when someone takes over, so a run always leads back to the same (G17). */
  answers?: Subject | null;
  /** Where its result will be read, if it sees only what everyone there may see (CHAT-8). */
  audience?: Scope | null;
  /** It is help for another run, and stays within what that could do (FAC-10). */
  within?: RunWithin | null;
  /** The workflows behind the run that started this one, each with its version. Whatever limits those because of who made them limits this too (CODE-18). */
  under?: ((unknown)[])[];
  /** It has executed or read untrusted content (ACC-14). */
  untrusted: boolean;
  /** It was so from its beginning, by what started it or the version it is about. Doing all of it again begins the same way, and not with what its own steps read later. */
  began_untrusted?: boolean;
  /** Its version is one that only a branch has, and not the one in force. */
  edited?: boolean;
  /** It only shows what would happen: no other workflow starts because of it. */
  rehearsal?: boolean;
  /** Any step was started, so stopping it cleans up. */
  started: boolean;
  pause?: RunPause | null;
  created_at: number;
  created_seq: number;
  started_at?: number | null;
  ended_at?: number | null;
  /** Milliseconds spent running, up to `since`. Waiting and pauses do not count. */
  worked: number;
  /** Milliseconds that its steps were ready and waited for a machine. */
  waited?: number;
  since?: number | null;
  limits: WorkflowLimits;
  /** The budgets it draws on, its own first. */
  draws: (string)[];
  /** Set aside for cleanup and not used yet, in millionths of a dollar. */
  cleanup_aside: number;
  /** Has a step run by an agent, so an emergency stop covers it. */
  has_agent: boolean;
  /** When it next looks at its own time limits. */
  alarm?: number | null;
} };
  /** Lets a workflow start runs. Whoever first turns it on becomes accountable for it. */
  "workflows.turn_on": { input: {
  workflow: string;
}; output: {
  id: string;
  /** The team, repository or organization it belongs to. */
  place: Scope;
  /** Accountable for what it does. It can never do more than they can (ACC-12). */
  owner: string;
  name: string;
  about: string;
  status: WorkflowStatus;
  /** The version that runs. Versions count from 1. */
  version: number;
  /** The number of the newest version. One that waits to be accepted does not run yet. */
  latest?: number;
  /** A change to it waits until someone else accepts it. */
  reviewed?: boolean;
  /** The version that waits, if it is not kept in a repository. */
  waits?: WorkflowWaits | null;
  /** The file in its repository that says what it is, if it is kept there. */
  path?: string | null;
  /** The agent whose own work it is, given to it directly and not by a workflow that someone wrote. Plumbline keeps it in step with the agent, so nobody edits it. */
  of_agent?: string | null;
  /** The event kinds it listens to, and where. */
  listens: ((unknown)[])[];
  /** The components that it uses, so that whoever changes one knows for whom. */
  uses?: (string)[];
  /** Other workflows can run it, or use its step. */
  shared?: boolean;
  /** It is paused because an agent is that added or changed it, and goes on with that agent. */
  held?: boolean;
  /** Whoever paused it by hand. Then it waits for someone to turn it on, whatever else held it. */
  paused_by?: Author | null;
  /** Someone can start it with a run that failed, for an agent to look at (CI-9). */
  repairs?: boolean;
  /** Events that matched while it was paused. */
  missed: number;
  created_at: number;
  created_by: Author;
} };
  /** Every saved version of a workflow, oldest first. To restore one, save its text again. */
  "workflows.versions": { input: {
  workflow: string;
  after?: string | null;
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

export const ops: Record<OpName, { title: string; about: string; query: boolean; destructive: boolean; needs: string[]; fields: Record<string, Kind> }> = {
  "access.add_member": { title: "Add member", about: "Creates an agent with a sponsor, or adds a person who will sign in later. To invite a person, use access.invite.", query: false, destructive: false, needs: ["name","kind"], fields: {"name":"text","kind":"text","role":"text","sponsor":"json","about":"text"} },
  "access.add_to_team": { title: "Add to team", about: "Puts a member in a team, with everything the team can reach.", query: false, destructive: true, needs: ["team","member"], fields: {"team":"text","member":"text"} },
  "access.add_token": { title: "Create access token", about: "Creates a token for signing in from a program, limited to what you choose. It never does more than the member can, and what it does is shown as done by it.", query: false, destructive: false, needs: ["name","hash"], fields: {"name":"text","hash":"text","member":"text","caps":"json","expires":"json"} },
  "access.answer_review": { title: "Answer access review", about: "Confirms that someone or something keeps its access, or ends it at once. Nobody confirms their own access, unless there is no one else.", query: false, destructive: true, needs: ["review","things","keep"], fields: {"review":"text","things":"texts","keep":"flag","why":"text"} },
  "access.audit": { title: "Audit log", about: "Who changed access, policy, secrets and members, when and through which route, newest first. For administrators. Follow `next` to export all of it.", query: true, destructive: false, needs: [], fields: {"member":"text","object":"text","event":"text","since":"json","until":"json","everything":"flag","before":"json","limit":"json"} },
  "access.change_organization": { title: "Change organization", about: "Changes the organization's name, or whether content by any member is trusted, which only a person can.", query: false, destructive: true, needs: [], fields: {"name":"text","trusts_members":"flag"} },
  "access.change_team": { title: "Change team", about: "Renames a team or changes who can read it without being invited.", query: false, destructive: true, needs: ["team"], fields: {"team":"text","name":"text","visibility":"text"} },
  "access.create_team": { title: "New team", about: "Creates a team, with you in it and managing it. Everyone in a team can write to it.", query: false, destructive: false, needs: ["name","handle"], fields: {"name":"text","handle":"text","visibility":"text"} },
  "access.explain": { title: "Why can they do this?", about: "Says whether a member can do something to an object, and which rule decides it. For yourself, or for anyone where you have manage access.", query: true, destructive: false, needs: ["member","object"], fields: {"member":"text","object":"text","action":"text"} },
  "access.follow_group": { title: "Follow a group", about: "Makes the people in a team those in a group of the identity provider, now and whenever the group changes, or stops that. Agents in the team stay. The answer says who joins, who leaves, and who gains and loses access to what. Ask for a preview to see that first.", query: false, destructive: true, needs: ["team"], fields: {"team":"text","group":"text","why":"text"} },
  "access.give": { title: "Give access", about: "Sets what a member or team can do in a team, repository or channel.", query: false, destructive: true, needs: ["place","to","level"], fields: {"place":"text","to":"json","level":"text","why":"text"} },
  "access.groups": { title: "Groups of the identity provider", about: "The groups that the organization's identity provider has told about, for choosing which one a team follows. For those who manage the team.", query: true, destructive: false, needs: ["team"], fields: {"team":"text"} },
  "access.held_up": { title: "What is held up", about: "What should have followed from something that happened and failed, such as telling another service. Each is tried again every minute. For administrators. If something stays here, its cause is in what the server prints.", query: true, destructive: false, needs: [], fields: {} },
  "access.invitations": { title: "Invitations", about: "Open invitations you can withdraw.", query: true, destructive: false, needs: [], fields: {"after":"text"} },
  "access.invite": { title: "Invite", about: "Invites a person to the organization by email, by a link, or both. Whoever manages a place can invite guests to it.", query: false, destructive: false, needs: [], fields: {"email":"text","hash":"text","role":"text","place":"text","level":"text","days":"json"} },
  "access.me": { title: "Who am I", about: "The member you are signed in as.", query: true, destructive: false, needs: [], fields: {} },
  "access.member": { title: "Member", about: "One member: their profile, teams, access, and the agents they answer for.", query: true, destructive: false, needs: ["member"], fields: {"member":"text"} },
  "access.members": { title: "Members", about: "Everyone in the organization, people and agents. A guest sees those they share a place with.", query: true, destructive: false, needs: [], fields: {"after":"text","left":"flag","limit":"json"} },
  "access.organization": { title: "Organization", about: "The organization's name and settings.", query: true, destructive: false, needs: [], fields: {} },
  "access.picture": { title: "Picture", about: "A member's picture.", query: true, destructive: false, needs: ["member"], fields: {"member":"text"} },
  "access.pictures": { title: "Pictures", about: "Which members have a picture. Get one with access.picture.", query: true, destructive: false, needs: [], fields: {} },
  "access.place": { title: "Who has access", about: "Who was given access to a team, repository or channel, and who can read it without that. Owners and administrators manage every place except private channels.", query: true, destructive: false, needs: ["place"], fields: {"place":"text"} },
  "access.place_team": { title: "Put team inside another", about: "Puts a team inside another one, so that everyone in it also has what the other was given, or takes it out again. The answer says who gains and who loses access to what. Ask for a preview to see that first.", query: false, destructive: true, needs: ["team"], fields: {"team":"text","inside":"text","why":"text"} },
  "access.remove_from_team": { title: "Remove from team", about: "Takes a member out of a team, or lets you leave it. What they were given directly stays.", query: false, destructive: true, needs: ["team","member"], fields: {"team":"text","member":"text","why":"text"} },
  "access.remove_member": { title: "Remove from organization", about: "Takes someone out of the organization, or lets you leave it. Their access and tokens end at once, their agents pause, and what they made stays.", query: false, destructive: true, needs: ["member"], fields: {"member":"text","why":"text"} },
  "access.review": { title: "Access review", about: "One review: what is reviewed, who added it, when it was last used, what it reaches, and what was answered. What is not used comes first. Follow `next` to export all of it.", query: true, destructive: false, needs: ["review"], fields: {"review":"text","show":"text","after":"text"} },
  "access.review_rules": { title: "When access is reviewed", about: "How often access is reviewed, what is reviewed, and what happens to what nobody confirms.", query: true, destructive: false, needs: [], fields: {} },
  "access.reviews": { title: "Access reviews", about: "Reviews of who and what has access, newest first: all of them for administrators, and for others those that wait for them.", query: true, destructive: false, needs: [], fields: {"after":"text"} },
  "access.revoke_token": { title: "Revoke access token", about: "Stops an access token, and any made with it, from working at once. Administrators can revoke anyone's.", query: false, destructive: true, needs: ["client"], fields: {"client":"text"} },
  "access.set_profile": { title: "Edit profile", about: "Changes the name, description or picture of you, or of an agent you answer for.", query: false, destructive: false, needs: ["member"], fields: {"member":"text","name":"text","about":"text","picture":"text"} },
  "access.set_provisioning": { title: "Let the provider manage members", about: "Lets the identity provider add and remove members by itself, with SCIM, using a secret you give it.", query: false, destructive: true, needs: [], fields: {"hash":"text"} },
  "access.set_review_rules": { title: "Set when access is reviewed", about: "Decides how often access is reviewed, what is reviewed, and whether what nobody confirms in time ends. The last owner never loses access that way.", query: false, destructive: true, needs: ["every_days","reason"], fields: {"every_days":"json","days":"json","kinds":"texts","ends":"flag","reason":"text"} },
  "access.set_role": { title: "Change role", about: "Changes a member's role in the organization. Only an owner can appoint or change owners and administrators.", query: false, destructive: true, needs: ["member","role"], fields: {"member":"text","role":"text","why":"text"} },
  "access.set_single_sign_on": { title: "Set up single sign-on", about: "Lets members sign in through an identity provider, with OpenID Connect or SAML, and can require it.", query: false, destructive: true, needs: [], fields: {"provider":"json","required":"flag","joins":"flag"} },
  "access.set_sponsor": { title: "Become sponsor", about: "Makes you, another person or a team accountable for an agent. A paused agent continues with whatever its new sponsor can do.", query: false, destructive: true, needs: ["agent"], fields: {"agent":"text","sponsor":"json"} },
  "access.single_sign_on": { title: "Single sign-on", about: "How members sign in through the organization's identity provider.", query: true, destructive: false, needs: [], fields: {} },
  "access.start_review": { title: "Review access now", about: "Puts everything that gives access to the people who manage it, to keep or to end. For administrators. What happens to what nobody confirms is said by the rules for reviews.", query: false, destructive: false, needs: [], fields: {"kinds":"texts","days":"json"} },
  "access.team": { title: "Team", about: "One team: who is in it and what it can reach.", query: true, destructive: false, needs: ["team"], fields: {"team":"text"} },
  "access.teams": { title: "Teams", about: "The teams you can see.", query: true, destructive: false, needs: [], fields: {"after":"text"} },
  "access.tokens": { title: "Access tokens", about: "Access tokens of you or an agent you answer for: what each is limited to and when it was last used.", query: true, destructive: false, needs: [], fields: {"member":"text"} },
  "access.who": { title: "Who did this", about: "The names to show beside something: the member, their sponsor if it is an agent, and the program that acted for them.", query: true, destructive: false, needs: ["member"], fields: {"member":"text","client":"text","run":"text"} },
  "access.withdraw_invitation": { title: "Withdraw invitation", about: "Stops an invitation from being accepted.", query: false, destructive: true, needs: ["invitation"], fields: {"invitation":"text"} },
  "account.cancel_recovery": { title: "Stop recovery", about: "Stops someone who has only your email address from getting your account.", query: false, destructive: false, needs: [], fields: {} },
  "account.create_organization": { title: "New organization", about: "Creates an organization, with you as its owner. It is among your organizations a moment later.", query: false, destructive: false, needs: ["name","handle"], fields: {"name":"text","handle":"text"} },
  "account.delete": { title: "Delete your account", about: "Takes you out of every organization and deletes your account. What you wrote and made stays, under a neutral name.", query: false, destructive: true, needs: [], fields: {} },
  "account.devices": { title: "Signed-in devices", about: "Where you are signed in, and when each was last used. Programs with an access token are listed with the tokens of each organization.", query: true, destructive: false, needs: [], fields: {} },
  "account.edit": { title: "Edit your name", about: "Changes the name new organizations know you by. Your name in an organization you are in is changed there.", query: false, destructive: false, needs: ["name"], fields: {"name":"text"} },
  "account.join": { title: "Join organization", about: "Accepts an invitation. The organization is among yours a moment later, or says there why not.", query: false, destructive: false, needs: ["org"], fields: {"org":"text","secret":"text","invitation":"text"} },
  "account.me": { title: "Your account", about: "Your name, addresses, and ways to sign in, in every organization.", query: true, destructive: false, needs: [], fields: {} },
  "account.organizations": { title: "Your organizations", about: "The organizations you are in, and those you are creating or joining.", query: true, destructive: false, needs: [], fields: {} },
  "account.remove_email": { title: "Remove email address", about: "Takes an address off your account. One has to stay, for getting the account back.", query: false, destructive: true, needs: ["email"], fields: {"email":"text"} },
  "account.remove_passkey": { title: "Remove passkey", about: "Stops a passkey from signing you in.", query: false, destructive: true, needs: ["passkey"], fields: {"passkey":"text"} },
  "account.remove_password": { title: "Remove password", about: "Stops your password from signing you in.", query: false, destructive: true, needs: [], fields: {} },
  "account.set_recovery_code": { title: "Get a new recovery code", about: "Replaces the code that gives you your account back if you lose every other way in.", query: false, destructive: true, needs: ["hash"], fields: {"hash":"text"} },
  "account.sign_out": { title: "Sign out", about: "Signs out one device, or every other device, at once.", query: false, destructive: true, needs: [], fields: {"device":"text"} },
  "activity.list": { title: "Activity", about: "What happened in the organization, with who did it and through which route. Ask again with the position it reached to catch up without missing anything.", query: true, destructive: false, needs: [], fields: {"after":"json","before":"json","subject":"text","kinds":"texts","by":"text","whose":"text","limit":"json"} },
  "agents.accept_memory": { title: "Accept what an agent remembers", about: "Says that something an agent learned from outside can be relied on. Until a person does this, trusted runs do not use it.", query: false, destructive: false, needs: ["agent","memory"], fields: {"agent":"text","memory":"text"} },
  "agents.add_ready_made": { title: "Add ready-made workflow", about: "Creates a workflow that comes with the product, and the agents that work in it. You answer for both. It starts nothing until it is turned on.", query: false, destructive: false, needs: ["ready_made"], fields: {"ready_made":"text","team":"text","repo":"text","channel":"text","zone":"text","turn_on":"flag"} },
  "agents.assign": { title: "Assign a task to an agent", about: "Starts an agent on a task of its own. It can do no more for you than you could, and tells how it went when it is done.", query: false, destructive: false, needs: ["agent","task"], fields: {"agent":"text","task":"text","about":"text","place":"text","dollars":"json"} },
  "agents.check": { title: "Check an agent", about: "Finds the mistakes in the description of an agent without saving it, and turns its text into a form or a form into text.", query: true, destructive: false, needs: [], fields: {"text":"text","definition":"json"} },
  "agents.compare": { title: "Compare versions of an agent", about: "Has two versions of an agent do the same past tasks again, to compare how they went, what they cost and how long they took. They only rehearse: nothing they do is kept. It costs what the models cost, for each version and task.", query: false, destructive: false, needs: ["agent","first","second"], fields: {"agent":"text","first":"json","second":"json","tasks":"texts","most":"json","dollars":"json"} },
  "agents.comparison": { title: "Comparison of two versions", about: "How two versions of an agent did on the same past tasks: how each task went, what it cost and how long it took. It says how many tasks count, and names a better version only if there were enough.", query: true, destructive: false, needs: ["comparison"], fields: {"comparison":"text"} },
  "agents.comparisons": { title: "Comparisons of an agent", about: "Which versions of an agent were compared with each other, the latest first.", query: true, destructive: false, needs: ["agent"], fields: {"agent":"text"} },
  "agents.correct_memory": { title: "Correct what an agent remembers", about: "Changes one thing that an agent remembers. It works by your words from its next task on.", query: false, destructive: false, needs: ["agent","memory","text"], fields: {"agent":"text","memory":"text","text":"text"} },
  "agents.draft": { title: "Write from a description", about: "Has a model write a workflow or an agent from what you want in your own words, or change one you have. It takes a moment: read it with agents.get_draft. Nothing is saved until you save the text.", query: false, destructive: false, needs: ["what","wish"], fields: {"what":"text","wish":"text","text":"text","place":"text","model":"text"} },
  "agents.flow": { title: "Flow of work", about: "All work of all workflows at once: what is waiting, running, blocked on a person and done, with how much ended, what failed and what it cost.", query: true, destructive: false, needs: [], fields: {"place":"text","days":"json"} },
  "agents.forget": { title: "Make an agent forget", about: "Removes one thing that an agent remembers, or everything that you can see of it. It cannot be brought back.", query: false, destructive: true, needs: ["agent"], fields: {"agent":"text","memory":"text"} },
  "agents.get": { title: "Agent", about: "One agent: how it should work, its model, what it may use and where, its limits, and who answers for it.", query: true, destructive: false, needs: ["agent"], fields: {"agent":"text","version":"json"} },
  "agents.get_draft": { title: "Read a draft", about: "What became of a workflow or an agent that you had written from a description.", query: true, destructive: false, needs: ["draft"], fields: {"draft":"text"} },
  "agents.judge": { title: "Judge a task", about: "Says which version did a task better, after reading what both did. That counts instead of how the agents say it went.", query: false, destructive: false, needs: ["comparison","task"], fields: {"comparison":"text","task":"text","better":"text"} },
  "agents.lift_stop": { title: "Lift emergency stop", about: "Lets agents work again. Runs that were paused stay paused unless you choose to continue them all.", query: false, destructive: false, needs: ["place"], fields: {"place":"text","resume":"flag"} },
  "agents.list": { title: "Agents", about: "The agents of the organization: what each is for, the model it thinks with, and who answers for it.", query: true, destructive: false, needs: [], fields: {} },
  "agents.memory": { title: "What an agent remembers", about: "What an agent keeps from one task to the next, and where each thing came from. You see what came only from places that you can read.", query: true, destructive: false, needs: ["agent"], fields: {"agent":"text","search":"text","after":"json"} },
  "agents.quality": { title: "Quality of work", about: "What became of the changes that a workflow or an agent made: how many were merged, taken back, sent back by a reviewer or abandoned, about how much time people spent on them, and what a merged change cost. Only work in places you can read is counted.", query: true, destructive: false, needs: [], fields: {"workflow":"text","agent":"text","weeks":"json"} },
  "agents.ready_made": { title: "Ready-made workflows", about: "Workflows that you can add as they are, with the agents that work in them. Once added, they are yours to change.", query: true, destructive: false, needs: [], fields: {} },
  "agents.save": { title: "Save agent", about: "Creates an agent from its text or its form, or saves a new version of one. You answer for an agent you create, and it can never do more than you can. Where you manage a place it asks for, it is given access there.", query: false, destructive: false, needs: [], fields: {"agent":"text","text":"text","definition":"json","sponsor":"json"} },
  "agents.set_limit": { title: "Change an agent's limit", about: "Changes the most a working agent may cost in this step. The budgets of its run, workflow, team and organization still hold.", query: false, destructive: false, needs: ["run","at","dollars"], fields: {"run":"text","at":"json","item":"json","dollars":"json"} },
  "agents.stop_all": { title: "Stop all agents", about: "Stops all agent activity in a place at once. Every agent run there pauses, nothing is cleaned up, and no new one starts until it is lifted.", query: false, destructive: true, needs: ["place"], fields: {"place":"text"} },
  "agents.tell": { title: "Tell a working agent", about: "Sends a message to an agent while it works. It reads it before it goes on thinking, and treats it as part of its task.", query: false, destructive: false, needs: ["run","at","text"], fields: {"run":"text","at":"json","item":"json","text":"text"} },
  "agents.transcript": { title: "Record of an agent", about: "Everything an agent was told, said, did and got back in a step of a run, in order. It can be searched.", query: true, destructive: false, needs: ["run","at"], fields: {"run":"text","at":"json","item":"json","from":"json","search":"text"} },
  "agents.versions": { title: "Versions of an agent", about: "Every version of an agent, newest first, with who saved it and when.", query: true, destructive: false, needs: ["agent"], fields: {"agent":"text","version":"json"} },
  "agents.work": { title: "Agent at work", about: "How far an agent is with its step of a run: its plan, what it does now, and what it cost so far.", query: true, destructive: false, needs: ["run","at"], fields: {"run":"text","at":"json","item":"json"} },
  "budgets.get": { title: "Budget", about: "What a team, repository, workflow, agent, run or the organization may spend, and has spent. Amounts are in millionths of a dollar.", query: true, destructive: false, needs: ["budget"], fields: {"budget":"text"} },
  "budgets.list": { title: "Budgets", about: "The budgets of teams, repositories, workflows and the organization that you can see. Those of single runs are on the run.", query: true, destructive: false, needs: [], fields: {"place":"text","after":"text"} },
  "budgets.set": { title: "Set budget", about: "Limits what a team, repository, workflow, agent, run or the organization may spend. Work that does not fit is paused, not lost, and goes on when you raise the budget. An agent can lower a budget, and cannot raise one that its own work may count against.", query: false, destructive: false, needs: ["budget","dollars"], fields: {"budget":"text","dollars":"json","days":"json"} },
  "chat.add_emoji": { title: "Add emoji", about: "Adds a picture that everyone in the organization can use as an emoji.", query: false, destructive: false, needs: ["name","base64"], fields: {"name":"text","base64":"text"} },
  "chat.add_members": { title: "Add to channel", about: "Adds members or whole teams to a channel. In a private channel, or for a guest or a team, this needs manage access.", query: false, destructive: false, needs: ["channel"], fields: {"channel":"text","members":"texts","teams":"texts"} },
  "chat.archive_channel": { title: "Archive channel", about: "Closes a channel to new messages, or opens it again. Everything in it stays and can be searched.", query: false, destructive: false, needs: ["channel","archived"], fields: {"channel":"text","archived":"flag"} },
  "chat.arrange_channels": { title: "Arrange channels", about: "Marks channels you are in as favorites, or puts them in one of your sections, several at once. Only you see this order.", query: false, destructive: false, needs: ["channels"], fields: {"channels":"texts","favorite":"flag","section":"text"} },
  "chat.catch_up": { title: "Catch up", about: "What happened in a conversation since you last read it: who wrote, what was decided or became work, and the messages that matter most. Every item is an original message, and nothing is written by a model.", query: true, destructive: false, needs: ["conversation"], fields: {"conversation":"text","since":"json","from":"json"} },
  "chat.changes": { title: "Changes in a conversation", about: "What was posted, edited, deleted or reacted to since you last looked. Ask again from the position you get, and nothing is missed or repeated, however long you were away.", query: true, destructive: false, needs: ["conversation","after"], fields: {"conversation":"text","after":"json","limit":"json"} },
  "chat.channel": { title: "Channel details", about: "A channel, who is in it, and how long its messages are kept.", query: true, destructive: false, needs: ["channel"], fields: {"channel":"text"} },
  "chat.channels": { title: "Channels", about: "Channels you can see and may join, by name, whether or not you are in them.", query: true, destructive: false, needs: [], fields: {"archived":"flag","text":"text","joined":"flag","after":"text"} },
  "chat.connect_channel": { title: "Connect a shared channel", about: "Takes up another organization's offer to share a channel, from the link they sent. Then choose who of this organization is in it.", query: false, destructive: false, needs: ["host","share","hash"], fields: {"host":"text","share":"text","hash":"text","members":"texts"} },
  "chat.create_channel": { title: "New channel", about: "Creates a channel, with you managing it. Anyone in the organization can find and join it, unless it is private.", query: false, destructive: false, needs: ["name"], fields: {"name":"text","purpose":"text","private":"flag","teams":"texts","members":"texts"} },
  "chat.delete": { title: "Delete message", about: "Deletes a message you wrote, or any message in a place you manage. Its text and files are gone for good, and a mark says that it was there.", query: false, destructive: true, needs: ["message"], fields: {"message":"text"} },
  "chat.delete_group": { title: "Delete group", about: "Deletes a group. Messages that mentioned it stay as they are.", query: false, destructive: true, needs: ["handle"], fields: {"handle":"text"} },
  "chat.delete_section": { title: "Delete section", about: "Removes one of your sections. You stay in its channels, which go back to the others.", query: false, destructive: true, needs: ["section"], fields: {"section":"text"} },
  "chat.disconnect_channel": { title: "Leave a shared channel", about: "Ends this organization's part in a channel that another one shares. Its members lose access to it. What they wrote stays there.", query: false, destructive: true, needs: ["share"], fields: {"share":"text"} },
  "chat.drafts": { title: "Drafts", about: "Messages you began and have not sent.", query: true, destructive: false, needs: [], fields: {} },
  "chat.edit": { title: "Edit message", about: "Changes a message you wrote. It is marked as edited. An agent also uses this to move its progress on, which is not marked.", query: false, destructive: false, needs: ["message"], fields: {"message":"text","text":"text","progress":"json","reaches":"json"} },
  "chat.edit_channel": { title: "Edit channel", about: "Changes a channel's name, purpose, topic, or how long its messages are kept. What you leave out stays as it is. Anyone who can write can set the topic.", query: false, destructive: false, needs: ["channel"], fields: {"channel":"text","name":"text","purpose":"text","topic":"text","keep_days":"json"} },
  "chat.emoji": { title: "Emoji", about: "The organization's own emoji.", query: true, destructive: false, needs: [], fields: {"after":"text"} },
  "chat.follow": { title: "Follow", about: "Follows a thread or an object's discussion, so that new replies show as unread, or stops that. Taking part follows by itself.", query: false, destructive: false, needs: ["conversation","follow"], fields: {"conversation":"text","follow":"flag"} },
  "chat.get": { title: "Message", about: "One message and the conversation it is in.", query: true, destructive: false, needs: ["message"], fields: {"message":"text"} },
  "chat.groups": { title: "Groups", about: "Groups of members that can be mentioned under one name.", query: true, destructive: false, needs: [], fields: {"after":"text"} },
  "chat.join_channel": { title: "Join channel", about: "Joins a public channel, so that you can write in it and see what is new.", query: false, destructive: false, needs: ["channel"], fields: {"channel":"text"} },
  "chat.keep_channels": { title: "Stay in channels", about: "Says that you want to stay in channels that you have not read for a while. Leaving them is not suggested again for three months.", query: false, destructive: false, needs: ["channels"], fields: {"channels":"texts"} },
  "chat.leave_channel": { title: "Leave channel", about: "Leaves a channel. You can join a public one again, but have to be invited to a private one.", query: false, destructive: false, needs: ["channel"], fields: {"channel":"text"} },
  "chat.leave_channels": { title: "Leave channels", about: "Leaves several channels at once, and says for each that you are still in why that is. You can join public ones again, but have to be invited to private ones.", query: false, destructive: false, needs: ["channels"], fields: {"channels":"texts"} },
  "chat.linked": { title: "Mentioned in", about: "Messages you can read that link to an object, show its discussion, or that it was made from, newest first.", query: true, destructive: false, needs: ["object"], fields: {"object":"text","after":"text"} },
  "chat.make_document": { title: "Make a document", about: "Creates a document from a message, or from its whole thread, for a team to go on writing in. The document links back, and the message links to it. What was written is copied, so everyone who can see the team can then read it.", query: false, destructive: false, needs: ["message","team"], fields: {"message":"text","team":"text","title":"text","with_thread":"flag"} },
  "chat.make_ticket": { title: "Make a ticket", about: "Creates a ticket from a message, or from its whole thread. The ticket links back, and the message shows how the ticket is doing. What was written is copied, so everyone who can see the team can then read it.", query: false, destructive: false, needs: ["message","team"], fields: {"message":"text","team":"text","title":"text","with_thread":"flag"} },
  "chat.mark_read": { title: "Mark as read", about: "Says that you have read a conversation up to a message. It never goes backwards, so several devices can say it in any order.", query: false, destructive: false, needs: ["conversation"], fields: {"conversation":"text","upto":"json"} },
  "chat.mark_unread": { title: "Mark as unread", about: "Makes a message, and everything after it, unread for you again.", query: false, destructive: false, needs: ["message"], fields: {"message":"text"} },
  "chat.mentions": { title: "Mentions", about: "Messages that mention you or were sent to you directly, newest first. Those held back while you are off are left out.", query: true, destructive: false, needs: [], fields: {"after":"text"} },
  "chat.mute_channel": { title: "Mute channel", about: "Chooses what you hear from a channel. Messages that mention you by name still reach you.", query: false, destructive: false, needs: ["channel","muted","bots_muted"], fields: {"channel":"text","muted":"flag","bots_muted":"flag"} },
  "chat.mute_channels": { title: "Mute channels", about: "Mutes several channels you are in at once, or none of them any more. Messages that mention you by name still reach you.", query: false, destructive: false, needs: ["channels","muted"], fields: {"channels":"texts","muted":"flag"} },
  "chat.open_direct": { title: "New direct message", about: "Opens the direct conversation between you and up to 8 others, and creates it the first time. An agent's sponsor is always part of it.", query: false, destructive: false, needs: ["members"], fields: {"members":"texts"} },
  "chat.overview": { title: "Chat", about: "Your channels, direct messages and threads, with what you have not read.", query: true, destructive: false, needs: [], fields: {} },
  "chat.pin": { title: "Pin", about: "Keeps a message at hand for everyone in the conversation, or stops that.", query: false, destructive: false, needs: ["message"], fields: {"message":"text","pinned":"flag"} },
  "chat.pinned": { title: "Pinned", about: "The messages pinned in a conversation, newest first.", query: true, destructive: false, needs: ["conversation"], fields: {"conversation":"text"} },
  "chat.post": { title: "Send", about: "Posts a message to a channel, a thread, or the discussion of an object. Markdown works, @name mentions someone, and ticket:k3f9 links to an object.", query: false, destructive: false, needs: ["conversation"], fields: {"conversation":"text","text":"text","files":"texts","in_channel_too":"flag","urgent":"flag","reaches":"json","progress":"json"} },
  "chat.previews": { title: "Previews", about: "The current state of linked objects, and what can be done with each from here.", query: true, destructive: false, needs: ["objects"], fields: {"objects":"texts"} },
  "chat.react": { title: "React", about: "Adds your reaction to a message, or takes it back.", query: false, destructive: false, needs: ["message","emoji"], fields: {"message":"text","emoji":"text","on":"flag"} },
  "chat.read": { title: "Conversation", about: "Messages of a channel, a thread, or the discussion of an object, oldest first. Without a block you get the newest.", query: true, destructive: false, needs: ["conversation"], fields: {"conversation":"text","block":"json"} },
  "chat.remove_emoji": { title: "Remove emoji", about: "Removes one of the organization's own emoji. Where it was used, its name shows instead.", query: false, destructive: true, needs: ["name"], fields: {"name":"text"} },
  "chat.remove_member": { title: "Remove from channel", about: "Takes a member or a team out of a channel. What they wrote stays.", query: false, destructive: false, needs: ["channel","who"], fields: {"channel":"text","who":"json"} },
  "chat.retention": { title: "How long messages are kept", about: "How many days messages are kept in each kind of channel. A channel can have a shorter time of its own.", query: true, destructive: false, needs: [], fields: {} },
  "chat.save_draft": { title: "Save draft", about: "Keeps what you are writing in a conversation, on all your devices. Nobody else sees it.", query: false, destructive: false, needs: ["conversation","text"], fields: {"conversation":"text","text":"text"} },
  "chat.save_group": { title: "Save group", about: "Creates a group of members to mention under one name, or changes who is in it.", query: false, destructive: false, needs: ["handle","name","members"], fields: {"handle":"text","name":"text","members":"texts"} },
  "chat.save_section": { title: "Save section", about: "Makes a section for some of your channels, or renames or moves one. Only you see it.", query: false, destructive: false, needs: ["name"], fields: {"name":"text","section":"text","at":"json","channels":"texts"} },
  "chat.schedule": { title: "Send later", about: "Sends a message at a time you choose. Whether you may write there is checked again then, and you are told if it could not be sent.", query: false, destructive: false, needs: ["conversation","text","at"], fields: {"conversation":"text","text":"text","files":"texts","at":"json"} },
  "chat.scheduled": { title: "Scheduled", about: "Your messages that wait for their time, and those that could not be sent.", query: true, destructive: false, needs: [], fields: {} },
  "chat.search": { title: "Search messages", about: "Messages you can read that have all of the words, newest first. Narrow it down by who wrote them, where, when, and what they have attached.", query: true, destructive: false, needs: [], fields: {"text":"text","by":"text","channel":"text","from":"json","to":"json","has":"text","after":"text"} },
  "chat.set_quiet": { title: "Set quiet times", about: "Sets your working hours, do not disturb, and whose urgent messages reach you all the same. What is held back arrives when you are back.", query: false, destructive: false, needs: [], fields: {"hours":"json","do_not_disturb_until":"json","urgent_from":"text"} },
  "chat.set_retention": { title: "Set how long messages are kept", about: "Sets how many days messages are kept in public channels, private channels and direct messages. Older ones are removed for good. Discussions of tickets, pull requests and runs are kept as long as those are.", query: false, destructive: true, needs: [], fields: {"public":"json","private":"json","direct":"json"} },
  "chat.set_shared_members": { title: "Choose who is in a shared channel", about: "Sets who of this organization is in a channel that another organization shares. Those left out lose access.", query: false, destructive: false, needs: ["share","members"], fields: {"share":"text","members":"texts"} },
  "chat.set_status": { title: "Set status", about: "Tells others what you are doing, until a time you choose.", query: false, destructive: false, needs: [], fields: {"text":"text","emoji":"text","until":"json"} },
  "chat.share_channel": { title: "Share with another organization", about: "Offers a channel to another organization, through a link that works once. Its administrators choose who of their members joins. They see everything in the channel, also what was written before, and messages are kept for the shorter time of the two organizations.", query: false, destructive: false, needs: ["channel","hash"], fields: {"channel":"text","hash":"text"} },
  "chat.shared": { title: "Channels of other organizations", about: "Channels that other organizations share with this one: those you are in, or all of them if you manage the organization.", query: true, destructive: false, needs: [], fields: {} },
  "chat.show_discussion": { title: "Follow in channel", about: "Shows the discussion of a ticket, pull request or run as a thread in a channel. Replies in either place are the same messages. Only those with access to the object can read them.", query: false, destructive: false, needs: ["channel","object"], fields: {"channel":"text","object":"text"} },
  "chat.status": { title: "Your status", about: "Your own status, working hours, and do not disturb.", query: true, destructive: false, needs: [], fields: {} },
  "chat.stop_sharing": { title: "Stop sharing", about: "Ends the sharing of a channel with another organization, or takes back the offer. Its members lose access at once. What they wrote stays.", query: false, destructive: true, needs: ["share"], fields: {"share":"text"} },
  "chat.unread": { title: "Unread", about: "Everything you have not read, in one place, by conversation.", query: true, destructive: false, needs: [], fields: {"threads_only":"flag"} },
  "chat.unschedule": { title: "Do not send", about: "Takes back a message that waits for its time. You get its text back.", query: false, destructive: false, needs: ["id"], fields: {"id":"text"} },
  "checks.given": { title: "Who gives a check", about: "Whether a workflow gives the checks that a branch's rules ask for, by name. If none does, nothing that needs the check can merge. Checks that another service reports are not looked at, because it says so only when it does.", query: true, destructive: false, needs: ["repo","checks"], fields: {"repo":"text","checks":"texts"} },
  "checks.list": { title: "Checks", about: "Every check on one exact version of a repository, with all of its results.", query: true, destructive: false, needs: ["repo","commit"], fields: {"repo":"text","commit":"text"} },
  "checks.report": { title: "Report a check", about: "For another service: says how its check went on one exact version. It is always shown as reported, and is required for a branch only if the branch's rules name it and you.", query: false, destructive: false, needs: ["repo","commit","name","state"], fields: {"repo":"text","commit":"text","name":"text","state":"text","link":"text"} },
  "code.about_path": { title: "Who owns a file", about: "Who owns a file, and which parts of it are critical and why, by what the same version of the repository says.", query: true, destructive: false, needs: ["repo","path"], fields: {"repo":"text","at":"text","path":"text"} },
  "code.accept": { title: "Accept change to rules", about: "Accepts exactly one change to a file that decides what automation may do, such as a workflow that asks for more than it had. A person who manages the repository has to do this. Until then the earlier version stays in force.", query: false, destructive: false, needs: ["repo","path"], fields: {"repo":"text","path":"text","from":"text","to":"text"} },
  "code.add_key": { title: "Add key", about: "Adds a public key. Commits signed with it show who signed them, and an SSH key also lets you clone, fetch and push over SSH. A key belongs to one member.", query: false, destructive: false, needs: ["name","key"], fields: {"name":"text","key":"text","member":"text"} },
  "code.allow_secret": { title: "Allow credential", about: "Lets one credential be in the repository, with a reason that stays on record. For one that was replaced, or that opens nothing. Needs manage access.", query: false, destructive: false, needs: ["repo","secret","reason"], fields: {"repo":"text","secret":"text","reason":"text"} },
  "code.archive": { title: "Archive repository", about: "Keeps a repository as it is: it can be read and not changed, until someone opens it again.", query: false, destructive: false, needs: ["repo"], fields: {"repo":"text"} },
  "code.arrivals": { title: "Repositories on their way", about: "The repositories you took over from other organizations lately, and whether they are here.", query: true, destructive: false, needs: [], fields: {} },
  "code.blame": { title: "Who wrote each line", about: "For each line of a file, the commit that wrote it, also where the file has moved since.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text","at":"text","path":"text"} },
  "code.branches": { title: "Branches", about: "A repository's branches, by name, with the commit each is at.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text","starting":"text","after":"text"} },
  "code.cancel_transfer": { title: "Cancel transfer", about: "Makes the code for taking over a repository useless. Nothing changes if nobody used it yet.", query: false, destructive: false, needs: ["repo"], fields: {"repo":"text"} },
  "code.commit": { title: "Commit", about: "One commit: its message, who wrote it, who signed it, and which files it changed.", query: true, destructive: false, needs: ["repo","commit"], fields: {"repo":"text","commit":"text"} },
  "code.commit_diff": { title: "Lines changed by a commit", about: "The lines of one file that a commit changed, against its first parent.", query: true, destructive: false, needs: ["repo","commit","path"], fields: {"repo":"text","commit":"text","path":"text","around":"json","ignore_space":"flag"} },
  "code.commits": { title: "Commits", about: "The commits that led to a branch, tag or commit, newest first. With a path, only those that changed it, and where the file was before if it has moved.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text","at":"text","path":"text","after":"text"} },
  "code.compare": { title: "Compare", about: "What one branch, tag or commit has that another does not: commits, and the files that differ.", query: true, destructive: false, needs: ["repo","to"], fields: {"repo":"text","from":"text","to":"text","directly":"flag"} },
  "code.compare_fork": { title: "Compare with original", about: "How far a branch of a fork is behind the original, and what only the fork has.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text","branch":"text"} },
  "code.create": { title: "New repository", about: "Creates an empty repository, with you managing it. Push to it with Git, or add files here.", query: false, destructive: false, needs: ["name"], fields: {"name":"text","description":"text","visibility":"text","default_branch":"text"} },
  "code.create_release": { title: "New release", about: "Releases a version of the repository, with a tag, notes and files to download. Makes the tag if there is none. Everyone who can read the repository sees it, unless it is a draft.", query: false, destructive: false, needs: ["repo","tag"], fields: {"repo":"text","tag":"text","title":"text","notes":"text","early":"flag","files":"texts","at":"text","draft":"flag"} },
  "code.critical": { title: "Critical code", about: "What the repository marks as critical in .forge/critical, each with the reason: files, definitions by name, or lines. Changes to it can need more approvals and stronger evidence.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text","at":"text"} },
  "code.delete": { title: "Delete repository", about: "Takes a repository away from everyone, with its pull requests, tickets and releases. Those who managed it can restore it for 30 days. Then it is gone for good.", query: false, destructive: true, needs: ["repo","confirm"], fields: {"repo":"text","confirm":"text"} },
  "code.delete_release": { title: "Delete release", about: "Deletes a release with its notes and files. The tag and the commits stay.", query: false, destructive: true, needs: ["repo","release"], fields: {"repo":"text","release":"text"} },
  "code.deleted": { title: "Deleted repositories", about: "Repositories deleted in the last 30 days that you can restore.", query: true, destructive: false, needs: [], fields: {} },
  "code.dependencies": { title: "Dependencies", about: "The packages that the default branch uses, with their versions and licenses, from the lock files in it. Reads Cargo, npm, pnpm, Yarn, Go, Python, Ruby, PHP, NuGet, Gradle and Maven files.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text","search":"text","license":"text","direct":"flag","skip":"json"} },
  "code.describe_part": { title: "Describe a part", about: "Says in plain words what a part of a repository does. What a person wrote is only changed by a person. What a program wrote is marked as such, and either is marked as out of date once the code changes.", query: false, destructive: false, needs: ["repo","part","text"], fields: {"repo":"text","part":"text","text":"text"} },
  "code.diff": { title: "Changed lines", about: "The lines of one file that differ between two branches, tags or commits.", query: true, destructive: false, needs: ["repo","to","path"], fields: {"repo":"text","from":"text","to":"text","directly":"flag","path":"text","around":"json","ignore_space":"flag"} },
  "code.dismiss_vulnerability": { title: "Dismiss vulnerability", about: "Says that a known vulnerability does no harm in this repository, with a reason that stays on record. It stays dismissed when the version changes. Needs write access.", query: false, destructive: false, needs: ["repo","vulnerability","reason"], fields: {"repo":"text","vulnerability":"text","reason":"text"} },
  "code.draft_notes": { title: "Draft release notes", about: "Writes a first version of the notes for a release, from the pull requests and tickets merged since the one before. Saves nothing.", query: true, destructive: false, needs: ["repo","tag"], fields: {"repo":"text","tag":"text","at":"text"} },
  "code.edit": { title: "Edit files", about: "Changes, adds, moves and deletes files as one signed commit, on a branch or on a new one. The rules for the branch apply, as with git push. To propose a change, give new_branch and open a pull request from it.", query: false, destructive: false, needs: ["repo","message","changes"], fields: {"repo":"text","branch":"text","from":"text","new_branch":"text","message":"text","changes":"json"} },
  "code.edit_release": { title: "Edit release", about: "Changes the title, notes and files of a release, or publishes a draft. The tag of a published release stays as it is.", query: false, destructive: false, needs: ["repo","release","tag"], fields: {"repo":"text","release":"text","tag":"text","title":"text","notes":"text","early":"flag","files":"texts","publish":"flag"} },
  "code.edit_repository": { title: "Edit repository", about: "Renames a repository, or changes its description or default branch. Links and Git addresses with the old name keep working.", query: false, destructive: false, needs: ["repo"], fields: {"repo":"text","name":"text","description":"text","default_branch":"text"} },
  "code.file": { title: "File", about: "One file at a branch, tag or commit, with its text.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text","at":"text","path":"text"} },
  "code.file_locks": { title: "Locked files", about: "Files that someone has locked because changes to them cannot be merged, such as drawings.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text"} },
  "code.files": { title: "All files", about: "The paths of all files under a folder at a branch, tag or commit.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text","at":"text","path":"text"} },
  "code.find_version": { title: "Find a branch or tag", about: "Branches and tags whose names contain some text, up to 50 of each.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text","text":"text"} },
  "code.folder": { title: "Folder", about: "What is in a folder at a branch, tag or commit, and which commit last changed each thing.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text","at":"text","path":"text"} },
  "code.fork": { title: "Fork repository", about: "Makes a copy that you manage, with all branches and tags. A guest, or someone from outside, can push to theirs and delete it. Change it as you like, and propose changes back with a pull request. Its workflows run when you push to it, but not for someone outside the organization.", query: false, destructive: false, needs: ["repo"], fields: {"repo":"text","name":"text","visibility":"text"} },
  "code.forks": { title: "Forks", about: "The copies of a repository that you can read.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text"} },
  "code.get_release": { title: "One release", about: "A release with its notes, files, and the pull requests in it. Each pull request has the evidence for its change.", query: true, destructive: false, needs: ["repo","release"], fields: {"repo":"text","release":"text"} },
  "code.if_visibility": { title: "What a change of visibility means", about: "What would happen if a repository became public, visible to the organization, or private. Read this before you change it.", query: true, destructive: false, needs: ["repo","visibility"], fields: {"repo":"text","visibility":"text"} },
  "code.keys": { title: "Keys", about: "The public keys a member signs commits and connects to Git over SSH with, also those removed since. Everyone in the organization can see them.", query: true, destructive: false, needs: [], fields: {"member":"text"} },
  "code.lock_file": { title: "Lock file", about: "Tells others that you are changing a file that cannot be merged. Git LFS then keeps them from pushing changes to it.", query: false, destructive: false, needs: ["repo","path"], fields: {"repo":"text","path":"text"} },
  "code.look_up": { title: "Look up name", about: "Where a name is defined and where it is used, for Rust, TypeScript, JavaScript, Python, Go, Java and Lean. Goes by names and not by types, so it lists every definition with that name, the likeliest first.", query: true, destructive: false, needs: ["repo","name"], fields: {"repo":"text","name":"text","path":"text"} },
  "code.map": { title: "Map", about: "The parts of a repository in plain words: what each does, which others it uses, what should always hold for it, how often it changes, and when a person last looked. Read it before working in a repository you do not know.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text"} },
  "code.mirror_now": { title: "Mirror now", about: "Brings a mirror in step now, without waiting for the next time.", query: false, destructive: false, needs: ["repo","direction"], fields: {"repo":"text","direction":"text"} },
  "code.mirrors": { title: "Mirrors", about: "The other Git hosts a repository is kept in step with, in which direction, and whether that works.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text"} },
  "code.note_read": { title: "Note that you read a file", about: "Tells the map of a repository that a person read something there. Plumbline does this by itself while you have a file open. It keeps when, and never who. What a program reads is not noted.", query: false, destructive: false, needs: ["repo","path"], fields: {"repo":"text","path":"text"} },
  "code.offer_transfer": { title: "Transfer repository", about: "Makes a code with which someone in another organization can take a repository over, within 7 days. Once they do, it is theirs: code, branches, releases and rules move, old addresses lead there, and nobody here can change it. Pull requests and tickets stay here, and open pull requests are closed.", query: false, destructive: true, needs: ["repo","hash","confirm"], fields: {"repo":"text","hash":"text","confirm":"text"} },
  "code.offered_transfer": { title: "Offered transfer", about: "Whether a repository can be taken over by another organization right now, and who offered that. For those who manage it.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text"} },
  "code.owners": { title: "Code owners", about: "Who owns which files, as said by .forge/owners or CODEOWNERS on a branch. The last line that covers a file decides. Owners are asked to review changes to it.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text","at":"text"} },
  "code.part": { title: "Part of the map", about: "One part of a repository: what it does, the places that show what it uses and what uses it, what should always hold for it, its latest changes, and who last reviewed or approved something there.", query: true, destructive: false, needs: ["repo","part"], fields: {"repo":"text","part":"text"} },
  "code.push": { title: "Move branches", about: "Creates, moves or deletes branches and tags, to commits that are already in the repository. The rules for each branch apply, as with git push.", query: false, destructive: true, needs: ["repo","moves"], fields: {"repo":"text","moves":"json","all_or_nothing":"flag","received":"text"} },
  "code.releases": { title: "Releases", about: "The versions of a repository that were released, with notes, files, and the pull requests in each.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text"} },
  "code.remove_key": { title: "Remove key", about: "Stops recognizing a key, also for connecting to Git. Commits signed with it stay, and say that the key was removed. Administrators can remove anyone's.", query: false, destructive: true, needs: ["fingerprint"], fields: {"fingerprint":"text"} },
  "code.remove_rule": { title: "Remove branch rule", about: "Ends a rule, with a reason. The branches it covered can then change without it. What it said stays on record. Only a person can do this. Anyone else can propose it with `rules.propose`.", query: false, destructive: true, needs: ["repo","id","reason"], fields: {"repo":"text","id":"text","reason":"text"} },
  "code.repositories": { title: "Repositories", about: "The repositories you can read, by name, and if you ask for it how each is doing.", query: true, destructive: false, needs: [], fields: {"after":"text","doing":"flag"} },
  "code.repository": { title: "Repository", about: "One repository: its settings, who can see it, and what you can do in it.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text"} },
  "code.restore": { title: "Restore repository", about: "Brings a deleted repository back as it was, with everyone's access.", query: false, destructive: false, needs: ["repo"], fields: {"repo":"text"} },
  "code.rule_history": { title: "Rule history", about: "Every version of a branch rule, oldest first, with who set it and when.", query: true, destructive: false, needs: ["repo","id"], fields: {"repo":"text","id":"text"} },
  "code.rules": { title: "Branch rules", about: "What has to be true before branches change: who can push, checks, approvals, evidence, and the merge queue.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text","branch":"text"} },
  "code.search": { title: "Search code", about: "Searches the default branch of every repository you can read: text, regular expressions, file paths, and definitions by name.", query: true, destructive: false, needs: ["query"], fields: {"query":"text","after":"text"} },
  "code.secrets": { title: "Credentials in code", about: "Keys, tokens and passwords that are in the repository's history, with where they came in. The credentials themselves are not shown. Replace each at the service it is for, because everyone who can read the code has it.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text"} },
  "code.set_mirror": { title: "Set mirror", about: "Keeps a repository in step with one on another Git host. With `from`, the other host decides: its branches cannot be changed or protected here. With `to`, everything the branches contain is sent there. Large files kept with Git LFS stay where they are.", query: false, destructive: true, needs: ["repo","direction","url"], fields: {"repo":"text","direction":"text","url":"text","user":"text","secret":"text","branches":"texts"} },
  "code.set_rule": { title: "Set branch rule", about: "Adds a rule for branches, or changes one, with a reason. All rules that cover a branch apply together. Only a person can do this. Anyone else can propose it with `rules.propose`.", query: false, destructive: true, needs: ["repo","rule","reason"], fields: {"repo":"text","id":"text","rule":"json","reason":"text"} },
  "code.set_visibility": { title: "Change visibility", about: "Makes a repository public, visible to the organization, or private. Look at code.if_visibility first: what others have copied while it was open stays with them.", query: false, destructive: true, needs: ["repo","visibility","confirm"], fields: {"repo":"text","visibility":"text","confirm":"text"} },
  "code.ssh": { title: "Git over SSH", about: "Where to connect for Git over SSH, and the fingerprint of the server's key. Empty if there is only Git over HTTPS.", query: true, destructive: false, needs: [], fields: {} },
  "code.stop_mirror": { title: "Stop mirror", about: "Ends a mirror. What was copied stays on both sides. Branches that the other host decided can be changed and protected here from now on.", query: false, destructive: true, needs: ["repo","direction"], fields: {"repo":"text","direction":"text"} },
  "code.sync_fork": { title: "Sync fork", about: "Brings what is new in the original to a branch of your copy. If the copy has commits of its own there, the two are merged.", query: false, destructive: false, needs: ["repo"], fields: {"repo":"text","branch":"text"} },
  "code.tags": { title: "Tags", about: "A repository's tags, by name, with what each says and who signed it.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text","starting":"text","after":"text"} },
  "code.take_over": { title: "Take over repository", about: "Brings a repository here from another organization, with the code that someone who manages it there gave you. You manage it, and only those you invite see it. Its workflows start only once someone accepts them. Look at code.arrivals to see when it is here.", query: false, destructive: false, needs: ["code","name"], fields: {"code":"text","name":"text"} },
  "code.unarchive": { title: "Open archived repository", about: "Lets an archived repository be changed again.", query: false, destructive: false, needs: ["repo"], fields: {"repo":"text"} },
  "code.undismiss_vulnerability": { title: "Take back dismissal", about: "Puts a dismissed vulnerability back among those that need something done. Needs write access.", query: false, destructive: false, needs: ["repo","vulnerability"], fields: {"repo":"text","vulnerability":"text"} },
  "code.unlock_file": { title: "Unlock file", about: "Lets others change the file again.", query: false, destructive: false, needs: ["repo","lock"], fields: {"repo":"text","lock":"text","force":"flag"} },
  "code.vulnerabilities": { title: "Known vulnerabilities", about: "Published vulnerabilities in the versions of packages that the default branch uses, with the version that fixes each. Compared again every hour with what was published since, and whenever the code changes. Needs write access.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text"} },
  "code.write_descriptions": { title: "Have a model describe parts", about: "Has the organization's model say what parts of a repository do, from their code. The organization pays for it. What it writes is marked, and replaces nothing that a person wrote. If you know the code, use code.describe_part and say it yourself.", query: false, destructive: false, needs: ["repo"], fields: {"repo":"text","parts":"texts"} },
  "components.get": { title: "Component", about: "One component: how to use it, what it asks for and gives back, its text, and which workflows use it.", query: true, destructive: false, needs: ["component"], fields: {"component":"text","version":"json"} },
  "components.list": { title: "Components", about: "Steps and workflows that you can use in yours: those that are built in, and those that your organization shares.", query: true, destructive: false, needs: [], fields: {"search":"text"} },
  "connections.allow": { title: "Choose tools", about: "Says which tools of a connected service agents can use.", query: false, destructive: false, needs: ["connection","tools"], fields: {"connection":"text","tools":"texts"} },
  "connections.connect": { title: "Connect a service", about: "Connects an outside service with a key of yours, or changes one that is connected. The key is sealed and nobody can read it back. Agents can use the tools you allow, and workflows can start from what happens there.", query: false, destructive: false, needs: [], fields: {"connection":"text","service":"text","id":"text","name":"text","address":"text","key":"text","secret":"text","private":"flag","inside":"flag","tools":"texts"} },
  "connections.disconnect": { title: "Disconnect a service", about: "Removes a connection with its key. Agents can no longer use its tools, and it starts no more workflows.", query: false, destructive: true, needs: ["connection"], fields: {"connection":"text"} },
  "connections.find_tools": { title: "Look for tools again", about: "Asks a connected MCP server which tools it has now. New tools, and those it describes differently, have to be allowed before agents can use them.", query: false, destructive: false, needs: ["connection"], fields: {"connection":"text"} },
  "connections.get": { title: "Connection", about: "One connected service: its tools, which of them agents can use, and how it starts workflows.", query: true, destructive: false, needs: ["connection"], fields: {"connection":"text"} },
  "connections.list": { title: "Connections", about: "The outside services that are connected and that you can use, with the tools each gives agents. Never their keys.", query: true, destructive: false, needs: [], fields: {} },
  "connections.receive": { title: "Receive from a service", about: "For connected services: says that something happened there, which can start workflows. It is let in by its signature and needs no account.", query: false, destructive: false, needs: ["connection","headers","body"], fields: {"connection":"text","headers":"json","body":"text"} },
  "connections.services": { title: "Services to connect", about: "The outside services that can be connected, what each needs, and which tools agents then have.", query: true, destructive: false, needs: [], fields: {} },
  "cycles.get": { title: "Cycle", about: "One cycle of a team, and how much is planned and finished in it. Use tickets.list with the cycle in the filter for its tickets.", query: true, destructive: false, needs: ["cycle"], fields: {"cycle":"text"} },
  "cycles.list": { title: "Cycles", about: "The cycles of a team, latest first: the ones to come, the current one, and those before it, with how much is planned and finished in each.", query: true, destructive: false, needs: ["team"], fields: {"team":"text"} },
  "decisions.answer": { title: "Answer", about: "Chooses an option of an open decision. Only the first answer counts, and it cannot be changed.", query: false, destructive: false, needs: ["decision","option"], fields: {"decision":"text","option":"json","comment":"text"} },
  "decisions.answer_together": { title: "Answer together", about: "Gives one answer to the same question from several. They have to ask the same, with the same options, in the same place, and about the same kind of thing. A question that approves something is always answered by itself.", query: false, destructive: false, needs: ["decisions","option"], fields: {"decisions":"texts","option":"json","comment":"text"} },
  "decisions.ask": { title: "Ask for a decision", about: "Asks a question with options where people talk. Say what happens for each option, which you recommend, and what happens if nobody answers in time.", query: false, destructive: false, needs: ["conversation","question","options"], fields: {"conversation":"text","question":"text","options":"json","recommended":"json","ask":"texts","needs_person":"flag","deadline":"json","on_silence":"json","about":"texts","instead_of":"text","from_message":"text"} },
  "decisions.end_standing": { title: "End a standing answer", about: "Asks people again from now on, also in runs that it already let go on: what they have not done yet, they ask again. What was done stays.", query: false, destructive: false, needs: ["id","reason"], fields: {"id":"text","reason":"text"} },
  "decisions.get": { title: "Decision", about: "A decision, its options, and how it ended.", query: true, destructive: false, needs: ["decision"], fields: {"decision":"text"} },
  "decisions.list": { title: "Decisions", about: "Decisions you can see, newest first: those still open, those waiting on you, or those about an object.", query: true, destructive: false, needs: [], fields: {"mine":"flag","about":"text","standing":"text","closed":"flag","text":"text","after":"text"} },
  "decisions.set_standing": { title: "Set a standing answer", about: "Says yes in advance to a kind of question, within limits: which action, where, how much, and until when. Questions that would do exactly that are then settled without asking anyone, each one is recorded, and the run that asked is held to the limits. Changing one ends what it let runs do so far. An agent that works from outside has no run to hold, so its questions go to a person.", query: false, destructive: false, needs: ["operation","places","most","until","reason"], fields: {"id":"text","operation":"text","places":"texts","most":"json","until":"json","reason":"text"} },
  "decisions.standing": { title: "Standing answers", about: "The questions that people have settled in advance, where you can see them: which action, where, how much, until when, whose answer it is and how often it was used. To see the questions that one settled, use decisions.list.", query: true, destructive: false, needs: [], fields: {} },
  "decisions.withdraw": { title: "Withdraw", about: "Closes a decision you asked for that is no longer needed.", query: false, destructive: false, needs: ["decision"], fields: {"decision":"text"} },
  "deployments.approve": { title: "Approve deployment", about: "Approves or refuses exactly this deployment: its version, its target, and the parts it goes out in.", query: false, destructive: false, needs: ["deployment","commit","approve"], fields: {"deployment":"text","commit":"text","approve":"flag","why":"text"} },
  "deployments.get": { title: "Deployment", about: "One deployment: what it changes, how far it is, who approved it, and what it would go back to.", query: true, destructive: false, needs: ["deployment"], fields: {"deployment":"text"} },
  "deployments.list": { title: "Deployments", about: "The deployments to a target, newest first.", query: true, destructive: false, needs: ["place","target"], fields: {"place":"text","target":"text","after":"text"} },
  "deployments.pause": { title: "Pause deployment", about: "Stops a deployment from going further. The part that has begun is finished.", query: false, destructive: false, needs: ["deployment","why"], fields: {"deployment":"text","why":"text"} },
  "deployments.promote": { title: "Promote deployment", about: "Goes on to everyone now, without the parts and the waiting between.", query: false, destructive: false, needs: ["deployment"], fields: {"deployment":"text"} },
  "deployments.put_first": { title: "Put deployment first", about: "Puts an urgent deployment ahead of the others that wait. One that waits for approval steps back in line.", query: false, destructive: false, needs: ["deployment","why"], fields: {"deployment":"text","why":"text"} },
  "deployments.report": { title: "Report health", about: "Tells a deployment that is on its way or live whether it is healthy, for services that watch it. If it is not, it is paused or rolled back, as its workflow says.", query: false, destructive: false, needs: ["deployment","healthy"], fields: {"deployment":"text","healthy":"flag","note":"text"} },
  "deployments.resume": { title: "Resume deployment", about: "Lets a paused deployment go on. If it was paused because something failed, that is tried again.", query: false, destructive: false, needs: ["deployment"], fields: {"deployment":"text"} },
  "deployments.roll_back": { title: "Roll back deployment", about: "Restores the version that was live before this deployment.", query: false, destructive: false, needs: ["deployment","why"], fields: {"deployment":"text","why":"text"} },
  "deployments.withdraw": { title: "Withdraw deployment", about: "Takes a deployment that has not begun out of the line.", query: false, destructive: false, needs: ["deployment"], fields: {"deployment":"text"} },
  "directions.agree": { title: "Agree to a change of direction", about: "Makes it happen, for everything that you may change yourself. The rest waits for someone who may. Agents at work are told, and go on, stop or start over as agreed. Refused if anything is not as you were shown, and says what.", query: false, destructive: false, needs: ["direction","seen"], fields: {"direction":"text","seen":"json"} },
  "directions.alter": { title: "Alter a change of direction", about: "Changes what would happen before anyone agrees: the goal, the reason, what becomes of each ticket and of the work on it, and which tickets are created.", query: false, destructive: false, needs: ["direction"], fields: {"direction":"text","goal":"text","why":"text","tickets":"json","new":"json"} },
  "directions.drop": { title: "Drop a change of direction", about: "Gives up what has not happened yet. What someone agreed to before stays as it is.", query: false, destructive: false, needs: ["direction"], fields: {"direction":"text"} },
  "directions.get": { title: "Change of direction", about: "What a change of direction does to each ticket, with who holds it, the runs and pull requests about it, and what was spent on each. Says what you may do yourself and what waits for someone else.", query: true, destructive: false, needs: ["direction"], fields: {"direction":"text"} },
  "directions.list": { title: "Changes of direction", about: "What was wanted of a project over time: each version of its goal, who changed it and why, and the changes of direction that wait for someone to agree.", query: true, destructive: false, needs: ["project"], fields: {"project":"text"} },
  "directions.propose": { title: "Change direction", about: "Says that a project's goal should become another, that work on it should stop, or that it should be taken up again. Shows what that means for each ticket, run and pull request. Nothing changes until a person agrees with `directions.agree`.", query: false, destructive: false, needs: ["project","kind","why"], fields: {"project":"text","kind":"text","goal":"text","why":"text","tickets":"json","new":"json"} },
  "docs.list": { title: "Documentation", about: "Every page of the documentation: a guide and a reference for each area, and guides to getting connected.", query: true, destructive: false, needs: [], fields: {} },
  "docs.read": { title: "Read documentation", about: "One page of the documentation, as Markdown. The names are in the list of pages.", query: true, destructive: false, needs: ["page"], fields: {"page":"text"} },
  "docs.search": { title: "Search documentation", about: "Finds the sections of the documentation that contain all the given words.", query: true, destructive: false, needs: ["words"], fields: {"words":"text"} },
  "documents.archive": { title: "Put document away", about: "Takes a document out of the lists, or brings it back. Nobody can write in it meanwhile, and links to it still work.", query: false, destructive: false, needs: ["document","archived"], fields: {"document":"text","archived":"flag"} },
  "documents.comment": { title: "Comment on document", about: "Comments on a passage of a document, or on all of it if you give no passage. Everyone who can read the document can comment.", query: false, destructive: false, needs: ["document","text"], fields: {"document":"text","quote":"text","version":"json","from":"json","to":"json","text":"text"} },
  "documents.compare": { title: "Compare versions", about: "What was written and what was taken out between two versions of a document.", query: true, destructive: false, needs: ["document","from"], fields: {"document":"text","from":"json","to":"json"} },
  "documents.create": { title: "New document", about: "Creates a document for a team or a project, such as a specification. Everyone who can write there can write in it, at the same time.", query: false, destructive: false, needs: ["title"], fields: {"title":"text","team":"text","project":"text","text":"text"} },
  "documents.edit": { title: "Edit document", about: "Changes the title, or replaces passages you quote. Works while others write in it: only what you quote is changed, and comments stay on their words.", query: false, destructive: false, needs: [], fields: {"document":"text","title":"text","replace":"json","append":"text","text":"text"} },
  "documents.get": { title: "Document", about: "The text of a document, its comments, and whether you can write in it.", query: true, destructive: false, needs: ["document"], fields: {"document":"text"} },
  "documents.history": { title: "History of document", about: "Who wrote in a document and when, latest first. Edits by one person without a long pause are one entry.", query: true, destructive: false, needs: ["document"], fields: {"document":"text","before":"json"} },
  "documents.list": { title: "Documents", about: "Documents you can read, the one changed last first: all of them, or those of a team, of a project, or that mention an object.", query: true, destructive: false, needs: [], fields: {"team":"text","project":"text","about":"text","archived":"flag","after":"text"} },
  "documents.make_ticket": { title: "New ticket from passage", about: "Creates a ticket from a passage of a document. The passage becomes its description, and the document gets a link to the ticket behind it.", query: false, destructive: false, needs: ["document"], fields: {"document":"text","quote":"text","version":"json","from":"json","to":"json","title":"text","team":"text"} },
  "documents.reply": { title: "Reply to comment", about: "Answers a comment on a document. If it was settled, it is open again.", query: false, destructive: false, needs: ["comment","text"], fields: {"comment":"text","text":"text"} },
  "documents.resolve": { title: "Settle comment", about: "Puts a comment aside once it is dealt with, or opens it again. Whoever wrote it and everyone who can write in the document can do this.", query: false, destructive: false, needs: ["comment","resolved"], fields: {"comment":"text","resolved":"flag"} },
  "documents.restore": { title: "Go back to version", about: "Makes the text of a document what it was at an earlier version. This is a new edit, so nothing is lost, and it can be taken back the same way.", query: false, destructive: false, needs: ["document","version"], fields: {"document":"text","version":"json"} },
  "documents.since": { title: "Edits since", about: "The edits of a document's text after a version, in order, to bring a copy up to date.", query: true, destructive: false, needs: ["document","version"], fields: {"document":"text","version":"json"} },
  "documents.type": { title: "Type in document", about: "Carries out an edit made to a certain version of the text, as an editor does while someone types. If the text has changed since, take in the edits from documents.since first. To change a passage you can quote, use documents.edit.", query: false, destructive: false, needs: ["document","version","puts"], fields: {"document":"text","version":"json","puts":"json"} },
  "evidence.about": { title: "Evidence behind something", about: "What a run produced as evidence, how the acceptance criteria of a ticket stand on the pull requests that address it, or what shows the claims of the pull requests in a deployment, preview or release.", query: true, destructive: false, needs: ["of"], fields: {"of":"text"} },
  "evidence.accept_match": { title: "Accept match", about: "Says, after comparing the two, that what a check states is what the claim means. Not for whoever made the change or proposed the link. Changing either asks for it again.", query: false, destructive: false, needs: ["on","claim","check"], fields: {"on":"text","claim":"text","check":"text","statement":"text"} },
  "evidence.accept_report": { title: "Accept report against claim", about: "Takes a failing result that was sent in as true. The claim is then shown as failing, whatever else supports it.", query: false, destructive: false, needs: ["repo","claim","evidence"], fields: {"repo":"text","claim":"text","evidence":"text"} },
  "evidence.accept_warning": { title: "Accept weakened check", about: "Accepts that a change weakens one check, with a reason. A person who did not make the change has to do this. It covers exactly the old and new text shown.", query: false, destructive: false, needs: ["on","warning","why"], fields: {"on":"text","warning":"text","why":"text"} },
  "evidence.add_claim": { title: "Add claim", about: "Says something that should hold, for a pull request or always in a repository, so that evidence can be linked to it.", query: false, destructive: false, needs: ["text"], fields: {"on":"text","repo":"text","text":"text","paths":"texts"} },
  "evidence.ask": { title: "Ask for stronger evidence", about: "Asks for a claim to be supported more strongly, and can name a person or agent to supply it. It shows on the claim until the evidence is there.", query: false, destructive: false, needs: ["repo","claim","at_least","why"], fields: {"repo":"text","claim":"text","at_least":"text","why":"text","assignee":"text","on":"text"} },
  "evidence.brief": { title: "Evidence in short", about: "What the evidence of several changes comes to: how many claims each makes, how many of them are supported or fail, and how many checks it weakens. For lists, before you open one.", query: true, destructive: false, needs: ["on"], fields: {"on":"texts"} },
  "evidence.claim_history": { title: "Claim history", about: "How a claim stood on the main branch over time, and what people and agents did with it.", query: true, destructive: false, needs: ["claim"], fields: {"claim":"text","repo":"text"} },
  "evidence.custom_view": { title: "Custom view of evidence", about: "The page that a repository itself has for this tool or kind of evidence, in .forge/views on its main branch. It is shown shut off from everything but the evidence.", query: true, destructive: false, needs: ["evidence"], fields: {"evidence":"text"} },
  "evidence.dispute_claim": { title: "Dispute claim", about: "Says that a claim is wrong or does not belong here. Everyone sees it, and the claim still counts until whoever it came from withdraws it.", query: false, destructive: false, needs: ["repo","claim","why"], fields: {"repo":"text","claim":"text","why":"text","undo":"flag"} },
  "evidence.edit_claim": { title: "Edit claim", about: "Changes the words of a claim, or which paths it is about. Matches that were accepted for the old words have to be accepted again.", query: false, destructive: false, needs: ["repo","claim"], fields: {"repo":"text","claim":"text","text":"text","paths":"texts"} },
  "evidence.get": { title: "Piece of evidence", about: "Everything about one result: what was checked, how it ended, its limits and assumptions, and how to make it again.", query: true, destructive: false, needs: ["evidence"], fields: {"evidence":"text"} },
  "evidence.link": { title: "Link check to claim", about: "Says that a check is evidence for a claim, with what it states in plain language. An independent reviewer then accepts that the two match.", query: false, destructive: false, needs: ["repo","claim","check","reading"], fields: {"repo":"text","claim":"text","check":"text","reading":"text","model":"flag","tied_by":"texts"} },
  "evidence.list": { title: "Evidence of a repository", about: "What tools said about a repository's versions, newest first.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text","commit":"text","after":"text"} },
  "evidence.open_ticket": { title: "Open ticket for failing case", about: "Opens a ticket with the steps that lead to the failure and how to repeat it.", query: false, destructive: false, needs: ["evidence","team"], fields: {"evidence":"text","team":"text"} },
  "evidence.overview": { title: "Evidence overview", about: "For each repository you can read, by name: how many of the things it says always hold are supported, which of them fail, became weaker or are no longer checked, and which open pull requests have failing claims or weaken a check.", query: true, destructive: false, needs: [], fields: {"after":"text"} },
  "evidence.pick_code": { title: "Add or remove critical code", about: "Adds a piece of a change to the code most worth reading, or takes one away. Everyone sees who did it and why.", query: false, destructive: false, needs: ["on","path","shown"], fields: {"on":"text","path":"text","name":"text","shown":"flag","why":"text"} },
  "evidence.pictures": { title: "Pictures of a recording", about: "What happens in a recording, step by step, with a still picture of each. For whoever cannot play a video. A screenshot is shown as it is.", query: true, destructive: false, needs: ["evidence"], fields: {"evidence":"text","from":"json"} },
  "evidence.policy": { title: "Evidence settings", about: "Whose reports a repository accepts, whether matches and weakened checks have to be accepted, and how long evidence is kept.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text"} },
  "evidence.properties": { title: "Property catalog", about: "What a repository says always holds, how strongly each is supported on the main branch, and what weakened or is no longer checked.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text"} },
  "evidence.repeat": { title: "Make evidence again", about: "Runs the step that made this evidence again, on the same contents. If it says something else, both are shown and the evidence counts as inconsistent.", query: false, destructive: false, needs: ["evidence"], fields: {"evidence":"text"} },
  "evidence.results": { title: "Results of one report", about: "Each result in what a tool said, the failed ones first.", query: true, destructive: false, needs: ["report"], fields: {"report":"text","from":"json"} },
  "evidence.review_claim": { title: "Review claim", about: "Says that you examined this version and whether the claim holds. It counts as reviewed evidence, and not as more than that.", query: false, destructive: false, needs: ["on","claim","holds","why"], fields: {"on":"text","claim":"text","holds":"flag","why":"text"} },
  "evidence.set_policy": { title: "Change evidence settings", about: "Sets whose reports count, what has to be accepted by a reviewer, and how long evidence is kept. Every version stays on record. Only a person can do this. Anyone else can propose it with `rules.propose`.", query: false, destructive: false, needs: ["repo","settings","reason"], fields: {"repo":"text","settings":"json","reason":"text"} },
  "evidence.stop_asking": { title: "Stop asking for stronger evidence", about: "Takes back that stronger evidence is asked for. For whoever asked, or someone who manages the repository. An agent that works on it already goes on until its run is stopped.", query: false, destructive: false, needs: ["repo","claim"], fields: {"repo":"text","claim":"text"} },
  "evidence.submit": { title: "Send evidence", about: "Sends in what a tool printed about one version of the code. It is shown as reported, and only counts if the repository accepts reports from you.", query: false, destructive: false, needs: ["repo","commit","format","files"], fields: {"repo":"text","commit":"text","format":"text","files":"texts","from":"text","link":"text"} },
  "evidence.take_back_match": { title: "Take back match", about: "Takes back that a check matches a claim, whoever accepted it. The check stays linked, and someone can compare the two again.", query: false, destructive: false, needs: ["repo","claim","check"], fields: {"repo":"text","claim":"text","check":"text"} },
  "evidence.unlink": { title: "Unlink check from claim", about: "Says that a check is not evidence for a claim after all. The check and its results stay.", query: false, destructive: false, needs: ["repo","claim","check"], fields: {"repo":"text","claim":"text","check":"text"} },
  "evidence.view": { title: "Evidence", about: "What a change claims and what shows that it holds: warnings, claims with their evidence, before and after, the code most worth reading, and what else it may affect.", query: true, destructive: false, needs: ["on"], fields: {"on":"text"} },
  "evidence.withdraw_claim": { title: "Withdraw claim", about: "Stops counting a claim, with a reason that stays on record. For whoever it came from, or someone who manages the repository.", query: false, destructive: false, needs: ["repo","claim","why"], fields: {"repo":"text","claim":"text","why":"text","undo":"flag"} },
  "exchanges.explain": { title: "Correct what a word means", about: "Corrects how a retelling explains a word that agents made up. It stays when the exchange is retold again.", query: false, destructive: false, needs: ["exchange","term","meaning"], fields: {"exchange":"text","term":"text","meaning":"text"} },
  "exchanges.get": { title: "One exchange between agents", about: "Every message of one group, in order, and the latest retelling of it in plain words, if there is one that you may read. It says which messages the retelling leaves out.", query: true, destructive: false, needs: ["exchange"], fields: {"exchange":"text"} },
  "exchanges.list": { title: "What agents told each other", about: "What agents wrote to each other, grouped by what came of it, such as a pull request or a ticket. Groups that led to nothing are there too. The groups and counts come from the record and not from a model.", query: true, destructive: false, needs: [], fields: {"limit":"json"} },
  "exchanges.retell": { title: "Retell an exchange in plain words", about: "Has a model retell what agents wrote to each other, from the messages that you can read. Each statement names the messages it rests on. Read it with exchanges.get. It is paid from the organization's budget.", query: false, destructive: false, needs: ["exchange"], fields: {"exchange":"text"} },
  "files.discard": { title: "Discard upload", about: "Removes a file you uploaded and have not used anywhere.", query: false, destructive: false, needs: ["file"], fields: {"file":"text"} },
  "files.get": { title: "File", about: "What a file is, and its contents if it is small. Larger files have an address to download from.", query: true, destructive: false, needs: ["file"], fields: {"file":"text"} },
  "files.put": { title: "Upload file", about: "Uploads a small file that only you can see, to then use in a message, comment or release. Larger files go to the upload address.", query: false, destructive: false, needs: ["name","base64"], fields: {"name":"text","base64":"text"} },
  "flags.accept": { title: "Accept a repaired version", about: "After a flag was a problem: says that this version of what came of the work is repaired, so that it can go out. Any other version stays held.", query: false, destructive: false, needs: ["flag","version"], fields: {"flag":"text","version":"text"} },
  "flags.decide": { title: "Decide about a flag", about: "Closes a flag as harmless or as a problem, with a reason. It can be decided again later, and every decision stays on record.", query: false, destructive: false, needs: ["flag","harmless","reason"], fields: {"flag":"text","harmless":"flag","reason":"text"} },
  "flags.get": { title: "Flag", about: "What agents did, in order, with where to read each action, and what people decided about it.", query: true, destructive: false, needs: ["flag"], fields: {"flag":"text"} },
  "flags.list": { title: "Flags on the work of agents", about: "What agents did that a person should look at, the latest first. A flag is a reason to look, and does not say that something is wrong.", query: true, destructive: false, needs: [], fields: {"run":"text","decided":"flag"} },
  "flags.on_runs": { title: "Flags on runs", about: "Which of several runs have flags that wait for a person or were called a problem. A run can succeed and still be worth a look, so check this before you rely on what it says.", query: true, destructive: false, needs: ["runs"], fields: {"runs":"texts"} },
  "flags.watch": { title: "Change what is watched for", about: "Turns kinds of flags on or off, and says whether what came of flagged work waits until a person has looked. Only a person who manages the organization can do this.", query: false, destructive: false, needs: ["policy","reason"], fields: {"policy":"json","reason":"text"} },
  "flags.watched": { title: "What is watched for", about: "Which behavior of agents is flagged and which is not, how often each kind of flag was harmless, and who turned any of them off.", query: true, destructive: false, needs: [], fields: {} },
  "fleet.answer_steer": { title: "Agree to steering", about: "Agrees to steering the work of agents in a place that you manage, or does not. While a pause holds you can change your answer for your place.", query: false, destructive: false, needs: ["steering","place","agree"], fields: {"steering":"text","place":"text","agree":"flag"} },
  "fleet.covers": { title: "What it would cover", about: "Shows which work of agents pausing, stopping or reprioritizing a goal, project, team or repository would cover, and for which of it someone else has to agree. Changes nothing.", query: true, destructive: false, needs: ["of","kind"], fields: {"of":"text","kind":"text"} },
  "fleet.open_work": { title: "Open work", about: "What an agent has open: tickets, pull requests, tasks, questions, and workflows it answers for, with what becomes of each if the agent is retired.", query: true, destructive: false, needs: ["agent"], fields: {"agent":"text"} },
  "fleet.resume": { title: "Resume agent work", about: "Ends a pause of the work of many agents. Only what that pause stopped goes on. What a budget or someone else stopped stays as it is.", query: false, destructive: false, needs: ["steering"], fields: {"steering":"text"} },
  "fleet.retire": { title: "Retire agent", about: "Ends an agent for good. Its access and tokens end at once, its tasks are stopped, and its open work goes to whoever you name. What it did stays, and its name is not used again. Only a person can do it: whoever answers for the agent, or manages members.", query: false, destructive: true, needs: ["agent","why"], fields: {"agent":"text","why":"text","to":"text"} },
  "fleet.roster": { title: "All agents", about: "Every agent there is, wherever it runs: what it is for, who answers for it, what it is doing now, what it did last, what it cost, and what came of its work. It points out agents that do the same, that do nothing, or that cost much, and who answers for more agents than they keep up with.", query: true, destructive: false, needs: [], fields: {"team":"text","sponsor":"text","state":"text"} },
  "fleet.steer": { title: "Steer agent work", about: "Pauses, stops or reprioritizes all agent work for a goal, project, team or repository at once. It takes effect where you manage the place, for tasks you started, and for agents you answer for, and asks someone who manages the place for the rest. Work of people is left alone.", query: false, destructive: true, needs: ["of","kind","why"], fields: {"of":"text","kind":"text","why":"text","until":"json","priority":"json"} },
  "fleet.steering": { title: "Steering", about: "One action that steered the work of many agents: what it was, why, where it takes effect, and which agents have not said since where they stand.", query: true, destructive: false, needs: ["steering"], fields: {"steering":"text"} },
  "fleet.steerings": { title: "Steered work", about: "Pauses of the work of many agents that hold now, what waits for someone to agree, and what was done lately.", query: true, destructive: false, needs: [], fields: {"of":"text"} },
  "home.agents": { title: "Who works on what", about: "What every agent is doing now, and what it waits for: its tickets, its pull requests, the questions it asked, and the runs it works in. Also of agents that Plumbline does not run itself.", query: true, destructive: false, needs: [], fields: {"agent":"text"} },
  "home.away": { title: "Since you were away", about: "What happened in what you follow or answer for, on one screen: what waits for you now, what was decided without you, how goals moved, what merged or was deployed with no person involved, flags, and what was spent. All of it is from the record, and each part says how much it leaves out.", query: true, destructive: false, needs: [], fields: {"since":"json"} },
  "home.count": { title: "How much needs you", about: "How many things need you now. Quicker than reading them all.", query: true, destructive: false, needs: [], fields: {} },
  "home.look": { title: "Look at what needs you", about: "Says that you are looking at what needs you. After half an hour without this, the next look begins a new visit, and what landed since the last one is shown.", query: false, destructive: false, needs: [], fields: {} },
  "home.show": { title: "Now", about: "What needs you now: decisions, reviews, your tickets and changes, and what was said to you, each with what settles it. Open flags and failures in production come first, then what people wait for, then what agents wait for, each by how long. Also what the agents you answer for are doing, and what landed since your last visit.", query: true, destructive: false, needs: [], fields: {} },
  "imports.accept": { title: "Accept import", about: "Says that agents may rely on what an import brought, which otherwise counts as written by outsiders. For all of it, or only for what members with write access wrote. What others changed since is not included.", query: false, destructive: false, needs: ["import"], fields: {"import":"text","only_members":"flag"} },
  "imports.begin": { title: "Import", about: "Writes what an import found, or goes on with one that was stopped. Work goes on meanwhile, and nobody is notified of what arrives.", query: false, destructive: false, needs: ["import"], fields: {"import":"text","twice":"flag"} },
  "imports.conflicts": { title: "Import conflicts", about: "Fields that were changed both here and there since the last import. They stay as they are here until someone decides.", query: true, destructive: false, needs: ["import"], fields: {"import":"text","after":"text"} },
  "imports.get": { title: "Import", about: "How far an import is: what it found, what it made and changed here, and what it left out.", query: true, destructive: false, needs: ["import"], fields: {"import":"text"} },
  "imports.items": { title: "What was found", about: "Everything an import found, to look at before it is written: tickets first, then comments, then links.", query: true, destructive: false, needs: ["import"], fields: {"import":"text","after":"text"} },
  "imports.keep_in_step": { title: "Keep in step", about: "Keeps an import and the service it came from in step, in both directions, about once a minute: what changes there changes here, and what changes here is changed there with the key of the import. A field that changed on both sides waits for someone to decide. For GitHub, Linear and Jira.", query: false, destructive: false, needs: ["import","on"], fields: {"import":"text","on":"flag"} },
  "imports.list": { title: "Imports", about: "What was imported or is being imported, newest first.", query: true, destructive: false, needs: [], fields: {"after":"text"} },
  "imports.match_person": { title: "Match person", about: "Says which member someone in the other service is, or that they are none. If their things are already here, repeat the import to put the member's name on them.", query: false, destructive: false, needs: ["person"], fields: {"person":"text","member":"text"} },
  "imports.missed": { title: "Not imported", about: "What an import could not bring along, or not in full, each with the reason and what to do instead.", query: true, destructive: false, needs: ["import"], fields: {"import":"text","after":"text"} },
  "imports.of": { title: "Imported from", about: "Where something was imported from, for anyone who can read it. Empty if it was made here.", query: true, destructive: false, needs: ["subject"], fields: {"subject":"text"} },
  "imports.people": { title: "People in an import", about: "Who wrote what an import found, and which members they are here.", query: true, destructive: false, needs: ["import"], fields: {"import":"text","after":"text"} },
  "imports.repeat": { title: "Repeat import", about: "Reads the other service again, to bring in what is new or changed. Nothing is added twice, and what was changed here stays.", query: false, destructive: false, needs: ["import"], fields: {"import":"text","file":"text","key":"text"} },
  "imports.settle_conflict": { title: "Settle conflict", about: "Decides whether a field that changed on both sides stays as it is here or becomes what it is there.", query: false, destructive: false, needs: ["import","key","field","take"], fields: {"import":"text","key":"text","field":"text","take":"text"} },
  "imports.sources": { title: "Import sources", about: "Services that Plumbline can import from, what it brings from each, and how to start.", query: true, destructive: false, needs: [], fields: {} },
  "imports.start": { title: "Read import", about: "Reads everything there is in another service, for you to look at. Nothing is written until imports.begin.", query: false, destructive: false, needs: ["from"], fields: {"from":"text","team":"text","file":"text","address":"text","user":"text","key":"text","within":"texts","name":"text"} },
  "imports.stop": { title: "Stop import", about: "Stops an import where it is. What it wrote stays, and imports.begin goes on from there.", query: false, destructive: false, needs: ["import"], fields: {"import":"text"} },
  "inbox.add_device": { title: "Alert me in this browser", about: "Alerts you in a browser or on a phone while Plumbline is closed, about what you chose for the browser in the notification settings. The browser gives the address and the keys. Adding the same one again renews it.", query: false, destructive: false, needs: ["name","address","key","secret"], fields: {"name":"text","address":"text","key":"text","secret":"text"} },
  "inbox.arrived": { title: "What just arrived", about: "What arrived since the last time that you chose to be shown by your browser. For a program that shows it at once.", query: true, destructive: false, needs: [], fields: {"after":"json"} },
  "inbox.bring_back": { title: "Bring back", about: "Puts items that were cleared or put off in front of you again. What was dealt with in the meantime stays done.", query: false, destructive: false, needs: ["about"], fields: {"about":"texts"} },
  "inbox.choose": { title: "Change notification settings", about: "Chooses what reaches you in the app, in the browser, by email and in the summary, when that summary is sent and whether it begins with what happened while you were away, and whether taking part in something follows it.", query: false, destructive: false, needs: [], fields: {"routes":"json","reset":"flag","follow_by_taking_part":"flag","summary":"json"} },
  "inbox.clear": { title: "Clear", about: "Takes items out of your inbox. They come back when something new happens. What you were asked to do is still yours to do.", query: false, destructive: false, needs: ["seen"], fields: {"about":"texts","seen":"json"} },
  "inbox.count": { title: "Count your inbox", about: "How many items are open in your inbox, and how many of them wait for you to do something.", query: true, destructive: false, needs: [], fields: {} },
  "inbox.devices": { title: "Browsers that alert you", about: "The browsers and phones that alert you while Plumbline is closed, about what you chose for the browser in the notification settings.", query: true, destructive: false, needs: [], fields: {} },
  "inbox.follow": { title: "Follow or mute", about: "Chooses what you hear of a ticket, project, document, pull request, workflow, repository, or a path in a repository. What was chosen nearest to an object counts: the object itself, then what it is in.", query: false, destructive: false, needs: ["subject","choice"], fields: {"subject":"text","choice":"text"} },
  "inbox.following": { title: "What you follow", about: "Everything you follow, muted, or chose not to follow, and what taking part made you follow. The latest comes first.", query: true, destructive: false, needs: [], fields: {"after":"text","limit":"json"} },
  "inbox.follows": { title: "Whether you follow it", about: "Whether you follow an object, a repository or a path in it, and whether you chose that for it or for something it is in.", query: true, destructive: false, needs: ["subject"], fields: {"subject":"text"} },
  "inbox.list": { title: "Inbox", about: "What needs you or happened to what you follow, one item for each object, each with why you were told. What is dealt with elsewhere clears itself.", query: true, destructive: false, needs: [], fields: {"part":"text","kind":"text","after":"text","limit":"json"} },
  "inbox.put_off": { title: "Put off", about: "Takes items out of the way until a time. They come back sooner if you are asked for something new about them.", query: false, destructive: false, needs: ["about","until"], fields: {"about":"texts","until":"json"} },
  "inbox.remove_device": { title: "Stop alerts in a browser", about: "Stops the alerts in one of your browsers or phones, such as one you no longer have.", query: false, destructive: false, needs: ["device"], fields: {"device":"text"} },
  "inbox.settings": { title: "Notification settings", about: "What reaches you in the app, in the browser, by email and in the daily summary, for each kind of thing and whoever caused it.", query: true, destructive: false, needs: [], fields: {} },
  "initiatives.create": { title: "New initiative", about: "Creates a larger goal that several projects serve.", query: false, destructive: false, needs: ["name","teams"], fields: {"name":"text","goal":"text","teams":"texts","target":"text"} },
  "initiatives.edit": { title: "Edit initiative", about: "Changes what you give and leaves the rest.", query: false, destructive: false, needs: ["initiative"], fields: {"initiative":"text","name":"text","goal":"text","target":"text","over":"flag"} },
  "initiatives.get": { title: "Initiative", about: "A larger goal, whether it moves, waits for a person or is stuck, who works on it, every project that serves it, and how far they have come.", query: true, destructive: false, needs: ["initiative"], fields: {"initiative":"text"} },
  "initiatives.roadmap": { title: "Roadmap", about: "Every larger goal and its projects, whether each moves, waits for a person or is stuck, with their dates, what each has to wait for, and when each is likely to be done.", query: true, destructive: false, needs: [], fields: {"over":"flag"} },
  "insights.team": { title: "Insights", about: "How a team's work went: pace, time in each state, age of open work, work by people and by agents, reopened work, and how a plan changed. Every number comes with the tickets it counts.", query: true, destructive: false, needs: ["team"], fields: {"team":"text","weeks":"json","project":"text","cycle":"text"} },
  "intake.add": { title: "Add to message", about: "Adds something to what you sent through a public form. Needs only the code from when you sent it.", query: false, destructive: false, needs: ["code","text"], fields: {"code":"text","text":"text"} },
  "intake.form": { title: "Public form", about: "What a team's public form says. Anyone can read it, without signing in.", query: true, destructive: false, needs: ["team"], fields: {"team":"text"} },
  "intake.receive_mail": { title: "Receive email", about: "Takes in one email for a team, for whoever runs the mail server. A new one becomes a ticket in triage. An answer to an update is added to its ticket.", query: false, destructive: false, needs: ["to","from","subject","text","team"], fields: {"to":"text","from":"text","subject":"text","text":"text","team":"text"} },
  "intake.status": { title: "How it stands", about: "How something you sent through a public form stands, and what the team said about it. Needs only the code from when you sent it.", query: true, destructive: false, needs: ["code"], fields: {"code":"text"} },
  "intake.submit": { title: "Send to team", about: "Sends something to a team through its public form, without signing in. It lands in triage. Keep the code to see later how it stands.", query: false, destructive: false, needs: ["team","title","code_hash"], fields: {"team":"text","title":"text","text":"text","email":"text","code_hash":"text"} },
  "intake.tell": { title: "Tell submitter", about: "Writes to whoever sent a ticket from outside. They see it with their link, and get it by email if they left an address.", query: false, destructive: false, needs: ["ticket","text"], fields: {"ticket":"text","text":"text"} },
  "machines.add": { title: "Attach machine", about: "Attaches one of your own machines to run commands and agents. Then start the runner program on it with the same key.", query: false, destructive: false, needs: ["place","name","hash"], fields: {"place":"text","name":"text","group":"text","hash":"text"} },
  "machines.cache": { title: "Find cache", about: "For the runner program: the cache to start a step from, and whether it is exactly the one asked for.", query: true, destructive: false, needs: ["machine","key","attempt","name","wanted"], fields: {"machine":"text","key":"text","attempt":"json","name":"text","wanted":"text"} },
  "machines.errand": { title: "Next errand", about: "For the runner program: what the agent of a step it holds wants done next.", query: true, destructive: false, needs: ["machine","key","attempt"], fields: {"machine":"text","key":"text","attempt":"json"} },
  "machines.errand_done": { title: "Errand done", about: "For the runner program: what came of something an agent wanted done.", query: false, destructive: false, needs: ["machine","key","attempt","number","text"], fields: {"machine":"text","key":"text","attempt":"json","number":"json","text":"text","failed":"flag","picture":"json"} },
  "machines.finish": { title: "Finish step", about: "For the runner program: says how a step went. Only the current holder's answer counts.", query: false, destructive: false, needs: ["machine","key","attempt","ok"], fields: {"machine":"text","key":"text","attempt":"json","ok":"flag","output":"json","note":"text","by_command":"flag","images":"json"} },
  "machines.line": { title: "Whose line is this", about: "For the server: whether this machine may hold lines open for visitors, and for which preview or terminal.", query: true, destructive: false, needs: ["machine","key","attempt"], fields: {"machine":"text","key":"text","attempt":"json"} },
  "machines.list": { title: "Machines", about: "The machines attached to a place, whether each is answering, and what it is doing. Of every place you can see, if you name none.", query: true, destructive: false, needs: [], fields: {"place":"text","after":"text"} },
  "machines.ready": { title: "Preview is ready", about: "For the runner program: what it does can now be visited.", query: false, destructive: false, needs: ["machine","key","attempt"], fields: {"machine":"text","key":"text","attempt":"json"} },
  "machines.remove": { title: "Detach machine", about: "Detaches a machine. What it was doing is given to another.", query: false, destructive: true, needs: ["machine"], fields: {"machine":"text"} },
  "machines.renew": { title: "Still working", about: "For the runner program: keeps its hold on a step, and learns whether to go on.", query: false, destructive: false, needs: ["machine","key","attempt"], fields: {"machine":"text","key":"text","attempt":"json","reaches":"text"} },
  "machines.say": { title: "Write to the log", about: "For the runner program: adds to the log of a step it holds, in whole lines.", query: false, destructive: false, needs: ["machine","key","attempt","part","text"], fields: {"machine":"text","key":"text","attempt":"json","part":"json","text":"text"} },
  "machines.secrets": { title: "Secrets for a step", about: "For the runner program: the values of the secrets of a step it holds, and proofs of who it is. They are never kept in an answer to a command.", query: true, destructive: false, needs: ["machine","key","attempt"], fields: {"machine":"text","key":"text","attempt":"json","renew":"flag"} },
  "machines.take": { title: "Take work", about: "For the runner program: takes the next step, held for a minute at a time.", query: false, destructive: false, needs: ["machine","key"], fields: {"machine":"text","key":"text","doing":"json","token_hash":"text"} },
  "machines.waiting": { title: "Is there work", about: "For the runner program: whether there is work this machine could take.", query: true, destructive: false, needs: ["machine","key"], fields: {"machine":"text","key":"text"} },
  "memory.accept": { title: "Accept fact", about: "Says that a fact that came from outside can be relied on. Until a person does this, trusted runs do not get it.", query: false, destructive: false, needs: ["fact"], fields: {"fact":"text"} },
  "memory.confirm": { title: "Still holds", about: "Says that a saved fact still holds, which makes it current again.", query: false, destructive: false, needs: ["fact"], fields: {"fact":"text"} },
  "memory.correct": { title: "Correct fact", about: "Changes what a saved fact says. What it said before is kept with it.", query: false, destructive: false, needs: ["fact","text"], fields: {"fact":"text","text":"text","source":"text","came_from":"texts"} },
  "memory.restore": { title: "Restore fact", about: "Takes back that a fact was retired.", query: false, destructive: false, needs: ["fact"], fields: {"fact":"text"} },
  "memory.retire": { title: "Retire fact", about: "Says that a saved fact no longer holds. It is kept, and left out of searches and of what agents start with.", query: false, destructive: false, needs: ["fact","reason"], fields: {"fact":"text","reason":"text"} },
  "memory.save": { title: "Remember", about: "Saves a lasting fact about a team's or repository's work, such as \"the test database must be reset by hand\". Search first, and correct what is there instead of saving it twice.", query: false, destructive: false, needs: ["place","text"], fields: {"place":"text","text":"text","source":"text","came_from":"texts"} },
  "memory.search": { title: "Memory", about: "Searches the facts saved about a team or repository. Without words, the most recently confirmed ones.", query: true, destructive: false, needs: ["places"], fields: {"places":"texts","text":"text","retired":"flag","untrusted":"flag","limit":"json"} },
  "origin.find": { title: "Where a file came from", about: "The signed statements about a file, by its SHA-256: the code, the step, the image and the machine that made it. They stay when the file is gone.", query: true, destructive: false, needs: ["hash"], fields: {"hash":"text"} },
  "origin.keys": { title: "Keys for build statements", about: "The public keys that statements about files are signed with, to check them without Plumbline.", query: true, destructive: false, needs: [], fields: {} },
  "outgoing.address": { title: "Outgoing address", about: "One address that is told what happens, and the key that checks what it is sent.", query: true, destructive: false, needs: ["address"], fields: {"address":"text"} },
  "outgoing.create": { title: "New outgoing address", about: "Sends what happens to a web address of yours, as signed web requests. It gets only what you can see yourself.", query: false, destructive: true, needs: ["name","url"], fields: {"name":"text","url":"text","kinds":"texts","place":"text"} },
  "outgoing.deliveries": { title: "Deliveries", about: "What was sent to an address, newest first, with each attempt and what came of it.", query: true, destructive: false, needs: ["address"], fields: {"address":"text","failed":"flag","after":"text"} },
  "outgoing.delivery": { title: "Delivery", about: "One web request: exactly what is sent, and each attempt.", query: true, destructive: false, needs: ["delivery"], fields: {"delivery":"text"} },
  "outgoing.edit": { title: "Edit outgoing address", about: "Changes where events are sent, which ones, or whether they are sent at all. From then on it is sent what you can see.", query: false, destructive: true, needs: ["address"], fields: {"address":"text","name":"text","url":"text","kinds":"texts","active":"flag","new_key":"flag"} },
  "outgoing.list": { title: "Outgoing web requests", about: "The addresses you manage that are told what happens in the organization.", query: true, destructive: false, needs: [], fields: {} },
  "outgoing.remove": { title: "Remove outgoing address", about: "Stops sending to an address for good. What is still on its way is not sent.", query: false, destructive: true, needs: ["address"], fields: {"address":"text"} },
  "outgoing.repeat": { title: "Send again", about: "Sends a request again now, with the same id and content, whether or not it arrived before.", query: false, destructive: false, needs: ["delivery"], fields: {"delivery":"text"} },
  "outgoing.repeat_failed": { title: "Send all that failed again", about: "Sends every request to an address again whose attempts all failed, a few at a time. Answers at once with the work, to follow or cancel.", query: false, destructive: false, needs: ["address"], fields: {"address":"text"} },
  "outgoing.try": { title: "Send a test", about: "Sends a request of the kind outgoing.test to an address now, to see whether it arrives.", query: false, destructive: false, needs: ["address"], fields: {"address":"text"} },
  "overlaps.list": { title: "Overlapping work", about: "Other work in progress that changes the same code as this, or seems to ask for the same thing, with who does it and what they have done so far.", query: true, destructive: false, needs: ["about"], fields: {"about":"text"} },
  "overlaps.settle": { title: "Settle an overlap", about: "Says how two pieces of work that overlap go on: both as they are, linked to each other, or one of them later. It is not raised again unless more overlaps.", query: false, destructive: false, needs: ["overlap","how"], fields: {"overlap":"text","how":"text","ticket":"text","until":"json"} },
  "previews.close": { title: "Close preview", about: "Ends a preview or terminal now, and gives its machine back.", query: false, destructive: false, needs: ["preview"], fields: {"preview":"text"} },
  "previews.enter": { title: "Enter preview", about: "Lets you into an open preview or terminal, and records that you were there. Its page does this for you.", query: false, destructive: false, needs: ["preview"], fields: {"preview":"text"} },
  "previews.get": { title: "Preview", about: "One preview or terminal: whether it is open, what it was made from, and until when it lasts.", query: true, destructive: false, needs: ["preview"], fields: {"preview":"text"} },
  "previews.list": { title: "Previews", about: "Running copies of changes that people can try, and terminals in the environment of a step. The newest first. Of every place you can see, if you name none.", query: true, destructive: false, needs: [], fields: {"place":"text","about":"text","after":"text"} },
  "previews.start_again": { title: "Start preview again", about: "Starts a closed preview again, from the same version of the code.", query: false, destructive: false, needs: ["preview"], fields: {"preview":"text"} },
  "programs.approve": { title: "Approve program", about: "Lets a program act for you, with the access you choose. It never can do more than you, and what it does is shown as done by it. You can end it at any time.", query: false, destructive: true, needs: ["client_id","redirect_uri","code_challenge","code_challenge_method","code_hash"], fields: {"client_id":"text","redirect_uri":"text","code_challenge":"text","code_challenge_method":"text","scope":"text","code_hash":"text","caps":"json","expires":"json"} },
  "programs.list": { title: "Connected programs", about: "The programs that act for you, what each may do, and when it was last used. Administrators can see those of everyone.", query: true, destructive: false, needs: [], fields: {"everyone":"flag","after":"text"} },
  "programs.look_up": { title: "Look up a program", about: "Reads the page on which a program describes itself, before you decide whether to connect it. `programs.review` then shows what it says.", query: false, destructive: false, needs: ["program"], fields: {"program":"text"} },
  "programs.remove": { title: "Disconnect program", about: "Stops a program from acting for its member, at once. Administrators can disconnect anyone's.", query: false, destructive: true, needs: ["connection"], fields: {"connection":"text"} },
  "programs.review": { title: "A program that asks for access", about: "Says which program is asking to act for you, what it asks for, and whether it may be connected. Its web page sends you here with these values.", query: true, destructive: false, needs: ["client_id","redirect_uri","code_challenge","code_challenge_method"], fields: {"client_id":"text","redirect_uri":"text","code_challenge":"text","code_challenge_method":"text","scope":"text"} },
  "programs.rules": { title: "Allowed programs", about: "Which programs people in this organization may connect.", query: true, destructive: false, needs: [], fields: {} },
  "programs.set_rules": { title: "Set allowed programs", about: "Decides which programs people in this organization may connect. Programs that are connected and no longer allowed are disconnected at once.", query: false, destructive: true, needs: ["local"], fields: {"hosts":"texts","local":"flag"} },
  "projects.create": { title: "New project", about: "Creates a project for one or more teams, with a goal and, if you like, dates, milestones, and projects that come first.", query: false, destructive: false, needs: ["name","teams"], fields: {"name":"text","teams":"texts","goal":"text","lead":"text","state":"text","start":"text","target":"text","milestones":"json","initiative":"text","after":"texts"} },
  "projects.edit": { title: "Edit project", about: "Changes what you give and leaves the rest. Tickets in a milestone that you leave out stay in the project.", query: false, destructive: false, needs: ["project"], fields: {"project":"text","name":"text","teams":"texts","goal":"text","lead":"text","state":"text","start":"text","target":"text","milestones":"json","initiative":"text","after":"texts","clear":"texts"} },
  "projects.get": { title: "Project", about: "A project with its goal, whether it moves, waits for a person or is stuck, who works on it, how far it has come by merged changes and supported criteria, when it is likely to be done, what is most likely to delay it, and the latest updates.", query: true, destructive: false, needs: ["project"], fields: {"project":"text"} },
  "projects.list": { title: "Projects", about: "Projects you can see, by name, with how far each has come and when it is likely to be done. Those still going, unless you ask for the others.", query: true, destructive: false, needs: [], fields: {"team":"text","over":"flag","after":"text"} },
  "projects.post_update": { title: "Post update", about: "Says how a project is going, for everyone who follows it.", query: false, destructive: false, needs: ["project","health","text"], fields: {"project":"text","health":"text","text":"text"} },
  "projects.tickets": { title: "Tickets of project", about: "Every ticket in a project that you can see, also closed ones.", query: true, destructive: false, needs: ["project"], fields: {"project":"text"} },
  "proposals.ask": { title: "Break down a goal", about: "Asks for a goal to be broken into linked tickets. An agent proposes them, and nothing is created until someone accepts the proposal.", query: false, destructive: false, needs: ["goal"], fields: {"team":"text","goal":"text","ticket":"text","writer":"text"} },
  "proposals.create": { title: "New tickets from proposal", about: "Creates everything in a proposal in one step. If it was made for a ticket, what is created becomes part of that ticket.", query: false, destructive: false, needs: ["proposal"], fields: {"proposal":"text"} },
  "proposals.drop": { title: "Drop proposal", about: "Puts a proposal aside without creating anything. It can still be read.", query: false, destructive: false, needs: ["proposal"], fields: {"proposal":"text"} },
  "proposals.get": { title: "Proposal", about: "What was proposed for a goal, and what became of it.", query: true, destructive: false, needs: ["proposal"], fields: {"proposal":"text"} },
  "proposals.list": { title: "Proposals", about: "Goals that were asked to be broken into tickets, latest first. Those still open, unless you ask for the others.", query: true, destructive: false, needs: ["team"], fields: {"team":"text","over":"flag","after":"text"} },
  "proposals.write": { title: "Write proposal", about: "Proposes the tickets and links for a goal, or replaces what was proposed. Nothing is created yet. Give each ticket a name to link others to it, as $name.", query: false, destructive: false, needs: ["proposal","changes"], fields: {"proposal":"text","changes":"json","remarks":"text"} },
  "providers.connect": { title: "Connect model provider", about: "Connects a service whose models agents think with, using your organization's own key, or changes one. The key is sealed and nobody can read it back. The provider receives what agents that use it read and write, and nothing else.", query: false, destructive: false, needs: ["kind"], fields: {"provider":"text","kind":"text","name":"text","address":"text","key":"text","models":"json"} },
  "providers.disconnect": { title: "Disconnect model provider", about: "Removes a provider and its key. Agents that use its models go on with their fallback, or stop and say what is missing.", query: false, destructive: true, needs: ["provider"], fields: {"provider":"text"} },
  "providers.list": { title: "Model providers", about: "The services whose models agents think with: which models each has, what they cost, and whether it answers. Each receives what the agents that use it read and write. Never their keys.", query: true, destructive: false, needs: [], fields: {} },
  "providers.try": { title: "Try model provider", about: "Asks a connected model one short question, to find out whether its key, address and name are right and whether it can use tools, as agents have to. It costs a small part of a cent at most providers. Read how it went with providers.list, in `tried` and `trouble`.", query: false, destructive: false, needs: ["provider"], fields: {"provider":"text","model":"text"} },
  "pulls.accept_content": { title: "Accept commits from outside", about: "Says that you read these exact commits and that they can be relied on. Checks and agents may then use them with the repository's secrets.", query: false, destructive: true, needs: ["pull","head"], fields: {"pull":"json","head":"text"} },
  "pulls.accept_rules": { title: "Accept change to rules", about: "Accepts what these exact commits do to code owners, critical paths, or the definitions of checks. For those who manage the repository.", query: false, destructive: true, needs: ["pull","head"], fields: {"pull":"json","head":"text"} },
  "pulls.apply_suggestions": { title: "Apply suggestion", about: "Changes the lines as suggested, in one commit on the pull request's branch, and settles those comments.", query: false, destructive: false, needs: ["pull","head","threads"], fields: {"pull":"json","head":"text","threads":"texts"} },
  "pulls.approve": { title: "Approve", about: "Says that a version of a pull request should merge. It counts if you have write access and did not work on it yourself, unless the branch's rules say otherwise.", query: false, destructive: false, needs: ["pull","head"], fields: {"pull":"json","head":"text","text":"text"} },
  "pulls.ask_review": { title: "Ask for review", about: "Asks members or teams to review a pull request, or to look again after changes. Can also take a request back.", query: false, destructive: false, needs: ["pull","who"], fields: {"pull":"json","who":"json","take_back":"flag"} },
  "pulls.auto_merge": { title: "Merge when ready", about: "Merges a pull request, or adds it to the merge queue, as soon as nothing is missing any more. New commits do not stop it.", query: false, destructive: false, needs: ["pull","on"], fields: {"pull":"json","on":"flag"} },
  "pulls.catch_up": { title: "Bring up to date", about: "Takes what is new on the target branch into the branch of a pull request, with a commit that joins the two.", query: false, destructive: false, needs: ["pull"], fields: {"pull":"json"} },
  "pulls.changes": { title: "Changed files", about: "The files a pull request changes, most worth reading first, or only what changed since one of its versions.", query: true, destructive: false, needs: ["pull"], fields: {"pull":"json","since":"json"} },
  "pulls.checks": { title: "Checks", about: "How each check settled on exactly what this pull request would leave on its target branch, and which ones are required.", query: true, destructive: false, needs: ["pull"], fields: {"pull":"json"} },
  "pulls.close": { title: "Close", about: "Closes a pull request without merging it. It can be reopened while its branch exists.", query: false, destructive: false, needs: ["pull"], fields: {"pull":"json"} },
  "pulls.comment": { title: "Comment", about: "Comments on a pull request, or on some of its lines, perhaps with what they should be instead. To reply, use chat.post with thread: and the comment's identifier.", query: false, destructive: false, needs: ["pull"], fields: {"pull":"json","text":"text","on":"json","suggestion":"text","topic":"text"} },
  "pulls.commits": { title: "Commits", about: "The commits of a pull request that its target branch does not have, oldest first.", query: true, destructive: false, needs: ["pull"], fields: {"pull":"json"} },
  "pulls.conflicts": { title: "Conflicts", about: "What a pull request and its target branch both changed in ways that do not go together, and which merged pull requests that comes from.", query: true, destructive: false, needs: ["pull"], fields: {"pull":"json"} },
  "pulls.create": { title: "New pull request", about: "Proposes the commits of a branch for another branch. Say what was asked and what changes, or link the ticket.", query: false, destructive: false, needs: ["repo","branch","title"], fields: {"repo":"text","branch":"text","from_repo":"text","into":"text","title":"text","description":"text","closes":"texts","after":"json","draft":"flag","unsure":"json"} },
  "pulls.diff": { title: "Changed lines", about: "The lines of one file that a pull request changes, or only what changed since one of its versions.", query: true, destructive: false, needs: ["pull","path"], fields: {"pull":"json","since":"json","path":"text","around":"json","ignore_space":"flag"} },
  "pulls.edit": { title: "Edit pull request", about: "Changes what a pull request says, the branch it goes into, the tickets it closes, or what it waits for. Leave out what stays. Sending the description again confirms that it fits the latest commits.", query: false, destructive: false, needs: ["pull"], fields: {"pull":"json","title":"text","description":"text","into":"text","closes":"texts","after":"json"} },
  "pulls.get": { title: "Pull request", about: "One pull request: what it is for, its reviews, and everything it still needs before it can merge.", query: true, destructive: false, needs: ["pull"], fields: {"pull":"json"} },
  "pulls.hand_over": { title: "Ask an agent", about: "Asks an agent to settle a comment, what a reviewer asked for, a failed check, missing evidence, or conflicts. What it does comes back as new commits.", query: false, destructive: false, needs: ["pull","to","about"], fields: {"pull":"json","to":"text","about":"json","note":"text"} },
  "pulls.history": { title: "History", about: "Everything that happened to a pull request, latest first, with who did it, for whom, and through which route.", query: true, destructive: false, needs: ["pull"], fields: {"pull":"json","before":"json"} },
  "pulls.list": { title: "Pull requests", about: "Pull requests you can see, newest first: open ones, or finished ones. Narrow them by repository, author or reviewer.", query: true, destructive: false, needs: [], fields: {"repo":"text","author":"text","reviewer":"json","finished":"flag","after":"text"} },
  "pulls.mark_viewed": { title: "Mark as viewed", about: "Notes for yourself that you have looked at a file as it is now. The mark goes when the file changes.", query: false, destructive: false, needs: ["pull","path","viewed"], fields: {"pull":"json","path":"text","id":"text","viewed":"flag"} },
  "pulls.merge": { title: "Merge", about: "Merges a pull request into its branch, if nothing is missing any more. Where the branch has a merge queue, add it to that instead.", query: false, destructive: true, needs: ["pull","head"], fields: {"pull":"json","head":"text","bypass":"text"} },
  "pulls.promote_comment": { title: "Show to everyone", about: "Puts a comment by a program or agent among those of people, with your name on it.", query: false, destructive: false, needs: ["pull","thread","on"], fields: {"pull":"json","thread":"text","on":"flag"} },
  "pulls.ready": { title: "Mark ready", about: "Says that a draft is ready for review.", query: false, destructive: false, needs: ["pull"], fields: {"pull":"json"} },
  "pulls.remark": { title: "Review without a verdict", about: "Says what you think of a version without approving it or asking for changes.", query: false, destructive: false, needs: ["pull","head"], fields: {"pull":"json","head":"text","text":"text"} },
  "pulls.remove_unattended": { title: "Remove policy for merging without a person", about: "Ends a policy. What waits to merge because of it waits for a person again. What it said stays on record. Only a person can do this. Anyone else can propose it with `rules.propose`.", query: false, destructive: true, needs: ["repo","id","reason"], fields: {"repo":"text","id":"text","reason":"text"} },
  "pulls.reopen": { title: "Reopen", about: "Opens a closed pull request again, with whatever its branch has now.", query: false, destructive: false, needs: ["pull"], fields: {"pull":"json"} },
  "pulls.reopen_thread": { title: "Reopen", about: "Says that a comment is not settled after all.", query: false, destructive: false, needs: ["pull","thread"], fields: {"pull":"json","thread":"text"} },
  "pulls.request_changes": { title: "Request changes", about: "Says what has to change first. If you have write access, this holds up the merge until you approve or someone who manages the repository sets it aside.", query: false, destructive: false, needs: ["pull","head"], fields: {"pull":"json","head":"text","text":"text"} },
  "pulls.requests": { title: "Requests to agents", about: "What agents were asked to settle on a pull request, and what came of it.", query: true, destructive: false, needs: ["pull"], fields: {"pull":"json"} },
  "pulls.resolve_thread": { title: "Resolve", about: "Says that a comment and its replies are settled.", query: false, destructive: false, needs: ["pull","thread"], fields: {"pull":"json","thread":"text"} },
  "pulls.revert": { title: "Revert", about: "Opens a pull request that takes back what a merged one did, and nothing that came after it. Say why.", query: false, destructive: false, needs: ["pull","reason"], fields: {"pull":"json","reason":"text"} },
  "pulls.say_unsure": { title: "Say what you were unsure of", about: "Adds what you tried and gave up, what you assumed because nobody had said, and what you are least sure of. People see your assumptions first, and confirm or correct them.", query: false, destructive: false, needs: ["pull"], fields: {"pull":"json","tried":"texts","assumed":"texts","least_sure":"texts","remove":"json"} },
  "pulls.set_aside_review": { title: "Set review aside", about: "Makes a review stop counting, with a reason. Reviewers can do this with their own, and those who manage the repository with any. If an agent asked for changes, anyone whose approval would count can too.", query: false, destructive: false, needs: ["pull","review","reason"], fields: {"pull":"json","review":"json","reason":"text"} },
  "pulls.set_team_reviews": { title: "Share reviews in a team", about: "Hands each review a team is asked for to its members who have the fewest waiting.", query: false, destructive: false, needs: ["team","each","skip"], fields: {"team":"text","each":"json","skip":"texts"} },
  "pulls.set_unattended": { title: "Set policy for merging without a person", about: "Lets changes merge with no person involved, within limits on what they touch, how large and risky they are, their evidence, and who made them. It takes away nothing that the branch asks for. Try it first: a preview says what it means. Only a person can set it. Anyone else can propose it with `rules.propose`.", query: false, destructive: true, needs: ["repo","policy","reason"], fields: {"repo":"text","id":"text","policy":"json","reason":"text"} },
  "pulls.settle_assumption": { title: "Settle assumption", about: "Says whether something the author assumed is right. The ticket then says so too, and a correction becomes one of its acceptance criteria and sends the pull request back to its author. Takes a person who can write to the ticket.", query: false, destructive: false, needs: ["pull"], fields: {"pull":"json","n":"json","about":"json","correction":"text","ticket":"text"} },
  "pulls.settle_conflicts": { title: "Settle conflicts", about: "Decides what each file in conflict should have in it, and commits that to the pull request's branch, joined with the target branch.", query: false, destructive: false, needs: ["pull","head","onto","files"], fields: {"pull":"json","head":"text","onto":"text","files":"json"} },
  "pulls.stack": { title: "Stack", about: "The pull requests that build on each other around one of them, in the order in which they have to merge.", query: true, destructive: false, needs: ["pull"], fields: {"pull":"json"} },
  "pulls.suggest_reviewers": { title: "Suggest reviewers", about: "People who own or know the files a pull request changes and are not too busy with other reviews, with the reasons.", query: true, destructive: false, needs: ["pull"], fields: {"pull":"json"} },
  "pulls.take_back": { title: "Take request back", about: "Tells an agent that it does not have to settle this any more.", query: false, destructive: false, needs: ["pull","request"], fields: {"pull":"json","request":"json"} },
  "pulls.team_reviews": { title: "How a team shares reviews", about: "Whether a team hands reviews to its members by itself, and to how many.", query: true, destructive: false, needs: ["team"], fields: {"team":"text"} },
  "pulls.threads": { title: "Comments", about: "What is known about each comment on a pull request: its lines, its suggestion, and whether it is settled. The words are in chat.read, with pull: and the number.", query: true, destructive: false, needs: ["pull"], fields: {"pull":"json"} },
  "pulls.try_merge": { title: "Test with the latest version", about: "Puts the pull request together with its target branch as that is now, so that checks run on exactly what would land.", query: false, destructive: false, needs: ["pull"], fields: {"pull":"json"} },
  "pulls.try_unattended": { title: "Try a policy", about: "What a policy for merging without a person would have done with the latest pull requests that merged, and what it means to turn it on. It changes nothing.", query: true, destructive: false, needs: ["repo","policy"], fields: {"repo":"text","policy":"json"} },
  "pulls.unattended": { title: "Merging without a person", about: "The policies of a repository that let changes merge with no person involved. There are none to begin with.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text"} },
  "pulls.unready": { title: "Mark as draft", about: "Says that a pull request is not ready after all. It leaves the merge queue if it is in it.", query: false, destructive: false, needs: ["pull"], fields: {"pull":"json"} },
  "pulls.versions": { title: "Versions", about: "Every version of a pull request's commits, with who pushed it and when.", query: true, destructive: false, needs: ["pull"], fields: {"pull":"json"} },
  "pulls.viewed": { title: "Files you viewed", about: "Which files of a pull request you have marked as viewed, and what was in them then.", query: true, destructive: false, needs: ["pull"], fields: {"pull":"json"} },
  "pulls.why_unattended": { title: "Whether it merges by itself", about: "What each policy for merging without a person says about a pull request, and why it does not cover it.", query: true, destructive: false, needs: ["pull"], fields: {"pull":"json"} },
  "queue.add": { title: "Add to merge queue", about: "Puts a pull request in line to merge, once nothing else is missing. It is tested exactly as it will land, together with everything ahead of it.", query: false, destructive: false, needs: ["pull","head"], fields: {"pull":"json","head":"text","stack":"flag","bypass":"text"} },
  "queue.allow_try": { title: "Allow one more try", about: "Lets a pull request into the merge queue once more although it failed too often with the same contents, for example because the machines that run checks had failed. If that try fails too, it is refused again.", query: false, destructive: false, needs: ["pull","reason"], fields: {"pull":"json","reason":"text"} },
  "queue.entry": { title: "Queue entry", about: "One entry of a merge queue: where it stands and why, every test it was in, and everything that happened to it.", query: true, destructive: false, needs: [], fields: {"entry":"text","pull":"json"} },
  "queue.freeze": { title: "Freeze merging", about: "Merges nothing through the queue until a time you set. Testing goes on, so whatever passed merges when the freeze ends. Freezing again while it lasts changes its end, which only a person can do if an agent is involved. A freeze by an agent ends after a day at most, unless the settings say otherwise, and only a person can let an agent set another within a day of it.", query: false, destructive: false, needs: ["repo","until","reason"], fields: {"repo":"text","branch":"text","until":"json","reason":"text"} },
  "queue.get": { title: "Merge queue", about: "The merge queue of a branch: who is in line and why, what is being tested on top of what, when each should merge, and what happened last.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text","branch":"text"} },
  "queue.history": { title: "Queue history", about: "What merged through a queue and what left it, newest first, with the reasons.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text","branch":"text","after":"text"} },
  "queue.let_agents_pause": { title: "Let agents pause again", about: "Lets an agent pause the queue or freeze its merges once more, though one did so within the last day. Only a person who manages the repository can do this.", query: false, destructive: false, needs: ["repo"], fields: {"repo":"text","branch":"text"} },
  "queue.let_cases_go": { title: "Accept lost tests", about: "Accepts that tests which failed before for a pull request can no longer be tried, for example because they were removed on purpose. The pull request can then be queued without them. If one of them fails again later, it has to pass again.", query: false, destructive: false, needs: ["pull","reason"], fields: {"pull":"json","reason":"text"} },
  "queue.list": { title: "Merge queues", about: "The branches that change only through a merge queue, with how many entries wait in each.", query: true, destructive: false, needs: [], fields: {"repo":"text"} },
  "queue.measures": { title: "Queue measures", about: "How a merge queue did over a time: how long merging took, how much failed and why, how often entries were tested again, and what it cost.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text","branch":"text","days":"json"} },
  "queue.pause": { title: "Pause merge queue", about: "Stops testing and merging until a time you set, or until someone resumes the queue. Everyone keeps their place, and tests that run already go on. A pause by an agent ends after a day at most, unless the settings say otherwise. Only a person can make it longer, by pausing again while it lasts, or let an agent set another within a day of it.", query: false, destructive: false, needs: ["repo","reason"], fields: {"repo":"text","branch":"text","until":"json","reason":"text"} },
  "queue.preview": { title: "Try another priority", about: "Shows where an entry would go with another priority, or as an urgent fix, and how many entries would have to be tested again. Changes nothing.", query: true, destructive: false, needs: ["entry"], fields: {"entry":"text","priority":"text","urgent":"flag"} },
  "queue.prioritize": { title: "Change queue priority", about: "Gives an entry another priority, or puts an urgent fix ahead of everything, for a reason. An entry passes only those with a lower priority, and each of them only so many times.", query: false, destructive: true, needs: ["entry","reason"], fields: {"entry":"text","priority":"text","urgent":"flag","reason":"text"} },
  "queue.remove": { title: "Remove from merge queue", about: "Takes an entry out of the queue. What is behind it is tested again without it. The pull request stays open.", query: false, destructive: false, needs: ["entry"], fields: {"entry":"text","reason":"text"} },
  "queue.resume": { title: "Resume merge queue", about: "Lets a paused queue go on where it was.", query: false, destructive: false, needs: ["repo"], fields: {"repo":"text","branch":"text"} },
  "queue.set": { title: "Change queue settings", about: "Sets how many entries are tested together, how long they wait for company, how often a failed check is tried again, and the other limits. Leave out what stays. Only a person can do this. Anyone else can propose it with `rules.propose`.", query: false, destructive: false, needs: ["repo","reason"], fields: {"repo":"text","branch":"text","most":"json","least":"json","wait_minutes":"json","at_once":"json","retries":"json","overtakes":"json","failures":"json","test_minutes":"json","agent_hours":"json","reason":"text"} },
  "queue.thaw": { title: "End freeze", about: "Lets the queue merge again before the freeze would have ended.", query: false, destructive: false, needs: ["repo"], fields: {"repo":"text","branch":"text"} },
  "recurring.get": { title: "Repeating ticket", about: "One ticket that a team creates on a schedule: what it says, its days, the tickets it made, and why none came the last time if something has to be changed.", query: true, destructive: false, needs: ["schedule"], fields: {"schedule":"text"} },
  "recurring.list": { title: "Repeating tickets", about: "The tickets a team creates on a schedule, by when the next one comes.", query: true, destructive: false, needs: ["team"], fields: {"team":"text"} },
  "recurring.remove": { title: "Stop repeating", about: "Removes a schedule. The tickets it created stay.", query: false, destructive: true, needs: ["schedule"], fields: {"schedule":"text"} },
  "recurring.save": { title: "Repeat a ticket", about: "Creates a ticket like this one again and again, on the days you say. Give the identifier of a schedule to change it.", query: false, destructive: false, needs: ["team","title","rhythm"], fields: {"schedule":"text","team":"text","title":"text","set":"json","rhythm":"json","from":"text","wait":"flag","paused":"flag"} },
  "rules.agree": { title: "Agree to a proposed rule", about: "Makes a proposed rule count from now on, exactly as you read it. Refused if its text changed since, or the rule that it changes did.", query: false, destructive: false, needs: ["proposal","version"], fields: {"proposal":"text","version":"json"} },
  "rules.amend": { title: "Change a proposed rule", about: "Changes the text of a proposal, or brings it up to date with the rule that it changes. Whoever looks at it has to look again.", query: false, destructive: false, needs: ["proposal","input","reason"], fields: {"proposal":"text","input":"json","reason":"text"} },
  "rules.answer": { title: "Answer a question about a rule", about: "Answers someone who asked about a rule. To change the rule, do that where it is set.", query: false, destructive: false, needs: ["rule","question","text"], fields: {"rule":"text","question":"text","text":"text"} },
  "rules.confirm": { title: "Confirm a rule", about: "Says that a rule should stay as it is, and that you stand behind it from now on. For rules whose person is gone, and those that were brought in without a reason.", query: false, destructive: false, needs: ["rule"], fields: {"rule":"text","reason":"text"} },
  "rules.decline": { title: "Decline a proposed rule", about: "Closes a proposal without making it a rule, with a reason. Whoever proposed it can take it back in the same way.", query: false, destructive: false, needs: ["proposal","reason"], fields: {"proposal":"text","reason":"text"} },
  "rules.get": { title: "One rule", about: "A rule or a proposed rule: what it says, why, who proposed it, which person agreed, and what was asked about it.", query: true, destructive: false, needs: ["rule"], fields: {"rule":"text"} },
  "rules.list": { title: "Rules", about: "The rules that people set for organizations, teams and repositories, each in plain words with its reason, who proposed it and which person agreed. Also the rules that are proposed and bind nobody yet.", query: true, destructive: false, needs: [], fields: {"place":"text"} },
  "rules.propose": { title: "Propose a rule", about: "Proposes a new rule, or a change to one, stricter or looser. It binds nobody until a person who may set that rule agrees to exactly this text. Until then the rule in force stays as it is.", query: false, destructive: false, needs: ["op","input","reason"], fields: {"op":"text","input":"json","reason":"text"} },
  "rules.question": { title: "Question a rule", about: "Asks whoever can change a rule about it. The rule stays in force meanwhile.", query: false, destructive: false, needs: ["rule","text"], fields: {"rule":"text","text":"text"} },
  "runs.cancel": { title: "Cancel run", about: "Stops a run. Its cleanup steps still run.", query: false, destructive: false, needs: ["run"], fields: {"run":"text"} },
  "runs.explain": { title: "Why it failed", about: "The likely cause of each failed step, with the log lines, tests and changed files that support it. It is a suggestion and can be wrong.", query: true, destructive: false, needs: ["run"], fields: {"run":"text","base":"text"} },
  "runs.files": { title: "Files of a run", about: "The files that the steps of a run left behind, and until when each is kept.", query: true, destructive: false, needs: ["run"], fields: {"run":"text","after":"text"} },
  "runs.get": { title: "Run", about: "One run: what started it, every step with its state and output, what it cost, and the runs it led to.", query: true, destructive: false, needs: ["run"], fields: {"run":"text"} },
  "runs.helpers": { title: "Who can fix it", about: "The workflows that let an agent look at a run that failed. Start one with workflows.start, and give it the run's identifier as the input called run.", query: true, destructive: false, needs: ["run"], fields: {"run":"text"} },
  "runs.list": { title: "Runs", about: "Runs of a workflow or of a place, newest first. All that you can see, if you name neither.", query: true, destructive: false, needs: [], fields: {"workflow":"text","place":"text","open":"flag","after":"text"} },
  "runs.log": { title: "Log", about: "What a step wrote, by line. Starts at its first error if asked, and can search.", query: true, destructive: false, needs: ["run","at"], fields: {"run":"text","at":"json","item":"json","attempt":"json","from":"json","at_error":"flag","search":"text","limit":"json"} },
  "runs.made": { title: "What a run made", about: "The tickets, pull requests, messages and other things that a run made or changed, as far as you can see them.", query: true, destructive: false, needs: ["run"], fields: {"run":"text","after":"text"} },
  "runs.open_terminal": { title: "Open terminal", about: "Opens a terminal in the environment of a step that has ended: the same image, code, files and services, but none of its secrets. Who opens it, and when, is recorded.", query: false, destructive: false, needs: ["run","at"], fields: {"run":"text","at":"json","item":"json","minutes":"json","command_first":"flag"} },
  "runs.pause": { title: "Pause run", about: "Stops a run for now. What was being done starts again when it is resumed.", query: false, destructive: false, needs: ["run"], fields: {"run":"text"} },
  "runs.record_step": { title: "Say what happened", about: "For a step whose result nobody knows, such as an interrupted call: records whether it was done, so the run can go on.", query: false, destructive: false, needs: ["run","at","done"], fields: {"run":"text","at":"json","item":"json","done":"flag"} },
  "runs.rerun": { title: "Run again", about: "Makes a new run like a finished one, from the start or only from what did not succeed. The first run's record does not change.", query: false, destructive: false, needs: ["run"], fields: {"run":"text","from_failed":"flag"} },
  "runs.resume": { title: "Resume run", about: "Lets a paused run go on from where it was. If something else keeps it paused too, it goes on once that is gone, and the answer says what it is.", query: false, destructive: false, needs: ["run"], fields: {"run":"text"} },
  "search.answer": { title: "Answer", about: "The answer to a question you asked, as far as it is known, with the sources of everything it says.", query: true, destructive: false, needs: ["question"], fields: {"question":"text"} },
  "search.ask": { title: "Ask a question", about: "Asks a question in plain language about anything you can read, such as why something was changed. A model answers from what it finds, with its sources, or says that they do not answer it. Read the answer with search.answer.", query: false, destructive: false, needs: ["question"], fields: {"question":"text","about":"text"} },
  "search.find": { title: "Search everything", about: "Finds tickets, pull requests, documents, runs, people and everything else that you can read, by their words. What is written now is found within a minute.", query: true, destructive: false, needs: [], fields: {"text":"text","kinds":"texts","place":"text","who":"text","open":"flag","since":"json","about":"text","after":"text","limit":"json"} },
  "search.questions": { title: "Your questions", about: "What you asked in the last 90 days. Nobody else sees it.", query: true, destructive: false, needs: [], fields: {} },
  "search.suggest": { title: "Suggest an action", about: "Works out from your own words which one action you mean. A model picks it and Plumbline checks that you could do it. Nothing is carried out until you agree. Read what came of it with search.suggestion.", query: false, destructive: false, needs: ["words"], fields: {"words":"text","about":"text"} },
  "search.suggestion": { title: "Suggested action", about: "The action that was worked out from your words: the operation, its exact input, what would happen and what it touches, or why there is none. Nothing has changed until you carry it out.", query: true, destructive: false, needs: ["suggestion"], fields: {"suggestion":"text"} },
  "secrets.list": { title: "Secrets", about: "The secrets of a place, with their limits and when each was last used. Never their values. Of every place you can see, if you name none.", query: true, destructive: false, needs: [], fields: {"place":"text","after":"text"} },
  "secrets.remove": { title: "Remove secret", about: "Removes a secret and its value. Steps that name it fail from then on.", query: false, destructive: true, needs: ["place","name"], fields: {"place":"text","name":"text","target":"text"} },
  "secrets.set": { title: "Save secret", about: "Adds a secret for workflows to use, or replaces its value. Nobody can read the value back. Everyone who can change the code that runs with it, including scripts that a step calls, is trusted with it.", query: false, destructive: false, needs: ["place","name"], fields: {"place":"text","name":"text","value":"text","branches":"texts","only_for":"texts","target":"text"} },
  "security.close_report": { title: "Close private report", about: "Says that a private report needs no fix, with the reason. It stays private, and can be opened again.", query: false, destructive: false, needs: ["report","reason"], fields: {"report":"text","reason":"text"} },
  "security.edit_report": { title: "Edit private report", about: "Changes the title, the text or the severity of a private report. Whoever wrote it can do this, and those who manage the repository.", query: false, destructive: false, needs: ["report"], fields: {"report":"text","title":"text","description":"text","severity":"text"} },
  "security.get": { title: "Private report", about: "One private report of a vulnerability. What was said about it is in chat.read, with report: and its identifier.", query: true, destructive: false, needs: ["report"], fields: {"report":"text"} },
  "security.let_in": { title: "Let someone in", about: "Lets a member see a private report and work on its fix, or takes that away. Those who manage the repository see it anyway.", query: false, destructive: false, needs: ["report","member"], fields: {"report":"text","member":"text","remove":"flag"} },
  "security.reopen_report": { title: "Open report again", about: "Opens a private report that was closed.", query: false, destructive: false, needs: ["report"], fields: {"report":"text"} },
  "security.report": { title: "Report a vulnerability", about: "Tells those who manage a repository about a vulnerability in private. Only you, they, and those they let in can see it. Answers come in the discussion of the report. Do not open a ticket for it, because others could read that.", query: false, destructive: false, needs: ["repo","title","description"], fields: {"repo":"text","title":"text","description":"text","severity":"text"} },
  "security.reports": { title: "Private reports", about: "The private reports of vulnerabilities that you can see, newest first.", query: true, destructive: false, needs: [], fields: {"repo":"text","closed":"flag","after":"text"} },
  "security.set_credit": { title: "Choose how you are thanked", about: "Says which name the advisory thanks for a report, or that it names nobody. Only whoever wrote the report decides that.", query: false, destructive: false, needs: ["report"], fields: {"report":"text","name":"text"} },
  "targets.list": { title: "Targets", about: "Where a place deploys to: what is live on each, what is on its way, and what waits. Of every place you can see, if you name none.", query: true, destructive: false, needs: [], fields: {"place":"text"} },
  "targets.remove": { title: "Remove target", about: "Removes a target with its secrets. What runs there goes on, and its history is kept.", query: false, destructive: true, needs: ["place","name"], fields: {"place":"text","name":"text"} },
  "targets.set": { title: "Save target", about: "Adds somewhere to deploy to, such as production, or changes who approves deployments to it and which branches they can come from.", query: false, destructive: false, needs: ["place","name"], fields: {"place":"text","name":"text","url":"text","policy":"json"} },
  "teams.set_workflow": { title: "Change team workflow", about: "Replaces how a team works. Read it first, change what you want, and send all of it back.", query: false, destructive: false, needs: [], fields: {"team":"text","statuses":"json","types":"json","fields":"json","agent_minutes":"json","person_minutes":"json","proof":"text","review_on_open":"flag","complete_on_merge":"flag","reopen_on_revert":"flag","review_hours":"json","compact_days":"json","targets":"json","cycles":"json","intake":"json"} },
  "teams.workflow": { title: "Team workflow", about: "How a team works: its statuses, types and fields, how long holds last, and what happens by itself.", query: true, destructive: false, needs: ["team"], fields: {"team":"text"} },
  "templates.get": { title: "Template", about: "A ticket template: what it asks for and what it creates.", query: true, destructive: false, needs: ["template"], fields: {"template":"text"} },
  "templates.list": { title: "Templates", about: "The ticket templates of a team, by name.", query: true, destructive: false, needs: ["team"], fields: {"team":"text","after":"text"} },
  "templates.remove": { title: "Remove template", about: "Removes a template. Tickets created from it stay.", query: false, destructive: true, needs: ["template"], fields: {"template":"text"} },
  "templates.save": { title: "Save template", about: "Saves a group of linked tickets to create again later. Write {{name}} in a text for what differs each time, and list it as a parameter.", query: false, destructive: false, needs: ["team","name","changes"], fields: {"template":"text","team":"text","name":"text","about":"text","parameters":"json","changes":"json"} },
  "templates.save_ticket": { title: "Save as template", about: "Saves a ticket, all its parts, and the links among them as a template. Edit it afterwards to say what differs each time.", query: false, destructive: false, needs: ["ticket","name"], fields: {"ticket":"text","name":"text","about":"text"} },
  "templates.use": { title: "Create from template", about: "Creates every ticket and link of a template in one step.", query: false, destructive: false, needs: ["template"], fields: {"template":"text","values":"json","parent":"text"} },
  "tests.assign": { title: "Assign test", about: "Says who looks after an unreliable test, and which ticket is about it.", query: false, destructive: false, needs: ["workflow","step","test"], fields: {"workflow":"text","step":"text","test":"text","owner":"text","ticket":"text"} },
  "tests.history": { title: "History of a test", about: "How one test did in the latest runs of its step, newest first.", query: true, destructive: false, needs: ["workflow","step","test"], fields: {"workflow":"text","step":"text","test":"text"} },
  "tests.results": { title: "Test results", about: "What each test of a run did, failures first, and what changed since an earlier version.", query: true, destructive: false, needs: ["run"], fields: {"run":"text","at":"json","base":"text","search":"text","slowest":"flag","limit":"json"} },
  "tests.set_aside": { title: "Set test aside", about: "Lets a step pass although this unreliable test fails, until a date and for a reason. It is shown as a weakened check.", query: false, destructive: false, needs: ["workflow","step","test","reason","until"], fields: {"workflow":"text","step":"text","test":"text","reason":"text","until":"json"} },
  "tests.take_back": { title: "Count test again", about: "Ends the time in which a test's failures do not count.", query: false, destructive: false, needs: ["workflow","step","test"], fields: {"workflow":"text","step":"text","test":"text"} },
  "tests.unreliable": { title: "Unreliable tests", about: "Tests that passed and failed on the same contents, with who looks after each and whether it is set aside. Of every place you can see, if you name none.", query: true, destructive: false, needs: [], fields: {"place":"text","after":"text"} },
  "tickets.accept": { title: "Accept text", about: "Says that a ticket's text, exactly as it is now, can be relied on, although it came from outside. Runs that read it may then use secrets. Takes a person with write access.", query: false, destructive: false, needs: ["ticket"], fields: {"ticket":"text"} },
  "tickets.apply": { title: "Change many tickets", about: "Creates, edits and links up to 500 tickets in one request. Either all of it happens or none of it. Give a new ticket a name to link others to it, as $name.", query: false, destructive: false, needs: ["changes"], fields: {"team":"text","changes":"json"} },
  "tickets.cancel": { title: "Cancel ticket", about: "Closes a ticket without doing it. Whoever waits on it is told.", query: false, destructive: false, needs: ["ticket","reason"], fields: {"ticket":"text","reason":"text","epoch":"json"} },
  "tickets.claim": { title: "Claim", about: "Takes a ticket that is ready and assigns it to you, so that nobody else works on it. The answer has the epoch to quote when changing its status.", query: false, destructive: false, needs: ["ticket"], fields: {"ticket":"text","minutes":"json"} },
  "tickets.claim_next": { title: "Claim next", about: "Claims the first ready ticket of a team in one step. No ticket in the answer means nothing is ready for you.", query: false, destructive: false, needs: ["team"], fields: {"team":"text","repository":"text","labels":"texts","abilities":"texts","minutes":"json"} },
  "tickets.conflicts": { title: "Conflicts", about: "Edits made offline that could not be combined with what others did, oldest first. Nothing of them is lost.", query: true, destructive: false, needs: [], fields: {"team":"text","ticket":"text","after":"text"} },
  "tickets.context": { title: "Starting context", about: "What you need to begin on a ticket: what it asks for, where the work stands, what it waits on and is part of, decisions, guidance of its repositories, and what is remembered about them. You set how long it may be, and are told what was left out and how to get it.", query: true, destructive: false, needs: ["ticket"], fields: {"ticket":"text","limit":"json"} },
  "tickets.create": { title: "New ticket", about: "Creates a ticket in a team, ready to start unless you put it in the backlog. From someone without write access it waits in triage. While you hold another ticket, the new one is linked to it as found along the way.", query: false, destructive: false, needs: ["team","title"], fields: {"team":"text","title":"text","description":"text","type":"text","priority":"json","assignee":"text","labels":"texts","estimate":"json","start":"text","due":"text","project":"text","milestone":"text","cycle":"text","repositories":"texts","needs":"texts","fields":"json","criteria":"texts","proof":"text","backlog":"flag","blocked_by":"texts","parent":"text","found_while":"text","unrelated":"flag","temporary_hours":"json"} },
  "tickets.finish": { title: "Finish", about: "Marks a ticket you hold as done. Refused while something is missing, unless you manage the team and say why it is done anyway.", query: false, destructive: false, needs: ["ticket"], fields: {"ticket":"text","epoch":"json","anyway":"text"} },
  "tickets.flagged": { title: "Needs someone now", about: "Tickets that are about to miss a target of the team or already did, and those whose pull request has waited on others for too long. The most pressing first.", query: true, destructive: false, needs: ["team"], fields: {"team":"text"} },
  "tickets.get": { title: "Ticket", about: "One ticket with what it waits on, what waits on it, its parts, its pull requests, and where the work stands.", query: true, destructive: false, needs: ["ticket"], fields: {"ticket":"text","full":"flag"} },
  "tickets.guidance": { title: "Repository guidance", about: "What a repository tells whoever works in it, in full.", query: true, destructive: false, needs: ["repository","path"], fields: {"repository":"text","path":"text"} },
  "tickets.hand_back": { title: "Hand back for review", about: "Says that the open pull request for a ticket you hold is ready to be looked at again.", query: false, destructive: false, needs: ["ticket","epoch"], fields: {"ticket":"text","epoch":"json"} },
  "tickets.history": { title: "Ticket history", about: "Everything that happened to a ticket, latest first, with who did it, for whom, and through which route.", query: true, destructive: false, needs: ["ticket"], fields: {"ticket":"text","before":"json"} },
  "tickets.link": { title: "Link tickets", about: "Links a ticket to another, or makes it wait on a pull request, a run, or a decision. Refused if work would then wait on itself in a circle.", query: false, destructive: false, needs: ["ticket","kind","other"], fields: {"ticket":"text","kind":"text","other":"text","epoch":"json"} },
  "tickets.list": { title: "Tickets", about: "Tickets without their texts: open ones most urgent first and then oldest first, or closed ones latest first. Name a team, a project, a cycle, a parent, or an assignee to look in.", query: true, destructive: false, needs: [], fields: {"team":"text","closed":"flag","filter":"json","temporary":"flag","limit":"json","after":"text"} },
  "tickets.move": { title: "Move to another team", about: "Moves a ticket to another team. Its identifier, links and history stay. Fields the new team does not have are dropped.", query: false, destructive: false, needs: ["ticket","team"], fields: {"ticket":"text","team":"text","epoch":"json"} },
  "tickets.note": { title: "Write note", about: "Records where the work on a ticket stands, for whoever continues it: progress, findings, and what to do next. Only the holder can, and it keeps the hold.", query: false, destructive: false, needs: ["ticket","epoch"], fields: {"ticket":"text","epoch":"json","progress":"text","findings":"text","next":"text"} },
  "tickets.notes": { title: "Notes", about: "The notes on a ticket, latest first. The first says where the work stands now.", query: true, destructive: false, needs: ["ticket"], fields: {"ticket":"text","after":"text"} },
  "tickets.pull": { title: "Get tickets for offline use", about: "Every ticket of a team with its links, or only what changed since you last asked. Keep `position` and send it next time, and with edits made in between.", query: true, destructive: false, needs: ["team"], fields: {"team":"text","repository":"text","since":"json","after":"text"} },
  "tickets.put_off": { title: "Put off", about: "Keeps a ticket and its parts from being ready until a time. Anyone who holds it keeps it.", query: false, destructive: false, needs: ["ticket"], fields: {"ticket":"text","until":"json"} },
  "tickets.ready": { title: "Ready work", about: "Tickets that you can start now: not started, not held, not put off, and waiting on nothing. Most urgent first, then oldest.", query: true, destructive: false, needs: ["team"], fields: {"team":"text","repository":"text","labels":"texts","abilities":"texts","member":"text","limit":"json"} },
  "tickets.release": { title: "Release", about: "Gives a ticket you hold back, so that someone else can take it. Leave a note first about where it stands.", query: false, destructive: false, needs: ["ticket","epoch"], fields: {"ticket":"text","epoch":"json"} },
  "tickets.renew": { title: "Renew hold", about: "Keeps your hold on a ticket for longer. Editing the ticket and writing notes do so too.", query: false, destructive: false, needs: ["ticket","epoch"], fields: {"ticket":"text","epoch":"json","minutes":"json"} },
  "tickets.reopen": { title: "Reopen", about: "Opens a closed ticket again. What waited on it waits again.", query: false, destructive: false, needs: ["ticket"], fields: {"ticket":"text"} },
  "tickets.set_status": { title: "Change status", about: "Moves a ticket to one of the team's statuses. With write access you can plan it, put it in the backlog, or move it within its category. Any other move needs manage access, and stands until the next event.", query: false, destructive: false, needs: ["ticket","status"], fields: {"ticket":"text","status":"text","epoch":"json","reason":"text"} },
  "tickets.settle_conflict": { title: "Settle conflict", about: "Decides an edit made offline: take it, or keep what the ticket says now.", query: false, destructive: false, needs: ["conflict","take"], fields: {"conflict":"text","take":"flag"} },
  "tickets.some": { title: "These tickets", about: "Tickets by their identifiers, in the order given. Those you cannot see are left out.", query: true, destructive: false, needs: ["tickets"], fields: {"tickets":"texts"} },
  "tickets.suggest": { title: "Suggestions", about: "What to do with a ticket, taken from similar ones in the team: whether it is probably a duplicate, who could take it, its labels and its priority. Each comes with the tickets it rests on.", query: true, destructive: false, needs: ["ticket"], fields: {"ticket":"text"} },
  "tickets.summarize": { title: "Summarize ticket", about: "Writes a better summary of a closed ticket than the one made by itself. Readers get it instead of the full text, which stays available.", query: false, destructive: false, needs: ["ticket","summary"], fields: {"ticket":"text","summary":"text"} },
  "tickets.sync": { title: "Send offline edits", about: "Brings in what was done to tickets without a connection. Edits to different fields combine. An edit to a field that someone else changed meanwhile, or a link that would close a circle, is kept as a conflict to settle.", query: false, destructive: false, needs: ["position","edits"], fields: {"position":"json","own":"json","edits":"json"} },
  "tickets.take_over": { title: "Take over", about: "Ends someone's hold on a ticket and gives it to you or to someone you name. Needs manage access and a reason.", query: false, destructive: false, needs: ["ticket","reason"], fields: {"ticket":"text","reason":"text","to":"text","minutes":"json"} },
  "tickets.unlink": { title: "Remove link", about: "Removes a link of a ticket. A ticket closed as a duplicate is reopened instead.", query: false, destructive: false, needs: ["ticket","kind","other"], fields: {"ticket":"text","kind":"text","other":"text","epoch":"json"} },
  "tickets.update": { title: "Edit ticket", about: "Changes what a ticket says. Only what you send changes, and anyone with write access can do it while someone else holds the ticket.", query: false, destructive: false, needs: ["ticket"], fields: {"ticket":"text","title":"text","description":"text","type":"text","priority":"json","assignee":"text","labels":"texts","estimate":"json","start":"text","due":"text","project":"text","milestone":"text","cycle":"text","repositories":"texts","needs":"texts","fields":"json","criteria":"texts","proof":"text","clear":"texts"} },
  "tickets.why": { title: "Why not ready", about: "What keeps a ticket from being started: what it waits on directly, and what is at the bottom of that.", query: true, destructive: false, needs: ["ticket"], fields: {"ticket":"text"} },
  "trace.show": { title: "Trace", about: "How one thing came to be and what came of it: who asked, the tickets, the runs, the pull requests, the evidence, the merge, and where it was released and deployed.", query: true, destructive: false, needs: ["of"], fields: {"of":"text"} },
  "usage.get": { title: "Usage", about: "Time, cost, waiting time and results of runs, by workflow, place and day, with suggestions for reducing them.", query: true, destructive: false, needs: [], fields: {"place":"text","workflow":"text","days":"json"} },
  "views.get": { title: "View", about: "A saved view: what it shows and how.", query: true, destructive: false, needs: ["view"], fields: {"view":"text"} },
  "views.graph": { title: "Graph of tickets", about: "What waits on what among the open tickets that fit, the longest chain of work that is left, and what finishing each ticket makes ready.", query: true, destructive: false, needs: [], fields: {"view":"text","look":"json","limit":"json"} },
  "views.list": { title: "Views", about: "The saved views you can use: your own and those shared with your teams. Pinned ones come first.", query: true, destructive: false, needs: [], fields: {"team":"text"} },
  "views.pin": { title: "Pin view", about: "Keeps a view within reach for you, or stops doing so.", query: false, destructive: false, needs: ["view","pinned"], fields: {"view":"text","pinned":"flag"} },
  "views.remove": { title: "Remove view", about: "Removes a saved view for everyone who uses it. The tickets stay as they are.", query: false, destructive: true, needs: ["view"], fields: {"view":"text"} },
  "views.save": { title: "Save view", about: "Keeps a way of looking at tickets, for yourself or for a team.", query: false, destructive: false, needs: ["name","look"], fields: {"view":"text","name":"text","share_with":"text","look":"json"} },
  "views.show": { title: "Look at tickets", about: "Tickets of one or more teams, filtered, grouped and sorted as you say. Give the identifier of a saved view, or say what you want to see.", query: true, destructive: false, needs: [], fields: {"view":"text","look":"json","limit":"json"} },
  "wish.astray": { title: "Work without a wish", about: "Open work of agents that nobody asked for, or whose ticket or goal was closed or changed since it began, so that you can stop it, redirect it, or say that you want it.", query: true, destructive: false, needs: [], fields: {"mine":"flag"} },
  "wish.show": { title: "Whose wish this is", about: "Whose request a piece of work serves: a person's own words or a workflow and who answers for it, then everyone who passed it on, and the ticket and goals that it is for. It says so if nobody asked, or if what it is for was closed or changed.", query: true, destructive: false, needs: ["of"], fields: {"of":"text"} },
  "wish.want": { title: "I want this", about: "Says that you want a piece of work to go on, although nobody had asked for it, or what it was for was closed or changed. From then on it counts as your wish. Only a person can say so.", query: false, destructive: false, needs: ["of"], fields: {"of":"text"} },
  "work.cancel": { title: "Cancel lengthy work", about: "Stops something that takes a while. What it has done already stays done.", query: false, destructive: false, needs: ["work"], fields: {"work":"text"} },
  "work.get": { title: "Lengthy work", about: "How far something is that takes a while: what is done, whether it goes on, and why it stopped if it failed.", query: true, destructive: false, needs: ["work"], fields: {"work":"text"} },
  "work.list": { title: "All lengthy work", about: "What takes a while and was started in places you can see. What still goes on comes first, then the newest.", query: true, destructive: false, needs: [], fields: {"after":"text"} },
  "workflows.accept": { title: "Accept workflow", about: "Accepts a change to a workflow that waits, and until then the earlier version runs. Where nothing waits, it accepts the version in force as it stands: the agents and people who made it no longer limit it, and what you may do at this moment does.", query: false, destructive: false, needs: ["workflow","version"], fields: {"workflow":"text","version":"json"} },
  "workflows.allow_publishing": { title: "Allow publishing", about: "Lets one workflow put what it reads in a restricted place where people can see it who cannot read that place, or stops letting it. For whoever manages the restricted place.", query: false, destructive: true, needs: ["from","workflow","to"], fields: {"from":"text","workflow":"text","to":"text","allowed":"flag"} },
  "workflows.check": { title: "Check a workflow", about: "Finds the mistakes in a workflow's text without saving it, and says in words what it could do.", query: true, destructive: false, needs: ["place","text"], fields: {"place":"text","text":"text"} },
  "workflows.convert": { title: "Convert workflows", about: "Writes what a repository runs on GitHub Actions and CircleCI as workflows, and lists each part that needs a person, with the reason and what to do. Nothing is saved: put the text you want in .forge/workflows with `code.edit`, or save it with `workflows.save`.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text","commit":"text"} },
  "workflows.decline": { title: "Decline change", about: "Turns down a change to a workflow that waits. The version in force stays, and the text of the change can still be read among the versions.", query: false, destructive: false, needs: ["workflow","version"], fields: {"workflow":"text","version":"json"} },
  "workflows.get": { title: "Workflow", about: "One workflow: its text, the same as data, what it may do, and what it may do in words.", query: true, destructive: false, needs: ["workflow"], fields: {"workflow":"text","version":"json"} },
  "workflows.history": { title: "What it considered", about: "The events a workflow looked at, newest first, with the run each started or the reason it did not.", query: true, destructive: false, needs: ["workflow"], fields: {"workflow":"text","missed":"flag","after":"text"} },
  "workflows.in_code": { title: "Workflows in code", about: "The workflows that a repository keeps in its code: which wait to be accepted, which cannot be used and why, and what a branch says differently.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text","branch":"text"} },
  "workflows.language": { title: "How workflows are written", about: "Everything that the text of a workflow can have, with what each part is for, as a JSON schema. The text is TOML.", query: true, destructive: false, needs: [], fields: {} },
  "workflows.list": { title: "Workflows", about: "The workflows of a team, a repository or the organization, by name. All that you can see, if you name no place.", query: true, destructive: false, needs: [], fields: {"place":"text","after":"text"} },
  "workflows.past": { title: "Past events for a test", about: "What happened lately that a workflow listens for, newest first, to test it with.", query: true, destructive: false, needs: ["workflow"], fields: {"workflow":"text","text":"text"} },
  "workflows.pause": { title: "Pause workflow", about: "Stops a workflow from starting runs. Runs already started go on. Events it misses are kept, and can be replayed.", query: false, destructive: false, needs: ["workflow"], fields: {"workflow":"text"} },
  "workflows.problems": { title: "What fails now", about: "Steps of workflows that failed when they last ran, each with since when and in how many runs. Whoever is accountable for a workflow is told once when a problem begins, and not again for each run.", query: true, destructive: false, needs: [], fields: {"workflow":"text","place":"text","after":"text"} },
  "workflows.proofs": { title: "What it can prove", about: "What to enter at another service, such as a cloud, so that it lets a workflow in without a stored key: who vouches for it, and by which exact subject the service recognises it in each case. Let in only the cases that need it.", query: true, destructive: false, needs: ["workflow"], fields: {"workflow":"text","branch":"text"} },
  "workflows.propose": { title: "Propose checks", about: "Looks at the files of a repository and proposes a workflow that tests it. Nothing is saved: to accept it, save the text with `on` set.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text"} },
  "workflows.publishing": { title: "Allowed publishing", about: "The workflows that may put what they read in a place where people can see it who cannot read that place.", query: true, destructive: false, needs: ["from"], fields: {"from":"text"} },
  "workflows.receive": { title: "Receive a web request", about: "For other services: starts the workflow that listens for this request. It is let in by its signature and needs no account.", query: false, destructive: false, needs: ["workflow","name","body","signature"], fields: {"workflow":"text","name":"text","body":"text","signature":"text"} },
  "workflows.remove": { title: "Remove workflow", about: "Removes a workflow and stops its runs. The record of its runs is kept.", query: false, destructive: true, needs: ["workflow"], fields: {"workflow":"text"} },
  "workflows.replay": { title: "Replay event", about: "Starts a workflow on purpose from an event it considered before, such as one it missed while paused.", query: false, destructive: false, needs: ["considered"], fields: {"considered":"text"} },
  "workflows.review": { title: "Ask for a second person", about: "Decides whether changes to a workflow that is on wait until someone other than their author accepts them. For workflows that are not kept in a repository, where pull requests do this.", query: false, destructive: false, needs: ["workflow","needed"], fields: {"workflow":"text","needed":"flag"} },
  "workflows.rewrite": { title: "Change a workflow as data", about: "Gives the text of a workflow that was changed as data, such as on the canvas. Only what changed is written again, so comments and order stay. Saves nothing.", query: true, destructive: false, needs: ["place","text","definition"], fields: {"place":"text","text":"text","definition":"json"} },
  "workflows.save": { title: "Save workflow", about: "Creates a workflow, or saves a new version of one. A new one does nothing until it is turned on.", query: false, destructive: false, needs: ["text"], fields: {"workflow":"text","place":"text","text":"text","on":"flag"} },
  "workflows.start": { title: "Start", about: "Starts a workflow by hand with values for its inputs, if the workflow allows that.", query: false, destructive: false, needs: ["workflow"], fields: {"workflow":"text","inputs":"json","contents":"json"} },
  "workflows.take_over": { title: "Take over", about: "Makes you accountable for a workflow. From then on it can do no more than you can, and runs go on that waited because its owner had left.", query: false, destructive: false, needs: ["workflow"], fields: {"workflow":"text"} },
  "workflows.tests": { title: "Tests of a workflow", about: "The tests of a workflow, newest first. They are not among its runs.", query: true, destructive: false, needs: ["workflow"], fields: {"workflow":"text","after":"text"} },
  "workflows.try": { title: "Test workflow", about: "Shows what a workflow would do for a past or a made-up event, without doing it. Each step only says what it would do and cost, unless you let it act or give it a result.", query: false, destructive: false, needs: ["workflow"], fields: {"workflow":"text","text":"text","event":"json","inputs":"json","contents":"json","steps":"json"} },
  "workflows.turn_on": { title: "Turn on", about: "Lets a workflow start runs. Whoever first turns it on becomes accountable for it.", query: false, destructive: false, needs: ["workflow"], fields: {"workflow":"text"} },
  "workflows.versions": { title: "Versions", about: "Every saved version of a workflow, oldest first. To restore one, save its text again.", query: true, destructive: false, needs: ["workflow"], fields: {"workflow":"text","after":"text"} },
  "workflows.why": { title: "Why it did or did not start", about: "For one event, given by its log position: which workflows considered it, and what stopped each that did not run.", query: true, destructive: false, needs: ["seq"], fields: {"seq":"json"} },
};

/** What each kind of event says happened. */
export const events: Record<string, string> = {
  "access.given": "A member or team was given a new access level to a place, higher or lower.",
  "access_review.answered": "Someone confirmed access in a review, or ended it.",
  "access_review.over": "A review of access is over.",
  "access_review.started": "A review of who and what has access started.",
  "account.created": "Someone signed up.",
  "account.deleted": "Someone deleted their account.",
  "account.recovered": "Someone got their account back, and every other way into it was closed.",
  "account.recovery_started": "Someone who has only the email address asked for an account back.",
  "account.recovery_stopped": "The person whose account it is stopped a recovery.",
  "account.signed_in": "Someone signed in on a device, or confirmed that it is them.",
  "account.signed_out": "A device was signed out.",
  "account.way_in_added": "A passkey, password or email address was added to an account.",
  "account.way_in_removed": "A passkey, password or email address was removed from an account.",
  "agent.compared": "Two versions of an agent began to do the same past tasks, to compare them.",
  "agent.draft_moved": "A workflow or an agent that is being written from a description got further.",
  "agent.judged": "A person said which version did a task better.",
  "agent.memory_changed": "Something that an agent remembers was added, changed or removed.",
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
  "chat.order": "You changed how your channels are arranged. Only you see this.",
  "chat.read": "You read a conversation, or changed whether you follow it. Only you see this.",
  "chat.retention": "How long messages are kept changed.",
  "check.finished": "A check gave a result about an exact version.",
  "check.received": "Another service reported how its check goes on an exact version. It does not say that a check that ran here passed.",
  "check.reported": "A check passed or failed on an exact version of the code.",
  "claim.added": "A claim was added to a repository or a pull request.",
  "claim.disputed": "The author of a change disputes a claim, or no longer does.",
  "claim.edited": "The words of a claim, or where it applies, changed.",
  "claim.evidence_settled": "Stronger evidence that someone asked for is there, or is not asked for any more.",
  "claim.evidence_wanted": "Someone asked for stronger evidence for a claim.",
  "claim.match_accepted": "A reviewer accepted that a check matches a claim.",
  "claim.match_proposed": "Someone says that a check is evidence for a claim.",
  "claim.match_removed": "A check is no longer linked to a claim.",
  "claim.match_taken_back": "Someone took back that a check matches a claim.",
  "claim.report_accepted": "Someone took a report against a claim as true.",
  "claim.reviewed": "Someone examined whether a claim holds.",
  "claim.standing_changed": "How well a claim is supported on the main branch changed.",
  "claim.withdrawn": "A claim no longer counts, or counts again.",
  "connection.changed": "An outside service was connected, or its connection was changed.",
  "connection.received": "A connected service said that something happened there.",
  "connection.removed": "An outside service was disconnected.",
  "connection.used": "An agent used a tool of a connected service.",
  "cycle.ended": "A cycle of a team ended, and its unfinished tickets went on to the next.",
  "cycle.planned": "The coming cycles of a team were laid out, or changed.",
  "cycle.started": "A cycle of a team began.",
  "decision.answered": "A decision was made by choosing an option.",
  "decision.asked": "A decision was asked for.",
  "decision.expired": "Nobody answered a decision in time, and what was announced for that case applies.",
  "decision.withdrawn": "A decision is no longer needed.",
  "deployment.moved": "A deployment changed state, such as awaiting approval, live, or rolled back.",
  "deployment.went_on": "Something about a deployment changed, but not its state, such as how much of it is out.",
  "direction.agreed": "A person agreed to a change of direction, for what they may change.",
  "direction.altered": "What a change of direction would do was edited.",
  "direction.carried_out": "A change of direction reached a ticket, and those who work on it are told.",
  "direction.dropped": "A change of direction was dropped.",
  "direction.proposed": "Someone wants to change a goal, stop work on it, or take it up again. Nothing happens until a person agrees.",
  "document.archived": "A document was put away, or brought back.",
  "document.changed": "The text of a document changed. While someone types, this comes several times a minute.",
  "document.comment_resolved": "A comment on a document was settled, or opened again.",
  "document.commented": "Someone commented on a document or replied to a comment.",
  "document.created": "A document was created.",
  "document.renamed": "A document has a new title.",
  "emergency.lifted": "An emergency stop was lifted. Runs it paused can be continued.",
  "emergency.stopped": "All agent activity in a place was stopped at once.",
  "emoji.changed": "One of the organization's own emoji was added or removed.",
  "evidence.arrived": "A tool's results came in for a version of the code.",
  "evidence.critical_code_picked": "A reader changed which code is shown as critical in a change.",
  "evidence.policy_changed": "What a repository asks of evidence changed.",
  "evidence.removed": "Evidence that justified no merge was removed after the time set for it.",
  "evidence.warning_accepted": "Someone accepted that a change weakens a check.",
  "exchange.retold": "Retelling what agents told each other began or ended.",
  "flag.changed": "A person decided about a flag, or accepted a version after a problem.",
  "flag.raised": "Something that agents did was flagged for a person to look at.",
  "flag.watching": "A person changed what is flagged, or what a flag holds up.",
  "group.changed": "A group that can be mentioned was changed or deleted.",
  "import.moved": "An import was started, is ready to look at, began to write, stopped, finished or failed.",
  "inbox.changed": "Something arrived in an inbox, came back, or was cleared.",
  "inbox.devices_changed": "A browser that alerts someone was added or taken off.",
  "inbox.follow_changed": "Someone chose what they follow.",
  "inbox.settings_changed": "Someone chose what reaches them, and how.",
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
  "message.imported": "An import brought a message from another service, or a change to it.",
  "message.mentioned": "A message mentioned members, by name or as part of a team, group or channel.",
  "message.pinned": "A message was pinned or unpinned.",
  "message.posted": "A message, reply or comment was posted.",
  "message.reacted": "Someone reacted to a message, or took a reaction back.",
  "organization.access_review_changed": "When access is reviewed changed, or what follows if nobody confirms it.",
  "organization.changed": "A setting of the whole organization changed.",
  "organization.provisioning_changed": "Whether the identity provider can add and remove members changed.",
  "organization.single_sign_on_changed": "How members sign in through the identity provider changed.",
  "outgoing.changed": "An address that is told what happens was added, changed or removed.",
  "outgoing.stopped": "Plumbline stopped sending to an address, because nothing had reached it for days or it asked to be left alone.",
  "overlap.found": "Two pieces of work in progress change the same code or seem to ask for the same thing. Those involved are told what they may know.",
  "overlap.settled": "Someone involved looked at an overlap and said how both go on.",
  "preview.changed": "A preview of a change, or a terminal in a step, was started, opened or closed.",
  "preview.entered": "Someone went into a preview or a terminal.",
  "program.connected": "Someone let a program act for them.",
  "program.disconnected": "A program can no longer act for someone.",
  "program_rules.changed": "Which programs people may connect was changed.",
  "project.changed": "A project was edited.",
  "project.created": "A project was created.",
  "project.ended": "A project was done or cancelled.",
  "project.update_posted": "Someone said how a project is going.",
  "proof.given": "A step of a run was given a proof of who it is, for one service. It is renewed while the step runs.",
  "proposal.asked": "Someone asked for a goal to be broken into tickets. A workflow can start an agent on this.",
  "proposal.created": "The tickets of a proposal were created.",
  "proposal.dropped": "A proposal for tickets was dropped.",
  "proposal.written": "Tickets were proposed for a goal, or the proposal was edited.",
  "provider.connected": "A model provider was connected, or its settings were changed.",
  "provider.disconnected": "A model provider was disconnected.",
  "provider.tried": "Someone had a model provider tried, or it is known how that went.",
  "publishing.changed": "Someone allowed a workflow to publish what it reads in a place, or stopped that.",
  "pull.accepted": "A person accepted content from outside, or a change to the rules for judging changes.",
  "pull.assumption_settled": "A person confirmed or corrected something that a pull request assumed.",
  "pull.auto_merge": "Someone asked for a pull request to merge once it is ready, or took that back.",
  "pull.comment_changed": "A program brought its comment on a pull request up to date.",
  "pull.comment_promoted": "A person showed a program's comment to everyone, or folded it away again.",
  "pull.commented": "Someone commented on a pull request.",
  "pull.created": "A pull request was opened, perhaps as a draft.",
  "pull.edited": "A pull request's title, description, links or target branch changed.",
  "pull.handed_over": "Someone asked an agent to settle something about a pull request.",
  "pull.imported": "An import brought a pull request from another service, or a change to it.",
  "pull.merged": "A pull request was merged.",
  "pull.moved": "A pull request was marked ready or not ready, queued, taken out of the queue, closed, or reopened.",
  "pull.needs_work": "Something a pull request still needs waits on its author, or nothing does any more.",
  "pull.request_ended": "An agent answered what it was asked on a pull request, or does not have to any more.",
  "pull.retargeted": "What a pull request built on has merged, so it goes into the same branch as that did.",
  "pull.reverted": "A merged pull request was taken back by another one.",
  "pull.review_asked": "Someone was asked to review a pull request.",
  "pull.review_set_aside": "A review no longer counts.",
  "pull.reviewed": "Someone approved a pull request, asked for changes, or commented on it.",
  "pull.thread_settled": "A comment on a pull request was resolved, or reopened.",
  "pull.tried": "The files a pull request would leave on its target branch are ready for checks to run on.",
  "pull.unsure_said": "Someone said what they tried, assumed or were least sure of in a pull request.",
  "pull.updated": "A pull request has new commits.",
  "queue.added": "A pull request, or a stack of them, was added to a merge queue.",
  "queue.agents_let_pause": "Someone let agents pause a merge queue or freeze its merges again, before a day had passed since one did.",
  "queue.cases_let_go": "Someone accepted that tests which failed before for a pull request can no longer be tried again.",
  "queue.changed": "Someone changed how a merge queue works.",
  "queue.explained": "It was found out which other pull request an entry did not go together with.",
  "queue.frozen": "Merging through a queue was frozen for a time. Testing goes on.",
  "queue.merged": "An entry of a merge queue reached its branch.",
  "queue.moved": "An entry's priority changed, or it was put ahead of all others.",
  "queue.paused": "A merge queue was paused. It tests and merges nothing until someone resumes it, or until the time given.",
  "queue.removed": "An entry left a merge queue without merging.",
  "queue.resumed": "A paused merge queue goes on.",
  "queue.tested": "All checks passed on a combined version, or one failed for good.",
  "queue.testing": "A combined version is ready for checks to run on: exactly what would be on the branch.",
  "queue.thawed": "A freeze was ended early.",
  "queue.try_allowed": "Someone allowed one more try for a pull request that failed too often in a merge queue.",
  "queue.unreliable_check": "A check failed and then passed on exactly the same contents.",
  "release.changed": "The notes or files of a release changed, or a draft was saved.",
  "release.deleted": "A release was deleted. Its tag stays.",
  "release.published": "A version of a repository was released.",
  "repository.arrived": "A repository from another organization is here, or could not be taken over.",
  "repository.change_accepted": "A person accepted a change to a file that decides what automation may do.",
  "repository.changed": "A repository was renamed, or its settings changed.",
  "repository.created": "A repository was created.",
  "repository.deleted": "A repository was deleted. It can be restored for 30 days.",
  "repository.file_locked": "Someone locked a file that cannot be merged.",
  "repository.file_unlocked": "A locked file can be changed by others again.",
  "repository.forked": "Someone made a copy of a repository.",
  "repository.mirror_set": "A repository is kept in step with another Git host.",
  "repository.mirror_state": "A mirror stopped working, or works again.",
  "repository.mirror_stopped": "A repository is no longer kept in step with another Git host.",
  "repository.moved": "Another organization took a repository over.",
  "repository.packages_changed": "The packages that a repository uses changed, and were compared with what is known about them.",
  "repository.part_described": "What the map of a repository says about one of its parts was written or corrected.",
  "repository.restored": "A deleted repository was brought back.",
  "repository.secret_allowed": "Someone allowed a credential to be in a repository.",
  "repository.secret_found": "A credential was found in a repository's history.",
  "repository.transfer_offered": "A repository can be taken over by another organization, or no longer.",
  "repository.visibility_changed": "More or fewer people can see a repository.",
  "repository.vulnerabilities_found": "Packages that a repository uses turned out to have known vulnerabilities.",
  "repository.vulnerabilities_gone": "Known vulnerabilities are not in a repository any more, because its packages changed or an advisory did.",
  "repository.vulnerability_dismissed": "Someone said that a known vulnerability does no harm in a repository.",
  "rule.changed": "A person set, changed, confirmed or ended a rule.",
  "rule.proposal_closed": "A proposed rule was agreed to, declined or taken back.",
  "rule.proposed": "Someone proposed a rule, or changed the text of a proposal. It binds nobody yet.",
  "rule.questioned": "Someone asked about a rule, or was answered.",
  "run.changed": "A run was queued, started, or is waiting, paused or stopping.",
  "run.finished": "A run succeeded, failed, or was cancelled.",
  "run.pause_changed": "Something else keeps a paused run from going on too, or one of several causes is gone. It is still paused.",
  "search.answered": "Looking for the answer to a question came further, or ended.",
  "search.asked": "Someone asked a question about what they can read.",
  "search.suggested": "Working out an action from someone's words came further, or ended.",
  "search.told": "Someone said in their own words what they want done.",
  "secret.removed": "A secret was removed.",
  "secret.set": "A secret was added, or its value or limits were changed.",
  "secret.used": "A step of a run was given a secret.",
  "security.people_changed": "Someone can see a private report now, or no longer.",
  "security.report_changed": "The text, the severity or the thanks of a private report changed.",
  "security.report_closed": "A private report was closed without a fix.",
  "security.report_reopened": "A closed private report was opened again.",
  "security.reported": "Someone reported a vulnerability in private.",
  "signing_key.added": "A member added a key that their signatures are recognized by.",
  "signing_key.removed": "A key stopped being recognized.",
  "steering.answered": "Whoever manages a place agreed to steering the agent work there, or not.",
  "steering.asked": "Someone wants to steer agent work in a place that they do not manage. Someone who does can agree.",
  "steering.begun": "All agent work for a goal, project, team or repository was paused, stopped, or given another priority.",
  "steering.ended": "Work of agents that was paused together goes on.",
  "steering.told": "An agent holds a ticket that this covers, and should write a note on where it stands.",
  "step.agent": "A run handed a step to an agent, or handed it back after a pause.",
  "step.asks": "A run asked for a decision and waits for it.",
  "step.blocked": "A machine blocked a connection to an address that the step may not reach.",
  "step.changed": "A step of a run started, ended, or is waiting.",
  "step.errand": "A machine did what an agent wanted done on it.",
  "tag.deleted": "A tag was deleted.",
  "tag.moved": "A tag was created or moved.",
  "target.removed": "A target was removed.",
  "target.set": "Somewhere to deploy to was added, or its policy was changed.",
  "team.changed": "A team's name or visibility changed.",
  "team.created": "A team was created.",
  "team.follows_group": "A team began to follow a group of the identity provider, or stopped.",
  "team.joined": "A member was added to a team.",
  "team.left": "A member left a team or was taken out of it.",
  "team.placed": "A team was put inside another, and has what that one was given.",
  "team.reviews_changed": "A team changed how it shares reviews among its members.",
  "team.taken_out": "A team was taken out of the one it was inside of.",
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
  "ticket.imported": "An import brought a ticket from another service, or changes to it.",
  "ticket.late": "A ticket missed a target of its team.",
  "ticket.linked": "A ticket was linked to another, or to something it waits on.",
  "ticket.moved": "A ticket changed status.",
  "ticket.moved_team": "A ticket moved from one team to another.",
  "ticket.must_wait": "A ticket that someone holds waits on something again.",
  "ticket.noted": "The holder wrote down where the work stands.",
  "ticket.promise_kept": "What a ticket was flagged for happened, or is not wanted any more.",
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
  "unattended_policy.changed": "A policy for merging without a person was set, changed or removed.",
  "view.pinned": "Someone pinned or unpinned a view.",
  "view.removed": "A view of tickets was removed.",
  "view.saved": "A view of tickets was saved or changed.",
  "wish.wanted": "A person said that they want a piece of work to go on.",
  "work.ended": "Something that takes a while finished, failed or was cancelled.",
  "work.started": "Something that takes a while was started.",
  "workflow.accepted": "Someone accepted a change to a workflow that waited.",
  "workflow.broke": "A step of a workflow failed that did not fail before. It is said once, and not again for each run until the step has succeeded.",
  "workflow.changed_by_agent": "An agent turned on a workflow, or changed one that is on. Whoever answers for the workflow is told.",
  "workflow.declined": "A change to a workflow that waited was declined. The version before it stays in force.",
  "workflow.held_up": "A paused run of a workflow keeps later ones waiting. It is said once for each pause.",
  "workflow.looped": "Workflows started each other so many times in a row that the next one was not started.",
  "workflow.paused": "A workflow was paused. It starts nothing until it is resumed.",
  "workflow.paused_with_agent": "A workflow was paused because an agent that added or changed it is paused or gone. It goes on with the agent, or when a person accepts or takes over the workflow.",
  "workflow.removed": "A workflow was removed. Its runs are kept.",
  "workflow.review_set": "Whether changes to a workflow need a second person was changed.",
  "workflow.saved": "A workflow was created, or a new version of it was saved.",
  "workflow.taken_over": "Someone else became accountable for a workflow.",
  "workflow.turned_on": "A workflow was turned on, or resumed after a pause.",
  "workflow.waiting": "A workflow was changed, and the change waits until someone who manages the place accepts it.",
  "workflow.works_again": "A step of a workflow that had failed succeeded.",
};
