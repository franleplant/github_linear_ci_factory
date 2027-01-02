// The page of one ticket.
import { ArrowRightLeft, BookOpen, Copy, CopyPlus, GitBranch, Link2, Pencil, X } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { type Refused, nowIn, useAct, useActNow, useAll, useRead, useStart } from "../../api/client";
import { type LinkKind, type Ops, type Project, type RelationKind } from "../../api/ops.gen";
import { fromServer, number, plural, rich, t } from "../../text";
import { Act, AskedChange, By, CheckField, EvidenceOf, Facts, FormButton, InBrief, Loaded, Menu, Notice, ObjectPage, Picker, Rarely, Reaches, Reference, Row, Rows, RefusalText, Reworded, Said, Section, SelectField, Side, StatusMark, Tag, TextField, Through, Time, Who, toast, useCommand, useMembers, useNames, usePrefs, useTeams } from "../../ui";
import { AskedBefore, CorrectForGood } from "../agents/Corrections";
import { SpotCheck } from "../agents/SpotChecks";
import { Moderate, Order } from "../moderation/parts";
import { CameBefore } from "./Before";
import { BeforeGiving } from "./BeforeGiving";
import { WhatBroughtIt } from "./Cause";
import { CancelTicket, GiveInstead, HearsOfIt } from "./Change";
import { ConflictsOf } from "./Conflicts";
import { promiseFacts } from "./Flagged";
import { Exchange } from "./Outside";
import { GiveAgain, GiveTo, SendBack, Tried, isGiven, isHandedIn, useAble, useStopped } from "./Give";
import { AskForTickets } from "./Proposals";
import { Suggestions } from "./Triage";
import { ChangedSince } from "../chat/Decision";
import { TicketFields, cleared, fieldsOf } from "./fields";
import { sentence } from "./history";
import { WantedBy } from "../plans/Customers";
import { Overlapping } from "./Overlaps";
import { OwnValue, State, TicketRows, categories, cycleName, dayName, isClosed, priorities, useFlow } from "./state";
import type { Detail, Ticket } from "./types";
import "./tickets.css";

const kinds: [LinkKind, string][] = [
  ["blocked_by", t("Waits on")],
  ["child_of", t("Is a part of")],
  ["related_to", t("Is related to")],
  ["replaces", t("Replaces")],
  ["found_while", t("Was found while working on")],
  ["decision", t("Waits on a decision")],
  ["pull_request", t("Waits on a pull request")],
  ["run", t("Waits on a run")],
];

/** Says what holds the ticket up, down to the work at the bottom of it (TKT-10). */
function WhyNot(p: { ticket: Ticket; /** Someone who has it begins by themselves, so only what they wait for matters. */ given: boolean }) {
  const why = useRead("tickets.why", { ticket: p.ticket.id }).data;
  if (!why || why.ready || why.reasons.length === 0) return null;
  return (
    <Section title={t("Why it is not ready")}>
      {!(p.given && why.roots.length > 0) && (
        <ul className="reasons">
          {why.reasons.map((r) => (
            <li key={r}>{fromServer(r)}</li>
          ))}
        </ul>
      )}
      {why.roots.length > 0 && (
        <p className="roots finger">
          <span className="muted">{t("Start here:")}</span>
          {why.roots.map((r) => (
            <Reference key={r.id} subject={subjectOf(r.kind, r.id)} />
          ))}
        </p>
      )}
      {why.hidden > 0 && <p className="muted small">{plural(why.hidden, { one: "One more is in a place you cannot see.", other: "{n} more are in places you cannot see." })}</p>}
    </Section>
  );
}

const subjectOf = (kind: string, id: string): string => `${kind === "pull_request" ? "pull" : kind}:${id}`;

/** The decisions, pull requests and runs it was told to wait on, and a way to stop that. */
function WaitsOutside(p: { ticket: Ticket; on: Detail["waits_on"] }) {
  const start = useStart();
  if (p.on.length === 0) return null;
  const stop = (kind: LinkKind, other: string) => {
    const link = { ticket: p.ticket.id, kind, other };
    const problem = (e: Refused) => toast({ text: e.refusal.message, problem: true });
    start("tickets.unlink", link).then(() => toast({ text: t("Link removed"), undo: () => void start("tickets.link", link).catch(problem) }), problem);
  };
  return (
    <Section title={t("Told to wait on")}>
      <ul className="plain">
        {p.on.map((o) => (
          <li key={o.kind + o.id} className="outside-wait finger">
            <Reference subject={subjectOf(o.kind, o.id)} />
            {!isClosed(p.ticket.category) && (
              <button type="button" className="icon-button" aria-label={t("Stop waiting on {title}", { title: o.title })} onClick={() => stop(o.kind as LinkKind, o.id)}>
                <X aria-hidden="true" />
              </button>
            )}
          </li>
        ))}
      </ul>
    </Section>
  );
}

type Closer = Detail["pulls"][number];
function Stands(p: { state: Closer["state"] }) {
  switch (p.state) {
    case "merged":
      return <StatusMark mark="done" tone="good">{t("Merged")}</StatusMark>;
    case "queued":
      return <StatusMark mark="half">{t("In the merge queue")}</StatusMark>;
    case "open":
      return <StatusMark mark="half">{t("In review")}</StatusMark>;
    case "draft":
      return <StatusMark mark="dashed">{t("Draft")}</StatusMark>;
    case "closed":
      return <StatusMark mark="crossed">{t("Closed without merging")}</StatusMark>;
  }
}

