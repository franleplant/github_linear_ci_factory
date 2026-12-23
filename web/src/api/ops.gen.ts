// Written by `cargo xtask generate` from the operation registry. Do not edit.
import type { Kind } from "./command";

export type ActionName = "view" | "comment" | "view_transcript" | "edit" | "approve" | "start_workflow" | "answer_decision" | "accept_untrusted" | "change_workflow" | "manage_secrets" | "control_runs" | "change_policy" | "accept_rule_change";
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
/** A limit on what a token or a run may do, whoever is behind it. */
export type Caps = {
  /** The limit for places not listed in `places`. */
  elsewhere: LevelName;
  /** The only operations allowed: names such as `tickets.claim`, or `tickets.*` for a whole area. Every operation, if left out. */
  operations?: (string)[] | null;
  places: Record<string, LevelName>;
};
export type DocHit = {
  /** The first line that has one of the words. */
  line: string;
  page: string;
  section: string;
  title: string;
};
export type DocPage = {
  about: string;
  /** Pass it to `docs.read`. */
  page: string;
  title: string;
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
/** A place with its own access: `org`, `team:…`, `repo:…`, `channel:…`, `member:…`. Everything stored is in exactly one, and access is never set on anything smaller. */
export type Scope = string;
export type Status = "backlog" | "not_started" | "in_progress" | "done" | "cancelled";
export type Step = {
  level: LevelName;
  reason: Reason;
  /** The team, sponsor or person it comes through. */
  through?: Subject | null;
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
  /** In Markdown. */
  text: string;
  title: string;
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
}
export type OpName = keyof Ops;

export const ops: Record<OpName, { title: string; about: string; query: boolean; destructive: boolean; needs: string[]; fields: Record<string, Kind> }> = {
  "access.add_member": { title: "Add member", about: "Creates an agent with a sponsor, or adds a person who will sign in later. To invite a person, use access.invite.", query: false, destructive: false, needs: ["name","kind"], fields: {"about":"text","kind":"text","name":"text","role":"text","sponsor":"json"} },
  "access.add_to_team": { title: "Add to team", about: "Puts a member in a team, with everything the team can reach.", query: false, destructive: true, needs: ["team","member"], fields: {"member":"text","team":"text"} },
  "access.add_token": { title: "Create access token", about: "Creates a token for signing in from a program, limited to what you choose. It never does more than the member can, and what it does is shown as done by it.", query: false, destructive: false, needs: ["name","hash"], fields: {"caps":"json","expires":"json","hash":"text","member":"text","name":"text"} },
  "access.audit": { title: "Audit log", about: "Who changed access, policy, secrets and members, when and through which route, newest first. For administrators. Follow `next` to export all of it.", query: true, destructive: false, needs: [], fields: {"before":"json","event":"text","everything":"flag","limit":"json","member":"text","object":"text","since":"json","until":"json"} },
  "access.change_organization": { title: "Change organization", about: "Changes the organization's name, or whether content by any member is trusted.", query: false, destructive: true, needs: [], fields: {"name":"text","trusts_members":"flag"} },
  "access.change_team": { title: "Change team", about: "Renames a team or changes who can read it without being invited.", query: false, destructive: true, needs: ["team"], fields: {"name":"text","team":"text","visibility":"text"} },
  "access.create_team": { title: "New team", about: "Creates a team, with you in it and managing it. Everyone in a team can write to it.", query: false, destructive: false, needs: ["name","handle"], fields: {"handle":"text","name":"text","visibility":"text"} },
  "access.explain": { title: "Why can they do this?", about: "Says whether a member can do something to an object, and which rule decides it. For yourself, or for anyone where you have manage access.", query: true, destructive: false, needs: ["member","object"], fields: {"action":"text","member":"text","object":"text"} },
  "access.give": { title: "Give access", about: "Sets what a member or team can do in a team, repository or channel.", query: false, destructive: true, needs: ["place","to","level"], fields: {"level":"text","place":"text","to":"json"} },
  "access.invitations": { title: "Invitations", about: "Open invitations you can withdraw.", query: true, destructive: false, needs: [], fields: {"after":"text"} },
  "access.invite": { title: "Invite", about: "Invites a person to the organization by email, by a link, or both. Whoever manages a place can invite guests to it.", query: false, destructive: false, needs: [], fields: {"days":"json","email":"text","hash":"text","level":"text","place":"text","role":"text"} },
  "access.me": { title: "Who am I", about: "The member you are signed in as.", query: true, destructive: false, needs: [], fields: {} },
  "access.member": { title: "Member", about: "One member: their profile, teams, access, and the agents they answer for.", query: true, destructive: false, needs: ["member"], fields: {"member":"text"} },
  "access.members": { title: "Members", about: "Everyone in the organization, people and agents. A guest sees those they share a place with.", query: true, destructive: false, needs: [], fields: {"after":"text","left":"flag"} },
  "access.organization": { title: "Organization", about: "The organization's name and settings.", query: true, destructive: false, needs: [], fields: {} },
  "access.picture": { title: "Picture", about: "A member's picture.", query: true, destructive: false, needs: ["member"], fields: {"member":"text"} },
  "access.place": { title: "Who has access", about: "Who was given access to a team, repository or channel, and who can read it without that. Owners and administrators manage every place except private channels.", query: true, destructive: false, needs: ["place"], fields: {"place":"text"} },
  "access.remove_from_team": { title: "Remove from team", about: "Takes a member out of a team, or lets you leave it. What they were given directly stays.", query: false, destructive: true, needs: ["team","member"], fields: {"member":"text","team":"text"} },
  "access.remove_member": { title: "Remove from organization", about: "Takes someone out of the organization, or lets you leave it. Their access and tokens end at once, their agents pause, and what they made stays.", query: false, destructive: true, needs: ["member"], fields: {"member":"text"} },
  "access.revoke_token": { title: "Revoke access token", about: "Stops an access token, and any made with it, from working at once. Administrators can revoke anyone's.", query: false, destructive: true, needs: ["client"], fields: {"client":"text"} },
  "access.set_profile": { title: "Edit profile", about: "Changes the name, description or picture of you, or of an agent you answer for.", query: false, destructive: false, needs: ["member"], fields: {"about":"text","member":"text","name":"text","picture":"text"} },
  "access.set_role": { title: "Change role", about: "Changes a member's role in the organization. Only an owner can appoint or change owners and administrators.", query: false, destructive: true, needs: ["member","role"], fields: {"member":"text","role":"text"} },
  "access.set_sponsor": { title: "Become sponsor", about: "Makes you, another person or a team accountable for an agent. A paused agent continues with whatever its new sponsor can do.", query: false, destructive: true, needs: ["agent"], fields: {"agent":"text","sponsor":"json"} },
  "access.team": { title: "Team", about: "One team: who is in it and what it can reach.", query: true, destructive: false, needs: ["team"], fields: {"team":"text"} },
  "access.teams": { title: "Teams", about: "The teams you can see.", query: true, destructive: false, needs: [], fields: {"after":"text"} },
  "access.tokens": { title: "Access tokens", about: "Access tokens of you or an agent you answer for: what each is limited to and when it was last used.", query: true, destructive: false, needs: [], fields: {"member":"text"} },
  "access.who": { title: "Who did this", about: "The names to show beside something: the member, their sponsor if it is an agent, and the program that acted for them.", query: true, destructive: false, needs: ["member"], fields: {"client":"text","member":"text","run":"text"} },
  "access.withdraw_invitation": { title: "Withdraw invitation", about: "Stops an invitation from being accepted.", query: false, destructive: true, needs: ["invitation"], fields: {"invitation":"text"} },
  "code.branches": { title: "Branches", about: "A repository's branches, by name, with the commit each is at.", query: true, destructive: false, needs: ["repo"], fields: {"after":"text","repo":"text","starting":"text"} },
  "code.create": { title: "New repository", about: "Creates an empty repository, with you managing it. Push to it with Git, or add files here.", query: false, destructive: false, needs: ["name"], fields: {"default_branch":"text","description":"text","name":"text","visibility":"text"} },
  "code.push": { title: "Move branches", about: "Creates, moves or deletes branches and tags, to commits that are already in the repository. The rules for each branch apply, as with git push.", query: false, destructive: true, needs: ["repo","moves"], fields: {"all_or_nothing":"flag","moves":"json","received":"text","repo":"text"} },
  "code.remove_rule": { title: "Remove branch rule", about: "Ends a rule. The branches it covered can then change without it. What it said stays on record.", query: false, destructive: true, needs: ["repo","id"], fields: {"id":"text","repo":"text"} },
  "code.repositories": { title: "Repositories", about: "The repositories you can read, by name.", query: true, destructive: false, needs: [], fields: {"after":"text"} },
  "code.repository": { title: "Repository", about: "One repository: its settings, who can see it, and what you can do in it.", query: true, destructive: false, needs: ["repo"], fields: {"repo":"text"} },
  "code.rule_history": { title: "Rule history", about: "Every version of a branch rule, oldest first, with who set it and when.", query: true, destructive: false, needs: ["repo","id"], fields: {"id":"text","repo":"text"} },
  "code.rules": { title: "Branch rules", about: "What has to be true before branches change: who can push, checks, approvals, evidence, and the merge queue.", query: true, destructive: false, needs: ["repo"], fields: {"branch":"text","repo":"text"} },
  "code.set_rule": { title: "Set branch rule", about: "Adds a rule for branches, or changes one. All rules that cover a branch apply together. Every change is recorded.", query: false, destructive: true, needs: ["repo","rule"], fields: {"id":"text","repo":"text","rule":"json"} },
  "code.tags": { title: "Tags", about: "A repository's tags, by name.", query: true, destructive: false, needs: ["repo"], fields: {"after":"text","repo":"text","starting":"text"} },
  "docs.list": { title: "Documentation", about: "Every page of the documentation: a guide and a reference for each area, and guides to getting connected.", query: true, destructive: false, needs: [], fields: {} },
  "docs.read": { title: "Read documentation", about: "One page of the documentation, as Markdown. The names are in the list of pages.", query: true, destructive: false, needs: ["page"], fields: {"page":"text"} },
  "docs.search": { title: "Search documentation", about: "Finds the sections of the documentation that contain all the given words.", query: true, destructive: false, needs: ["words"], fields: {"words":"text"} },
  "files.discard": { title: "Discard upload", about: "Removes a file you uploaded and have not used anywhere.", query: false, destructive: false, needs: ["file"], fields: {"file":"text"} },
  "files.get": { title: "File", about: "What a file is, and its contents if it is small. Larger files have an address to download from.", query: true, destructive: false, needs: ["file"], fields: {"file":"text"} },
  "files.put": { title: "Upload file", about: "Uploads a small file that only you can see, to then use in a message, comment or release. Larger files go to the upload address.", query: false, destructive: false, needs: ["name","base64"], fields: {"base64":"text","name":"text"} },
  "tickets.cancel": { title: "Cancel ticket", about: "Closes a ticket without doing it.", query: false, destructive: false, needs: ["ticket"], fields: {"epoch":"json","ticket":"text"} },
  "tickets.claim": { title: "Claim", about: "Takes a ticket that is ready, so that nobody else works on it. The answer has the epoch to quote when changing it.", query: false, destructive: false, needs: ["ticket"], fields: {"minutes":"json","ticket":"text"} },
  "tickets.claim_next": { title: "Claim next", about: "Claims the first ready ticket of a team in one step. No ticket in the answer means nothing is ready.", query: false, destructive: false, needs: ["team"], fields: {"minutes":"json","team":"text"} },
  "tickets.create": { title: "New ticket", about: "Creates a ticket in a team, ready to start unless you put it in the backlog.", query: false, destructive: false, needs: ["team","title"], fields: {"backlog":"flag","description":"text","priority":"json","team":"text","title":"text"} },
  "tickets.finish": { title: "Finish", about: "Marks a ticket you hold as done.", query: false, destructive: false, needs: ["ticket","epoch"], fields: {"epoch":"json","ticket":"text"} },
  "tickets.get": { title: "Ticket", about: "One ticket, what it waits on, and what waits on it.", query: true, destructive: false, needs: ["ticket"], fields: {"ticket":"text"} },
  "tickets.link": { title: "Link tickets", about: "Makes a ticket wait on another, or gives it a parent. Refused if work could then never be started.", query: false, destructive: false, needs: ["ticket","kind","other"], fields: {"kind":"text","other":"text","ticket":"text"} },
  "tickets.list": { title: "Tickets", about: "A team's tickets, most urgent first and then oldest first.", query: true, destructive: false, needs: ["team"], fields: {"after":"text","finished":"flag","team":"text"} },
  "tickets.ready": { title: "Ready work", about: "Tickets that can be started now: not started, not held, and waiting on nothing. Most urgent first, then oldest.", query: true, destructive: false, needs: ["team"], fields: {"limit":"json","team":"text"} },
  "tickets.release": { title: "Release", about: "Gives a ticket you hold back, so that someone else can take it.", query: false, destructive: false, needs: ["ticket","epoch"], fields: {"epoch":"json","ticket":"text"} },
  "tickets.renew": { title: "Renew hold", about: "Keeps your hold on a ticket for longer.", query: false, destructive: false, needs: ["ticket","epoch"], fields: {"epoch":"json","minutes":"json","ticket":"text"} },
  "tickets.reopen": { title: "Reopen", about: "Opens a finished or cancelled ticket again.", query: false, destructive: false, needs: ["ticket"], fields: {"ticket":"text"} },
  "tickets.unlink": { title: "Remove link", about: "Removes a link between two tickets.", query: false, destructive: false, needs: ["ticket","kind","other"], fields: {"kind":"text","other":"text","ticket":"text"} },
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
  "organization.changed": "A setting of the whole organization changed.",
  "repository.changed": "A repository was renamed, or its settings changed.",
  "repository.created": "A repository was created.",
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
};
