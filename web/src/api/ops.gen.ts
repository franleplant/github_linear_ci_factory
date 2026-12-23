// Written by `cargo xtask generate` from the operation registry. Do not edit.
import type { Kind } from "./command";

/** A limit on what a token or a run may do, whoever is behind it. */
export type Caps = {
  /** The limit for places not listed in `places`. */
  elsewhere: LevelName;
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
/** A time-limited hold on a ticket. */
export type Hold = {
  /** Quote this to act as the holder. It goes up each time the ticket is claimed. */
  epoch: number;
  holder: string;
  /** Milliseconds since 1970. Absent when the hold does not run out. */
  until?: number | null;
};
export type LevelName = "none" | "read" | "write" | "manage";
export type LinkKind = "blocked_by" | "child_of";
export type Member = {
  active: boolean;
  id: string;
  kind: MemberKind;
  name: string;
  role: RoleName;
  /** The person accountable for an agent. An agent without one can do nothing (ACC-5). */
  sponsor?: string | null;
};
export type MemberKind = "person" | "agent";
/** A place and its visibility. */
export type Place = {
  name: string;
  scope: Scope;
  visibility: VisibilityName;
};
export type RoleName = "owner" | "admin" | "member" | "guest" | "outsider";
/** A place with its own access: `org`, `team:…`, `repo:…`, `channel:…`, `member:…`. Everything stored is in exactly one, and access is never set on anything smaller. */
export type Scope = string;
export type Status = "backlog" | "not_started" | "in_progress" | "done" | "cancelled";
export type Subject = {
  member: string;
} | {
  team: string;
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
export type VisibilityName = "public" | "organization" | "private" | "sealed";

export interface Ops {
  /** Adds a person, or an agent with a sponsor, to the organization. */
  "access.add_member": { input: {
  kind: MemberKind;
  name: string;
  /** `member` if left out. Only an owner can appoint owners and administrators. */
  role?: RoleName | null;
  /** The person accountable for an agent. You, if left out. */
  sponsor?: string | null;
}; output: {
  active: boolean;
  id: string;
  kind: MemberKind;
  name: string;
  role: RoleName;
  /** The person accountable for an agent. An agent without one can do nothing (ACC-5). */
  sponsor?: string | null;
} };
  /** Creates a token for signing in from a program, limited to what you choose. */
  "access.add_token": { input: {
  caps?: Caps | null;
  /** Milliseconds since 1970. */
  expires?: number | null;
  /** SHA-256, in lower-case hexadecimal, of a random secret of at least 32 bytes. Whoever makes the token keeps the secret; Plumbline never sees it. */
  hash: string;
  /** The member it signs in as: you, or an agent you sponsor. You, if left out. */
  member?: string | null;
  name: string;
}; output: {
  /** Its own limits, and those of the token it was made with, so a limited token cannot make a stronger one. */
  caps: (Caps)[];
  /** Milliseconds since 1970. */
  expires?: number | null;
  hash: string;
  member: string;
  name: string;
} };
  /** Creates a team, with you managing it. */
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
  /** The member you are signed in as. */
  "access.me": { input: Record<string, never>; output: {
  active: boolean;
  id: string;
  kind: MemberKind;
  name: string;
  role: RoleName;
  /** The person accountable for an agent. An agent without one can do nothing (ACC-5). */
  sponsor?: string | null;
} };
  /** Everyone in the organization, people and agents. */
  "access.members": { input: {
  /** The `next` value of the page before. */
  after?: string | null;
}; output: {
  items: (Member)[];
  /** Pass as `after` to get the next page. Absent when this is the last one. */
  next?: string | null;
} };
  /** Stops an access token from working, at once. */
  "access.revoke_token": { input: {
  hash: string;
}; output: Record<string, never> };
  /** The teams you can see. */
  "access.teams": { input: {
  /** The `next` value of the page before. */
  after?: string | null;
}; output: {
  items: (Place)[];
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
  "access.add_member": { title: "Add member", about: "Adds a person, or an agent with a sponsor, to the organization.", query: false, destructive: false, needs: ["name","kind"], fields: {"kind":"text","name":"text","role":"text","sponsor":"text"} },
  "access.add_token": { title: "Create access token", about: "Creates a token for signing in from a program, limited to what you choose.", query: false, destructive: false, needs: ["name","hash"], fields: {"caps":"json","expires":"json","hash":"text","member":"text","name":"text"} },
  "access.create_team": { title: "New team", about: "Creates a team, with you managing it.", query: false, destructive: false, needs: ["name","handle"], fields: {"handle":"text","name":"text","visibility":"text"} },
  "access.give": { title: "Give access", about: "Sets what a member or team can do in a team, repository or channel.", query: false, destructive: true, needs: ["place","to","level"], fields: {"level":"text","place":"text","to":"json"} },
  "access.me": { title: "Who am I", about: "The member you are signed in as.", query: true, destructive: false, needs: [], fields: {} },
  "access.members": { title: "Members", about: "Everyone in the organization, people and agents.", query: true, destructive: false, needs: [], fields: {"after":"text"} },
  "access.revoke_token": { title: "Revoke access token", about: "Stops an access token from working, at once.", query: false, destructive: true, needs: ["hash"], fields: {"hash":"text"} },
  "access.teams": { title: "Teams", about: "The teams you can see.", query: true, destructive: false, needs: [], fields: {"after":"text"} },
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
  "member.added": "Someone joined the organization, or an agent was created.",
  "team.created": "A team was created.",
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