function Criteria(p: { ticket: Ticket; pulls: Closer[] }) {
  const { criteria, proof } = p.ticket;
  if (criteria.length === 0) return null;
  const landed = p.pulls.some((x) => x.state === "merged") && p.pulls.every((x) => x.state === "merged" || x.state === "closed");
  const open = !isClosed(p.ticket.category);
  return (
    <Section title={t("Acceptance criteria")}>
      <ul className="criteria">
        {criteria.map((c) => (
          <li key={c.id}>
            <span dir="auto">{c.text}</span>
            {c.accepted ? (
              <StatusMark mark="done" tone="good">{t("Supported, reviewed")}</StatusMark>
            ) : c.supported ? (
              <StatusMark mark="done" tone="good">{t("Supported")}</StatusMark>
            ) : (
              <StatusMark mark="empty">{t("No evidence")}</StatusMark>
            )}
          </li>
        ))}
      </ul>
      {proof !== "none" && open && (
        <p className="muted small">
          {landed && <>{t("The code is merged.")} </>}
          {proof === "supported" ? t("It can be done once evidence supports each of these.") : t("It can be done once someone independent accepted the evidence for each of these.")}
        </p>
      )}
    </Section>
  );
}

function LatestNote(p: { detail: Detail; mine: number | undefined }) {
  const { note, ticket, word } = p.detail;
  // What was next when it went to review or was done has happened since, unless someone wrote it after that.
  const isPast = /^(in_review|done|cancelled|duplicate)$/.test(ticket.category) && (ticket.changed?.status ?? 0) > (note?.seq ?? 0);
  const parts: [string, string | undefined][] = [
    [t("Done so far"), note?.progress],
    [t("Learned"), note?.findings],
    // Once it is done, that stands with what is behind it.
    [t("It took this for granted"), word ? undefined : note?.assumed?.join("\n\n")],
    [t("It took this for granted, and it is wrong"), note?.wrong?.join("\n\n")],
    [t("Next"), isPast ? undefined : note?.next],
  ];
  const mine = p.mine;
  // Why its agent stopped stands above already, where that is all there is.
  const stopped = useRead("tickets.before_giving", { ticket: ticket.id }, ticket.category === "not_started").data?.stopped;
  const said = parts.flatMap(([, text]) => (text?.trim() ? [text.trim()] : []));
  if (mine === undefined && (!note || (stopped?.why && note.author.member === stopped.agent && said.length === 1 && said[0] === stopped.why))) return null;
  return (
    <Section
      title={t("Where it stands")}
      actions={
        mine !== undefined && (
          <FormButton
            op="tickets.note"
            input={(form) => ({
              ticket: ticket.id,
              epoch: mine,
              progress: String(form.get("progress")),
              findings: String(form.get("findings")),
              next: String(form.get("next")),
            })}
          >
            <TextField name="progress" label={t("Done so far")} rows={2} autoFocus />
            <TextField name="findings" label={t("Learned")} hint={t("Include what did not work.")} rows={2} />
            <TextField name="next" label={t("Next")} rows={2} />
          </FormButton>
        )
      }
    >
      {note ? (
        <div className="handover">
          {parts.map(
            ([name, said]) =>
              said && (
                <div key={name}>
                  <h3>{name}</h3>
                  <Said text={said} />
                </div>
              ),
          )}
          <p className="muted small">
            <By of={note.author} /> <Time at={note.at} />
          </p>
        </div>
      ) : (
        <p className="muted">{t("No note yet. Write one before you hand this over, so that nobody starts again.")}</p>
      )}
    </Section>
  );
}

function History(p: { ticket: string }) {
  const [before, setBefore] = useState<number[]>([]);
  return (
    <Section title={t("History")} folded>
      <ol className="history">
        {[undefined, ...before].map((b, i) => (
          <Moments key={b ?? "now"} ticket={p.ticket} before={b} {...(i === before.length ? { onMore: (next: number) => setBefore([...before, next]) } : {})} />
        ))}
      </ol>
    </Section>
  );
}
const PAGE = 50;
/** The parts that say what is asked for. What was in them before is kept. */
const asks = ["title", "description", "criteria"];

function WhatChanged(p: { ticket: string; at: number }) {
  const [open, setOpen] = useState(false);
  const read = useRead("tickets.wordings", { ticket: p.ticket, at: p.at }, open);
  return (
    <>
      <button type="button" className="button quiet" aria-expanded={open} onClick={() => setOpen(!open)}>
        {open ? t("Hide") : t("See what changed")}
      </button>
      {open && <Loaded read={read}>{({ changes: [one] }) => (one ? <AskedChange of={one} /> : <p className="muted">{t("What was different then is not kept.")}</p>)}</Loaded>}
    </>
  );
}

function Moments(p: { ticket: string; before: number | undefined; onMore?: (next: number) => void }) {
  const items = useRead("tickets.history", { ticket: p.ticket, ...(p.before ? { before: p.before } : {}) }).data ?? [];
  const last = items.at(-1);
  return (
    <>
      {items.map((h, i) => {
        // Both teams are told when it moves from one to the other. Here once is enough.
        const twice = h.event.kind === "ticket.moved_team" && items[i - 1]?.event.kind === h.event.kind && items[i - 1]?.at === h.at;
        const said = twice ? undefined : sentence(h, p.ticket);
        return (
          said !== undefined && (
            <li key={`${h.seq}:${i}`}>
              <span className="happened finger">{said}</span>
              <Through route={h.actor.route} askedBy={h.actor.asked_by} suggested={Boolean(h.actor.suggested)} />
              <Time at={h.at} />
              {h.event.kind === "ticket.changed" && (h.event.data as { fields: string[] }).fields.some((f) => asks.includes(f)) && <WhatChanged ticket={p.ticket} at={h.at} />}
            </li>
          )
        );
      })}
      {p.onMore && last && items.length >= PAGE && (
        <li>
          <button type="button" className="button quiet" onClick={() => p.onMore?.(last.seq)}>
            {t("Show earlier")}
          </button>
        </li>
      )}
    </>
  );
}

/** The circle a refused link would have closed, as far as the reader can see it (TKT-7). */
function Circle(p: { error: Refused | null }) {
  const circle = (p.error?.refusal.detail as { cycle?: ({ ticket?: string; pull_request?: string } | null)[] } | undefined)?.cycle;
  if (!circle) return null;
  return (
    <ol className="circle" aria-label={t("The circle")}>
      {circle.map((x, i) => (
        <li key={i}>
          {x ? <Reference subject={x.ticket ? `ticket:${x.ticket}` : `pull:${x.pull_request}`} plain /> : <span className="muted">{t("Something in a place you cannot see")}</span>}
        </li>
      ))}
    </ol>
  );
}

/** What a ticket can be linked to in this way: only what is not over, for things to wait on. */
function useOthers(kind: LinkKind, ticket: Ticket, wanted: boolean): { value: string; name: string; note?: string }[] | undefined {
  const outside = kind === "decision" || kind === "pull_request" || kind === "run";
  // The first page of each, which has the newest. What is older cannot be chosen here yet.
  const tickets = useRead("tickets.list", { team: ticket.team, limit: 500 }, wanted && !outside).data;
  const decisions = useRead("decisions.list", {}, wanted && kind === "decision").data;
  const pulls = useRead("pulls.list", {}, wanted && kind === "pull_request").data;
  const runs = useRead("runs.list", { open: true }, wanted && kind === "run").data;
  if (kind === "decision") return decisions?.items.map(({ decision: d }) => ({ value: d.id, name: d.question }));
  if (kind === "pull_request") return pulls?.items.map(({ pull, repo_name }) => ({ value: String(pull.id), name: pull.title, note: `${repo_name} #${pull.id}` }));
  if (kind === "run") return runs?.items.map((r) => ({ value: r.id, name: r.name, note: r.id }));
  return tickets?.items.filter((x) => x.id !== ticket.id).map((x) => ({ value: x.id, name: x.title, note: x.id }));
}

function AddLink(p: { ticket: Ticket }) {
  const [kind, setKind] = useState<LinkKind>("blocked_by");
  const link = useAct("tickets.link");
  // Most who read a ticket add no link. The lists are long, so they are read once someone wants to.
  const [wanted, setWanted] = useState(false);
  const others = useOthers(kind, p.ticket, wanted);
  useCommand({ id: "add-link", name: t("Add a link"), keys: "l", icon: <Link2 aria-hidden="true" />, run: () => setWanted(true) });
  if (!wanted)
    return (
      <button type="button" className="button" onClick={() => setWanted(true)}>
        <Link2 aria-hidden="true" />
        {t("Add a link")}
      </button>
    );
  return (
    <div className="add-link">
      <label className="field">
        <span className="label">{t("Link")}</span>
        <select autoFocus value={kind} onChange={(e) => setKind(e.target.value as LinkKind)}>
          {kinds.map(([value, name]) => (
            <option key={value} value={value}>
              {name}
            </option>
          ))}
        </select>
      </label>
      <Picker
        key={kind}
        label={kind === "decision" ? t("Decision") : kind === "pull_request" ? t("Pull request") : kind === "run" ? t("Run") : t("Other ticket")}
        busy={link.isPending}
        options={others ?? []}
        waiting={!others}
        onPick={(other) => link.mutate({ ticket: p.ticket.id, kind, other })}
      />
      <RefusalText error={link.error} />
      <Circle error={link.error} />
    </div>
  );
}

/** What the ticket is planned into. Shown where there is something to choose. */
function planFacts(x: Ticket, projects: Project[], cycles: { id: string; is_current: boolean }[], set: (input: Omit<Ops["tickets.update"]["input"], "ticket">) => void): [string, ReactNode][] {
  const milestones = projects.find((p) => p.id === x.project)?.milestones ?? [];
  const one = (name: "project" | "milestone" | "cycle", keys: string, label: string, change: string, now: ReactNode, all: { id: string; name: string; note?: string }[]): [string, ReactNode][] =>
    all.length || x[name]
      ? [
          [
            label,
            <Menu
              key={name}
              label={change}
              keys={keys}
              className="inline-choice"
              button={now}
              choices={[{ name: t("None"), chosen: !x[name], run: () => set({ clear: [name] }) }, ...all.map((o) => ({ name: o.name, chosen: o.id === x[name], ...(o.note ? { note: o.note } : {}), run: () => set({ [name]: o.id }) }))]}
            />,
          ],
        ]
      : [];
  const project = projects.find((p) => p.id === x.project);
  return [
    ...one("project", "t p", t("Project"), t("Change project"), x.project ? <bdi>{project?.name ?? x.project}</bdi> : t("None"), projects),
    ...one("milestone", "t m", t("Milestone"), t("Change milestone"), x.milestone ? <bdi>{milestones.find((m) => m.id === x.milestone)?.name ?? x.milestone}</bdi> : t("None"), milestones.map((m) => ({ id: m.id ?? "", name: m.name }))),
    ...one("cycle", "t c", t("Cycle"), t("Change cycle"), x.cycle ? cycleName(x.cycle) : t("None"), cycles.map((c) => ({ id: c.id, name: cycleName(c.id), ...(c.is_current ? { note: t("now") } : {}) }))),
  ];
}

/** What changing some of its fields makes of a ticket. */
function changed(d: Detail, input: Ops["tickets.update"]["input"]): Detail {
  if (d.ticket.id !== input.ticket) return d;
  const { ticket: _, clear = [], criteria, fields, ...set } = input;
  const now = d.ticket;
  return {
    ...d,
    ticket: {
      ...now,
      ...set,
      // Those whose words do not change keep their evidence.
      ...(criteria ? { criteria: criteria.map((text, n) => now.criteria.find((c) => c.text === text) ?? { id: `new-${n}`, text }) } : {}),
      ...(fields ? { fields: { ...now.fields, ...fields } } : {}),
      ...Object.fromEntries(clear.map((name) => [name, null])),
    } as Ticket,
  };
}

/** The hold of someone whose claim the server has not answered. Only the answer says which epoch it has. */
const COMING = 0;

/** What can be set at once, without opening a form. */
function Details(p: { detail: Detail; mine: number | undefined }) {
  const x = p.detail.ticket;
  const flow = useFlow(x.team);
  const members = useMembers();
  // Both show at once. If one is refused, it is taken back and the reason is given.
  const update = useActNow("tickets.update", "tickets.get", changed);
  const move = useActNow("tickets.set_status", "tickets.get", (d, input) => {
    const to = flow?.statuses.find((s) => s.id === input.status);
    return to && d.ticket.id === input.ticket ? { ...d, ticket: { ...d.ticket, status: to.id, category: to.category } } : d;
  });
  const [error, setError] = useState<Refused | null>(null);
  const act = { onError: setError, onSuccess: () => setError(null) };
  const projects = useAll("projects.list", { team: x.team }).data?.items.map((s) => s.project) ?? [];
  const cycles = (useRead("cycles.list", { team: x.team }, Boolean(flow?.cycles)).data ?? []).filter((c) => !c.ended).toReversed();
  const teams = useTeams();
  const status = flow?.statuses.find((s) => s.id === x.status);
  const type = flow?.types.find((k) => k.id === x.type);
  return (
    <Side title={t("Details")}>
      <Facts
        facts={[
          [
            t("Status"),
            <Menu
              key="status"
              label={t("Change status")}
              keys="s"
              className="inline-choice"
              button={status ? t(status.name) : categories[x.category].name}
              choices={(flow?.statuses ?? [])
                .filter((s) => s.category !== "triage" && s.category !== "duplicate")
                .map((s) => ({
                  name: t(s.name),
                  chosen: s.id === x.status,
                  run: () => move.mutate({ ticket: x.id, status: s.id, epoch: p.mine ?? null }, act),
                }))}
            />,
          ],
          [
            t("Priority"),
            <Menu
              key="priority"
              label={t("Change priority")}
              keys="p"
              className="inline-choice"
              button={priorities[x.priority]}
              choices={priorities.map((name, i) => ({ name, chosen: i === x.priority, run: () => update.mutate({ ticket: x.id, priority: i }, act) }))}
            />,
          ],
          [
            t("Assignee"),
            x.hold ? (
              <Who key="assignee" id={x.hold.holder} />
            ) : (
              <Menu
                key="assignee"
                label={t("Change assignee")}
                keys="a"
                className="inline-choice"
                button={x.assignee ? <Who id={x.assignee} /> : t("Nobody")}
                choices={[
                  { name: t("Nobody"), chosen: !x.assignee, run: () => update.mutate({ ticket: x.id, clear: ["assignee"] }, act) },
                  ...[...members.values()].filter((m) => m.active).map((m) => ({ name: m.name, ...(m.kind === "agent" ? { note: t("Agent") } : {}), chosen: m.id === x.assignee, run: () => update.mutate({ ticket: x.id, assignee: m.id }, act) })),
                ]}
              />
            ),
          ],
          ...planFacts(x, projects, cycles, (input) => update.mutate({ ticket: x.id, ...input }, act)),
          ...promiseFacts(p.detail.promises),
          [t("Team"), <Link key="team" to={`/tickets/${x.team}`}><bdi>{teams.get(x.team) ?? x.team}</bdi></Link>],
          [t("Type"), type ? t(type.name) : flow ? <bdi key="type">{x.type}</bdi> : ""],
          ...(x.labels.length ? [[t("Labels"), <span key="labels" className="ticket-meta">{x.labels.map((l) => <Tag key={l}><bdi>{l}</bdi></Tag>)}</span>] as [string, ReactNode]] : []),
          ...(x.needs.length ? [[t("Skills needed"), <span key="needs" className="ticket-meta">{x.needs.map((l) => <Tag key={l} long><bdi>{l}</bdi></Tag>)}</span>] as [string, ReactNode]] : []),
          ...(x.due ? [[t("Due"), <time key="due" dateTime={x.due}>{dayName(x.due)}</time>] as [string, ReactNode]] : []),
          ...(x.estimate != null ? [[t("Estimate"), String(x.estimate)] as [string, ReactNode]] : []),
          ...(flow?.fields ?? []).filter((f) => x.fields[f.id] != null).map((f): [string, ReactNode] => [f.name, <OwnValue key={f.id} type={f.type} value={x.fields[f.id]} />]),
          ...(x.hold?.until ? [[t("Held until"), <Time key="until" at={x.hold.until} style="clock" />] as [string, ReactNode]] : []),
          ...(x.hold?.length && !x.hold.until ? [[t("Held until"), /^(run|decision):/.test(x.hold.paused?.by ?? "") ? t("No end while its agent waits") : x.hold.paused ? t("No end while agents are paused") : t("No end while its pull request waits on others")] as [string, ReactNode]] : []),
          ...(x.put_off ? [[t("Put off until"), <Time key="off" at={x.put_off} />] as [string, ReactNode]] : []),
          [t("Added by"), x.created_by.member ? <By key="who" of={x.created_by} /> : t("Someone outside")],
          [t("Added"), <Time key="when" at={x.created_at} />],
        ]}
      />
      <RefusalText error={error} />
    </Side>
  );
}

/** Every push comes through Git, so only another program is worth a word. */
function PushedBy(p: { of: NonNullable<Detail["branches"]>[number]["by"] }) {
  const { member, client, run } = p.of;
  const who = useRead("access.who", { member, client: client ?? null }, !!client);
  const git = who.isPending || who.data?.client === t("Git");
  return <By of={client && git ? { member, ...(run && { run }) } : p.of} />;
}

/** The way from a ticket that someone works on to its pull request: what to call the branch, and once it is pushed, what comes next. */
function ItsBranch(p: { detail: Detail }) {
  const { branches = [], pulls, ticket } = p.detail;
  const me = useRead("access.me", {}).data;
  // An agent is told this as it takes the ticket.
  if (me?.kind !== "person") return null;
  if (branches.length > 0)
    return (
      <Section title={t("Pushed, and without a pull request")}>
        <Rows label={t("Pushed, and without a pull request")}>
          {branches.map((b) => (
            <Row
              key={`${b.repo}/${b.branch}`}
              title={b.branch}
              status={<Reference subject={`repo:${b.repo}`} plain />}
              meta={
                <>
                  <PushedBy of={b.by} />
                  <Time at={b.at} style="age" />
                </>
              }
              actions={
                <Link className="button" to={`/pulls/new?${new URLSearchParams({ repo: b.repo, branch: b.branch })}`}>
                  {t("Open pull request")}
                </Link>
              }
            />
          ))}
        </Rows>
      </Section>
    );
  if (pulls.length > 0) return null;
  return (
    <p className="muted ticket-branch">
      <span>{rich("If it takes code, name the branch {branch}. Then its pull request belongs to this ticket.", { branch: <bdi key="b" className="mono">{branchFor(ticket)}</bdi> })}</span>
      <button type="button" className="icon-button" aria-label={t("Copy the name for the branch")} title={t("Copy the name for the branch")} onClick={() => copyBranch(ticket)}>
        <Copy aria-hidden="true" />
      </button>
    </p>
  );
}

/** A branch that starts with the ticket's id belongs to it: only whoever holds the ticket can push to it. */
function branchFor(ticket: Ticket): string {
  const words = ticket.title.toLowerCase().normalize("NFKD").replace(/[^a-z0-9]+/g, "-").slice(0, 40).replace(/^-+|-+$/g, "");
  return `${ticket.id}-${words || "work"}`;
}
const copyBranch = (ticket: Ticket) => void navigator.clipboard.writeText(branchFor(ticket)).then(() => toast({ text: t("Branch name copied") }));
function CopyBranch(p: { ticket: Ticket }) {
  const copy = () => copyBranch(p.ticket);
  useCommand({ id: "copy-branch", name: t("Copy branch name"), icon: <GitBranch aria-hidden="true" />, run: copy });
  return (
    <button type="button" className="button" onClick={copy}>
      <GitBranch aria-hidden="true" />
      {t("Copy branch name")}
    </button>
  );
}

/** Shows a ticket in another category before the server has answered. */
function useMoved(x: Ticket) {
  const flow = useFlow(x.team);
  return (category: Ticket["category"], hold: Ticket["hold"] = null) =>
    nowIn<"tickets.claim" | "tickets.finish" | "tickets.release", "tickets.get">("tickets.get", (d, input) =>
      d.ticket.id === input.ticket ? { ...d, ready: false, ticket: { ...d.ticket, category, status: flow?.statuses.find((s) => s.category === category)?.id ?? category, hold } } : d,
    );
}

/** The next step for whoever opens it. */
/** What stands behind a ticket that an agent finished: its last words, what it says is left, and what it made. */
function Behind(p: { detail: Detail }) {
  const { word, note } = p.detail;
  if (!word) return null;
  const { last, by, left } = word;
  const next = left && note?.author.member === by.member ? note.next : "";
  const rest = last.not_done.length > 0 ? last.not_done : next ? [next] : [];
  const who = <Who id={by.member} />;
  const plain = !word.on_word;
  const assumed = last.assumed ?? [];
  const changed = last.changed ?? [];
  if (plain && last.made.length === 0 && assumed.length === 0 && changed.length === 0) return null;
  return (
    <Section title={isHandedIn(p.detail) ? t("The agent says that this is done") : left ? t("Something is left") : word.on_word === "said" && assumed.length > 0 ? t("It rests on a guess") : plain ? t("What came of it") : t("Only its agent says that it is done")}>
      {changed.length > 0 && (
        <div>
          <p className="muted small">{t("An answer behind it was changed since")}</p>
          <ChangedSince all={changed} />
        </div>
      )}
      {left && rest.length > 0 && (
        <ul className="plain">
          {rest.map((r) => (
            <li key={r}>
              <Said text={r} />
            </li>
          ))}
        </ul>
      )}
      {last.said && !(left && rest.length > 0) && <InBrief text={last.said} />}
      {!plain && !last.said && rest.length === 0 && assumed.length === 0 && note?.author.member !== by.member && <p className="muted">{t("It did not say what it did.")}</p>}
      {assumed.length > 0 && (
        <div>
          <p className="muted small">{t("It took this for granted")}</p>
          <ul className="plain">
            {assumed.map((x) => (
              <li key={x}>
                <Said text={x} />
              </li>
            ))}
          </ul>
        </div>
      )}
      {last.made.length > 0 && (
        <ul className="plain">
          {last.made.map((m) => (
            <li key={m}>
              <Reference subject={m} />
            </li>
          ))}
        </ul>
      )}
      <p className="muted small">
        {who} {by.run && <Link to={`/agents/run/${by.run}`}>{t("What it did")}</Link>}
      </p>
    </Section>
  );
}

/** It is in progress, and its agent can do nothing now. Without this, it looks as if somebody worked on it. */
function StandsStill(p: { ticket: string; agent: string }) {
  const agent = useNames()(p.agent);
  const work = useRead("home.agents", { agent: p.agent }).data?.agents[0]?.work.find((w) => w.about === `ticket:${p.ticket}`);
  if (!work?.needs) return null;
  const why = fromServer(work.needs);
  return (
    <p className="stands-still">
      <StatusMark mark="paused" tone="wait">{t("{name} waits", { name: agent })}</StatusMark> {work.asked ? <Link to={`/at/${work.asked}`}>{why}</Link> : why}
    </p>
  );
}

/** Whoever goes on with it reads first what was wrong, and so does everyone who waits on it. */
function Reopen(p: { detail: Detail; agent: { name: string } | undefined }) {
  const { ticket: x, blocks } = p.detail;
  return (
    <FormButton op="tickets.reopen" input={(form) => ({ ticket: x.id, why: String(form.get("why")).trim() || null, same_agent: form.get("same_agent") !== null })}>
      <TextField name="why" label={t("What is wrong or missing")} tell={blocks.length > 0 && plural(blocks.length, { one: "1 ticket comes after this. Agents at work on it are told, and if it is finished, it is marked.", other: "{n} tickets come after this. Agents at work on them are told, and finished ones are marked." })} autoFocus rows={2} />
      {p.agent && <CheckField name="same_agent" label={t("Give it back to {name}", { name: p.agent.name })} defaultChecked />}
    </FormButton>
  );
}

function Actions(p: { detail: Detail; mine: number | undefined; writes: boolean }) {
  const { mine, detail: d } = p;
  const x = d.ticket;
  const moved = useMoved(x);
  const me = useRead("access.me", {}).data?.id;
  const { agents } = useAble("tickets.claim", x.team);
  const stopped = useStopped(d);
  const again = p.writes ? stopped : undefined;
  // These show at once where nothing is known that stands against them.
  const canClaim = me !== undefined && d.ready && (!x.assignee || x.assignee === me);
  const canFinish = d.blocked_by.length + d.waits_on.length + d.pulls.length + x.criteria.length === 0;
  if (isClosed(x.category))
    return (
      <>
        {/* What stands behind it is said on the page. Whoever has looked says so here. */}
        {x.category === "done" && (d.word?.on_word || d.word?.last.assumed?.length || x.shaken) && me !== undefined && !agents.some((a) => a.id === me) && <Act op="tickets.confirm" input={{ ticket: x.id }} label={x.shaken ? t("It still holds") : d.word?.left ? t("That is enough") : d.word?.last.assumed?.length ? t("That is right") : t("It is done")} />}
        <Reopen detail={d} agent={agents.find((a) => a.id === x.assignee)} />
      </>
    );
  if (mine !== undefined && x.category === "in_review") return <Act op="tickets.hand_back" input={{ ticket: x.id, epoch: mine }} primary />;
  if (mine !== undefined && x.category === "in_progress") return <Act op="tickets.finish" input={{ ticket: x.id, epoch: mine }} primary now={canFinish ? moved("done") : undefined} />;
  // Whoever has looked says so. If something is missing, they send it back and say what, or go on with it.
  if (d.given && isHandedIn(d) && me !== undefined && !agents.some((a) => a.id === me)) {
    const { agent } = d.given;
    return (
      <>
        <Act op="tickets.finish" input={{ ticket: x.id }} label={t("Finish")} primary />
        <SendBack ticket={x.id} agent={agent} />
      </>
    );
  }
  if (x.category === "not_started") {
    // An agent that has it already starts by itself. Until then, someone else can still take it.
    const given = isGiven(d);
    const offered = given ? [] : agents.filter((a) => a.id !== me && a.id !== again);
    return (
      <>
        {again && <GiveAgain ticket={x.id} agent={again} />}
        {!(given && !d.ready) && <Act op="tickets.claim" input={{ ticket: x.id }} primary={!again && offered.length === 0 && !given && (!x.assignee || x.assignee === me)} now={canClaim ? moved("in_progress", { holder: me, epoch: COMING }) : undefined} />}
        <GiveTo ticket={x.id} agents={offered} {...(again ? { quiet: true } : {})} />
      </>
    );
  }
  return null;
}
function MoreActions(p: { detail: Detail; mine: number | undefined }) {
  const { ticket: x } = p.detail;
  const flow = useFlow(x.team);
  const moved = useMoved(x);
  const { mine } = p;
  const closed = isClosed(x.category);
  const epoch = mine ?? null;
  if (closed) return null;
  return (
    <>
      <FormButton
        op="tickets.update"
        label={t("Edit")}
        submit={t("Save")}
        icon={<Pencil aria-hidden="true" />}
        editing={`ticket:${x.id}`}
        now={nowIn<"tickets.update", "tickets.get">("tickets.get", changed)}
        input={(form) => ({ ticket: x.id, ...fieldsOf(form, flow, x.fields), clear: cleared(form) })}
      >
        <HearsOfIt detail={p.detail} />
        <TicketFields flow={flow} ticket={x} />
      </FormButton>
      <FormButton
        op="tickets.put_off"
        input={(form) => {
          const day = String(form.get("until"));
          return { ticket: x.id, until: day ? new Date(`${day}T00:00:00`).getTime() : null };
        }}
      >
        <TextField name="until" label={t("Until")} type="date" autoFocus hint={t("It is not ready before this day. Leave it empty to take the date away.")} />
      </FormButton>
      <CancelTicket detail={p.detail} epoch={epoch} />
      {mine === undefined && <GiveInstead detail={p.detail} />}
      {x.hold && x.hold.epoch !== COMING && mine === undefined && (
        <FormButton op="tickets.take_over" input={(form) => ({ ticket: x.id, reason: String(form.get("reason")) })}>
          <TextField name="reason" label={t("Why you are taking it")} tell={t("Whoever holds it now is told, and can no longer change its status.")} required autoFocus rows={2} />
        </FormButton>
      )}
      {mine !== undefined && <Act op="tickets.release" input={{ ticket: x.id, epoch: mine }} now={moved("not_started")} />}
    </>
  );
}

/** What the work is and how far it is, for whoever is about to do it. What it holds up is said beside it. */
export function TicketInShort(p: { id: string }) {
  const d = useRead("tickets.get", { ticket: p.id }).data;
  if (!d) return null;
  const x = d.ticket;
  return (
    <>
      {x.description && <Said text={x.description} />}
      <LatestNote detail={d} mine={undefined} />
      <Criteria ticket={x} pulls={d.pulls} />
      {d.blocks.length > 0 && (
        <Section title={t("Holds up")}>
          <ul className="plain">
            {d.blocks.map((b) => (
              <li key={b.id}>
                <Reference subject={`ticket:${b.id}`} />
              </li>
            ))}
          </ul>
        </Section>
      )}
    </>
  );
}

function MoveAway(p: { ticket: Ticket; epoch: number | undefined }) {
  const others = [...useTeams()].filter(([id]) => id !== p.ticket.team);
  if (others.length === 0) return null;
  return (
    <FormButton op="tickets.move" icon={<ArrowRightLeft aria-hidden="true" />} submit={t("Move")} input={(form) => ({ ticket: p.ticket.id, team: String(form.get("team")), ...(p.epoch === undefined ? {} : { epoch: p.epoch }) })}>
      <SelectField name="team" label={t("Team")} tell={t("Its address, links and history stay. What the other team has no field for is dropped.")} options={others.map(([value, name]) => ({ value, name }))} />
    </FormButton>
  );
}

/** Links that hold nothing up, each under what it says, seen from this ticket. */
const relations: [RelationKind, string, string][] = [
  ["found_while", t("Was found while working on"), t("Found while working on this")],
  ["replaces", t("Replaces"), t("Replaced by")],
  ["duplicates", t("Says the same as"), t("Says the same as")],
  ["related_to", t("Related"), t("Related")],
];
function related(d: Detail): [string, Detail["blocks"]][] {
  const all = new Map<string, Detail["blocks"]>();
  for (const [kind, from, to] of relations) for (const r of d.relations) if (r.kind === kind) all.set(r.outgoing ? from : to, [...(all.get(r.outgoing ? from : to) ?? []), r.ticket]);
  return [...all];
}

export function One() {
  const { id = "" } = useParams();
  const go = useNavigate();
  const [full, setFull] = useState(false);
  const read = useRead("tickets.get", { ticket: id, full });
  const me = useRead("access.me", {});
  const teams = useTeams();
  const places = useAll("access.teams", {});
  const { full: everything } = usePrefs();
  return (
    <Loaded read={read}>
      {(d) => {
        const x = d.ticket;
        // Who holds it is said beside its state already.
        const who = x.hold ? undefined : x.assignee;
        const writes = places.data?.items.some((p) => p.scope === `team:${x.team}` && p.access !== "read");
        const mine = x.hold && x.hold.epoch !== COMING && x.hold.holder === me.data?.id ? x.hold.epoch : undefined;
        const lists: [string, Detail["blocks"]][] = [
          [t("Waits on"), d.blocked_by],
          [t("Holds up"), d.blocks],
          [t("Parts"), d.children],
          ...related(d),
        ];
        return (
          <ObjectPage
            subject={`ticket:${x.id}`}
            title={x.title}
            crumbs={[{ name: t("Tickets"), to: "/tickets" }, { name: teams.get(x.team) ?? x.team, to: `/tickets/${x.team}` }, ...(d.parent ? [{ name: d.parent.title, to: `/tickets/t/${d.parent.id}` }] : [])]}
            status={<State ticket={{ ...x, waiting: x.waiting }} />}
            facts={
              <>
                {who && !isClosed(x.category) && !(x.category === "not_started" && isGiven(d)) && <Who id={who} />}
                {everything && d.ready && <Tag tone="active">{t("Ready to start")}</Tag>}
                {x.temporary_until && (
                  <Tag>
                    <span>{rich("Temporary, gone {when}", { when: <Time at={x.temporary_until} /> })}</span>
                  </Tag>
                )}
                {d.done_without_support && !d.word?.on_word && <Tag tone="wait">{t("Done, but not all of it is supported by evidence")}</Tag>}
              </>
            }
            actions={<Actions detail={d} mine={mine} writes={writes === true} />}
            more={
              <>
                <MoreActions detail={d} mine={mine} />
                {!isClosed(x.category) && <Link className="button" to={`/tickets/t/${x.id}/context`}><BookOpen aria-hidden="true" />{t("What an agent starts with")}</Link>}
                {!isClosed(x.category) && <AddLink ticket={x} />}
                {!isClosed(x.category) && <CopyBranch ticket={x} />}
                {!isClosed(x.category) && <AskForTickets team={x.team} ticket={x} />}
                <Rarely>
                  <MoveAway ticket={x} epoch={mine} />
                  <FormButton
                    op="templates.save_ticket"
                    icon={<CopyPlus aria-hidden="true" />}
                    submit={t("Save")}
                    input={(form) => ({ ticket: x.id, name: String(form.get("name")) })}
                    onDone={(made) => void go(`/tickets/template/${made.id}`)}
                  >
                    <p className="muted">{t("It keeps this ticket, its parts and the links among them, to create again later.")}</p>
                    <TextField name="name" label={t("Name")} required autoFocus maxLength={200} defaultValue={x.title} />
                  </FormButton>
                  <Moderate on={`ticket:${d.ticket.id}`} by={d.ticket.created_by.member} mine={d.ticket.created_by.member === me.data?.id} hidden={d.ticket.hidden} />
                </Rarely>
              </>
            }
            needs={
              x.category === "not_started" && (
                <>
                  <Tried detail={d} canWrite={writes === true} />
                  {writes && !x.hold && !x.assignee && <BeforeGiving ticket={x.id} />}
                  {!d.ready && <WhyNot ticket={x} given={isGiven(d)} />}
                </>
              )
            }
            side={<Details detail={d} mine={mine} />}
          >
            <Order on={`ticket:${d.ticket.id}`} by={d.ticket.created_by.member} mine={d.ticket.created_by.member === me.data?.id} hidden={d.ticket.hidden} />
            <ConflictsOf ticket={x.id} />
            {isClosed(x.category) && <SpotCheck subject={`ticket:${x.id}`} />}
            {d.untrusted && (
              <Notice title={t("This came from outside")}>
                <p>{t("Someone who cannot write here wrote it, or an agent that had read such text. An agent that reads it cannot use secrets, until a person says that the text is fine as it is.")}</p>
                {writes ? <Act op="tickets.accept" input={{ ticket: x.id }} /> : <p>{t("Someone who can write in {team} has to say so.", { team: teams.get(x.team) ?? x.team })}</p>}
              </Notice>
            )}
            {x.category === "triage" && <Suggestions ticket={x.id} team={x.team} labels={x.labels} />}
            {d.compact && (
              <Section
                title={t("Summary")}
                actions={
                  <>
                    <button type="button" className="button" onClick={() => setFull(true)}>
                      {t("Show the original")}
                    </button>
                    <FormButton op="tickets.summarize" label={t("Improve")} submit={t("Save")} input={(form) => ({ ticket: x.id, summary: String(form.get("summary")) })}>
                      <TextField name="summary" label={t("Summary")} hint={t("What someone who finds this ticket later wants to know.")} required autoFocus rows={5} defaultValue={x.summary ?? ""} />
                    </FormButton>
                  </>
                }
              >
                <Said text={x.summary ?? ""} />
              </Section>
            )}
            {x.reason && (
              <Notice title={x.completed_anyway ? t("Completed although something was missing") : isClosed(x.category) ? t("Why") : t("Why someone else has it now")}>
                <Said text={x.reason} />
              </Notice>
            )}
            {!isClosed(x.category) && x.reopened_why && (
              <Notice title={t("Why it came back")}>
                <Said text={x.reopened_why} />
                {d.had_finished && <AskedBefore about={`ticket:${x.id}`} review={x.reopened_why} first={<CorrectForGood about={`ticket:${x.id}`} text={x.reopened_why} />} />}
              </Notice>
            )}
            {d.built_on && (
              <Notice title={t("What it was built on was opened again")}>
                {d.built_on.tickets.map((b) => (
                  <p key={b.id}>
                    <Reference subject={`ticket:${b.id}`} />
                  </p>
                ))}
                {d.built_on.hidden > 0 && <p>{plural(d.built_on.hidden, { one: "1 ticket is somewhere you cannot see.", other: "{n} tickets are somewhere you cannot see." })}</p>}
              </Notice>
            )}
            {x.hold && x.category === "in_progress" && <StandsStill ticket={x.id} agent={x.hold.holder} />}
            <Behind detail={d} />
            {d.reworded && <Reworded ticket={x.id} of={d.reworded} canWrite={writes === true} />}
            {x.description ? <Said text={x.description} /> : !d.compact && x.summary && <p className="muted">{t("No description.")}</p>}
            {x.type === "bug" && <WhatBroughtIt ticket={x} />}
            <Overlapping about={`ticket:${x.id}`} />
            <Criteria ticket={x} pulls={d.pulls} />
            {d.pulls.length > 0 && (
              <Section title={t("Pull requests that close it")}>
                <ul className="plain">
                  {d.pulls.map((pull) => (
                    <li key={pull.id}>
                      {/* An open one says more by itself, such as that someone asked for changes. */}
                      {pull.state === "open" ? (
                        <Reference subject={`pull:${pull.id}`} />
                      ) : (
                        <>
                          <Reference subject={`pull:${pull.id}`} plain /> <Stands state={pull.state} />
                        </>
                      )}
                    </li>
                  ))}
                </ul>
                <Reaches subject={`ticket:${x.id}`} when={d.pulls.some((pull) => pull.state === "merged")} />
              </Section>
            )}
            <WantedBy about={`ticket:${x.id}`} fault={x.type === "bug"} />
            <EvidenceOf subject={`ticket:${x.id}`} />
            {d.from_outside && <Exchange ticket={x} from={d.from_outside} />}
            {mine !== undefined && <ItsBranch detail={d} />}
            <LatestNote detail={d} mine={mine} />
            <CameBefore ticket={x.id} latest={d.note?.seq} />
            <WaitsOutside ticket={x} on={d.waits_on} />
            {lists.map(
              ([title, tickets]) =>
                tickets.length > 0 && (
                  <Section key={title} title={title} folded note={number(tickets.length)}>
                    <TicketRows label={title} tickets={tickets} />
                  </Section>
                ),
            )}
            {d.steps.length > 0 && (
              <Section title={t("What small steps left")} folded note={number(d.steps.length)}>
                <p className="muted small">{t("Agents made temporary tickets for these. Only this is kept of them.")}</p>
                <ul className="plain">
                  {d.steps.map((s) => (
                    <li key={s.ticket}>
                      <bdi>{s.title}</bdi> <Time at={s.removed_at} />
                      {s.outcome && <Said text={s.outcome} />}
                    </li>
                  ))}
                </ul>
              </Section>
            )}
            <History ticket={x.id} />
          </ObjectPage>
        );
      }}
    </Loaded>
  );
}
