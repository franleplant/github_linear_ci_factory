// The page of one ticket.
import { CopyPlus, Link2, Pencil } from "lucide-react";
import { type ReactNode, useRef, useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { type Refused, useAct, useActNow, useRead, useStart } from "../../api/client";
import { type Category, type Happened, type LinkKind, type Ops, type Project, events } from "../../api/ops.gen";
import { list, plural, rich, t } from "../../text";
import { Act, By, EvidenceOf, Facts, FormButton, Loaded, Menu, Notice, ObjectPage, Picker, Reference, RefusalText, Said, Section, Side, StatusMark, Tag, TextField, Through, Time, Who, toast, useCommand, useMembers } from "../../ui";
import { ConflictsOf } from "./Conflicts";
import { promiseFacts } from "./Flagged";
import { Exchange } from "./Outside";
import { AskForTickets } from "./Proposals";
import { Suggestions } from "./Triage";
import { TicketFields, cleared, fieldsOf } from "./fields";
import { State, TicketRows, categories, cycleName, dayName, isClosed, priorities, useFlow } from "./state";
import type { Detail, Ticket } from "./types";

const kinds: [LinkKind, string][] = [
  ["blocked_by", t("Waits on")],
  ["child_of", t("Is a part of")],
  ["related_to", t("Is related to")],
  ["replaces", t("Replaces")],
  ["found_while", t("Was found while working on")],
];

/** Says what holds the ticket up, down to the work at the bottom of it (TKT-10). */
function WhyNot(p: { ticket: Ticket }) {
  const why = useRead("tickets.why", { ticket: p.ticket.id }).data;
  if (!why || why.ready || why.reasons.length === 0) return null;
  return (
    <Section title={t("Why it is not ready")}>
      <ul className="reasons">
        {why.reasons.map((r) => (
          <li key={r}>{r}</li>
        ))}
      </ul>
      {why.roots.length > 0 && (
        <p className="roots">
          <span className="muted">{t("Start here:")}</span>
          {why.roots.map((r) => (
            <Reference key={r.id} subject={`${r.kind === "pull_request" ? "pull" : r.kind}:${r.id}`} />
          ))}
        </p>
      )}
      {why.hidden > 0 && <p className="muted small">{plural(why.hidden, { one: "One more is in a place you cannot see.", other: "{n} more are in places you cannot see." })}</p>}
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
      return <StatusMark mark="half">{t("Open for review")}</StatusMark>;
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
  const open = !["done", "cancelled", "duplicate"].includes(p.ticket.category);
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
  const { note, ticket } = p.detail;
  const parts: [string, string | undefined][] = [
    [t("Done so far"), note?.progress],
    [t("Learned"), note?.findings],
    [t("Next"), note?.next],
  ];
  const mine = p.mine;
  if (!note && mine === undefined) return null;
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
    <Section title={t("History")}>
      <ol className="history">
        {[undefined, ...before].map((b, i) => (
          <Moments key={b ?? "now"} ticket={p.ticket} before={b} {...(i === before.length ? { onMore: (next: number) => setBefore([...before, next]) } : {})} />
        ))}
      </ol>
    </Section>
  );
}
const PAGE = 50;

type Data = Record<string, string | number | boolean | string[] | null | undefined>;
/** What happened, for the page of the ticket it happened to. `undefined` where another line already says it. */
function sentence(h: Happened, ticket: string): ReactNode | undefined {
  const d = h.event.data as Data;
  const by = h.actor.route === "system" ? null : <By of={h.actor} />;
  const other = d.other && (d.ticket === ticket ? d.other : d.ticket);
  const link = other ? <Reference subject={`${d.kind === "pull_request" ? "pull" : d.kind === "run" || d.kind === "decision" ? d.kind : "ticket"}:${other}`} plain /> : null;
  switch (h.event.kind) {
    case "ticket.created":
      return rich("{who} added it", { who: by });
    case "ticket.changed":
      return rich("{who} edited the {fields}", { who: by, fields: list((d.fields as string[]).map((f) => fieldNames[f] ?? f)) });
    case "ticket.assigned":
      return d.member ? rich("{who} assigned it to {member}", { who: by, member: <Who id={String(d.member)} /> }) : rich("{who} assigned it to nobody", { who: by });
    case "ticket.moved": {
      // These causes have an event of their own, which says more.
      const told = ["claimed", "hold_ended", "taken_over", "reopened"];
      if (told.includes(String(d.cause))) return undefined;
      const to = categories[d.to as Category].name;
      return by ? rich("{who} moved it to {status}", { who: by, status: to }) : t("It moved to {status} by itself", { status: to });
    }
    case "ticket.closed":
      return undefined;
    case "ticket.claimed":
      return rich("{who} claimed it", { who: h.actor.member === d.holder ? by : <Who id={String(d.holder)} /> });
    case "ticket.taken_over":
      return rich("{who} took it over from {holder}", { who: by, holder: <Who id={String(d.from)} /> });
    case "ticket.released":
      return rich("{who} gave it back", { who: by });
    case "ticket.hold_expired":
      return rich("The hold of {who} ran out", { who: <Who id={String(d.holder)} /> });
    case "ticket.noted":
      return rich("{who} wrote a note", { who: by });
    case "ticket.reopened":
      return by ? rich("{who} opened it again", { who: by }) : t("It was opened again by itself");
    case "ticket.linked":
      return rich("{who} linked it with {other}", { who: by, other: link });
    case "ticket.unlinked":
      return rich("{who} removed the link with {other}", { who: by, other: link });
    case "ticket.ready":
      return t("What it waited on has finished");
    default:
      return t(events[h.event.kind] ?? h.event.kind);
  }
}
const fieldNames: Record<string, string> = {
  title: t("title"),
  description: t("description"),
  priority: t("priority"),
  type: t("type"),
  labels: t("labels"),
  criteria: t("acceptance criteria"),
  proof: t("evidence it needs"),
  due: t("due date"),
  start: t("start date"),
  estimate: t("estimate"),
  assignee: t("assignee"),
};

function Moments(p: { ticket: string; before: number | undefined; onMore?: (next: number) => void }) {
  const items = useRead("tickets.history", { ticket: p.ticket, ...(p.before ? { before: p.before } : {}) }).data ?? [];
  const last = items.at(-1);
  return (
    <>
      {items.map((h, i) => {
        const said = sentence(h, p.ticket);
        return (
          said !== undefined && (
            <li key={`${h.seq}:${i}`}>
              <span className="happened">{said}</span>
              <Through route={h.actor.route} askedBy={h.actor.asked_by} />
              <Time at={h.at} />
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

function AddLink(p: { ticket: Ticket }) {
  const [kind, setKind] = useState<LinkKind>("blocked_by");
  const link = useAct("tickets.link");
  const open = useRead("tickets.list", { team: p.ticket.team, limit: 500 });
  const others = open.data?.items.filter((x) => x.id !== p.ticket.id) ?? [];
  const here = useRef<HTMLDivElement>(null);
  useCommand({ id: "add-link", name: t("Add a link"), keys: "l", icon: <Link2 aria-hidden="true" />, run: () => here.current?.querySelector("select")?.focus() });
  return (
    <div className="add-link" ref={here}>
      <label className="field">
        <span className="label">{t("Link")}</span>
        <select value={kind} onChange={(e) => setKind(e.target.value as LinkKind)}>
          {kinds.map(([value, name]) => (
            <option key={value} value={value}>
              {name}
            </option>
          ))}
        </select>
      </label>
      <Picker
        label={t("Other ticket")}
        busy={link.isPending}
        options={others.map((x) => ({ value: x.id, name: x.title, note: x.id }))}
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

/** What can be set at once, without opening a form. */
function Details(p: { detail: Detail; mine: number | undefined }) {
  const x = p.detail.ticket;
  const flow = useFlow(x.team);
  const members = useMembers();
  // Both show at once. If one is refused, it is taken back and the reason is given.
  const update = useActNow("tickets.update", "tickets.get", (d, input) => {
    if (d.ticket.id !== input.ticket) return d;
    const { ticket: _, clear = [], ...set } = input;
    return { ...d, ticket: { ...d.ticket, ...set, ...Object.fromEntries(clear.map((name) => [name, null])) } as Ticket };
  });
  const move = useActNow("tickets.set_status", "tickets.get", (d, input) => {
    const to = flow?.statuses.find((s) => s.id === input.status);
    return to && d.ticket.id === input.ticket ? { ...d, ticket: { ...d.ticket, status: to.id, category: to.category } } : d;
  });
  const [error, setError] = useState<Refused | null>(null);
  const act = { onError: setError, onSuccess: () => setError(null) };
  const projects = useRead("projects.list", { team: x.team }).data?.items.map((s) => s.project) ?? [];
  const cycles = (useRead("cycles.list", { team: x.team }, Boolean(flow?.cycles)).data ?? []).filter((c) => !c.ended).toReversed();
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
                  ...[...members.values()].filter((m) => m.active).map((m) => ({ name: m.name, chosen: m.id === x.assignee, run: () => update.mutate({ ticket: x.id, assignee: m.id }, act) })),
                ]}
              />
            ),
          ],
          ...planFacts(x, projects, cycles, (input) => update.mutate({ ticket: x.id, ...input }, act)),
          ...promiseFacts(p.detail.promises),
          [t("Type"), type ? t(type.name) : flow ? <bdi key="type">{x.type}</bdi> : ""],
          ...(x.labels.length ? [[t("Labels"), <span key="labels" className="ticket-meta">{x.labels.map((l) => <Tag key={l}><bdi>{l}</bdi></Tag>)}</span>] as [string, ReactNode]] : []),
          ...(x.due ? [[t("Due"), dayName(x.due)] as [string, ReactNode]] : []),
          ...(x.estimate != null ? [[t("Estimate"), String(x.estimate)] as [string, ReactNode]] : []),
          ...(x.hold?.until ? [[t("Held until"), <Time key="until" at={x.hold.until} style="clock" />] as [string, ReactNode]] : []),
          ...(x.put_off ? [[t("Put off until"), <Time key="off" at={x.put_off} />] as [string, ReactNode]] : []),
          [t("Added by"), x.created_by.member ? <By key="who" of={x.created_by} /> : t("Someone outside")],
          [t("Added"), <Time key="when" at={x.created_at} />],
        ]}
      />
      <RefusalText error={error} />
    </Side>
  );
}

function Actions(p: { detail: Detail; mine: number | undefined }) {
  const { ticket: x } = p.detail;
  const flow = useFlow(x.team);
  const start = useStart();
  const { mine } = p;
  const closed = isClosed(x.category);
  const epoch = mine ?? null;
  if (closed) return <Act op="tickets.reopen" input={{ ticket: x.id }} />;
  return (
    <>
      <FormButton
        op="tickets.update"
        label={t("Edit")}
        submit={t("Save")}
        icon={<Pencil aria-hidden="true" />}
        editing={`ticket:${x.id}`}
        input={(form) => ({ ticket: x.id, ...fieldsOf(form), clear: cleared(form) })}
      >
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
      <FormButton
        op="tickets.cancel"
        label={t("Cancel ticket")}
        input={(form) => ({ ticket: x.id, epoch, reason: String(form.get("reason")) })}
        onDone={() =>
          toast({
            text: t("Ticket cancelled"),
            undo: () => void start("tickets.reopen", { ticket: x.id }).catch((e: Refused) => toast({ text: e.refusal.message, problem: true })),
          })
        }
      >
        <TextField name="reason" label={t("Why it is not needed")} required autoFocus rows={2} />
      </FormButton>
      {x.hold && mine === undefined && (
        <FormButton op="tickets.take_over" input={(form) => ({ ticket: x.id, reason: String(form.get("reason")) })}>
          <TextField name="reason" label={t("Why you are taking it")} hint={t("Whoever holds it now is told, and can no longer change its status.")} required autoFocus rows={2} />
        </FormButton>
      )}
      {mine !== undefined && <Act op="tickets.release" input={{ ticket: x.id, epoch: mine }} />}
      {mine !== undefined && x.category === "in_review" && <Act op="tickets.hand_back" input={{ ticket: x.id, epoch: mine }} primary />}
      {mine !== undefined && x.category === "in_progress" && <Act op="tickets.finish" input={{ ticket: x.id, epoch: mine }} primary />}
      {x.category === "not_started" && <Act op="tickets.claim" input={{ ticket: x.id }} primary />}
    </>
  );
}

export function One() {
  const { id = "" } = useParams();
  const go = useNavigate();
  const [full, setFull] = useState(false);
  const read = useRead("tickets.get", { ticket: id, full });
  const me = useRead("access.me", {});
  return (
    <Loaded read={read}>
      {(d) => {
        const x = d.ticket;
        const mine = x.hold && x.hold.holder === me.data?.id ? x.hold.epoch : undefined;
        const lists: [string, Detail["blocks"]][] = [
          [t("Waits on"), d.blocked_by],
          [t("Holds up"), d.blocks],
          [t("Parts"), d.children],
          [t("Related"), d.relations.map((r) => r.ticket)],
        ];
        return (
          <ObjectPage
            subject={`ticket:${x.id}`}
            title={x.title}
            crumbs={[{ name: t("Tickets"), to: "/tickets" }, ...(d.parent ? [{ name: d.parent.title, to: `/tickets/t/${d.parent.id}` }] : [])]}
            status={<State ticket={{ ...x, waiting: x.waiting }} />}
            facts={
              <>
                {d.ready && <Tag tone="active">{t("Ready to start")}</Tag>}
                {d.done_without_support && <Tag tone="wait">{t("Done, but not all of it is supported by evidence")}</Tag>}
              </>
            }
            actions={<Actions detail={d} mine={mine} />}
            side={
              <>
                <Details detail={d} mine={mine} />
                {!isClosed(x.category) && (
                  <Side title={t("Add a link")}>
                    <AddLink ticket={x} />
                  </Side>
                )}
                <Side title={t("More")}>
                  <div className="stacked">
                    {!isClosed(x.category) && <Link to={`/tickets/t/${x.id}/context`}>{t("What an agent starts with")}</Link>}
                    {!isClosed(x.category) && <AskForTickets team={x.team} ticket={x} />}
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
                  </div>
                </Side>
              </>
            }
          >
            <ConflictsOf ticket={x.id} />
            {d.untrusted && (
              <Notice title={t("This came from outside")}>
                <p>{t("Someone who cannot write here wrote it, or an agent that had read such text. An agent that reads it cannot use secrets, until a person says that the text is fine as it is.")}</p>
                <Act op="tickets.accept" input={{ ticket: x.id }} />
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
              <Notice title={x.completed_anyway ? t("Completed although something was missing") : t("Why")}>
                <Said text={x.reason} />
              </Notice>
            )}
            {x.description ? <Said text={x.description} /> : !d.compact && <p className="muted">{t("No description.")}</p>}
            {x.category === "not_started" && !d.ready && <WhyNot ticket={x} />}
            <Criteria ticket={x} pulls={d.pulls} />
            <EvidenceOf subject={`ticket:${x.id}`} />
            {d.from_outside && <Exchange ticket={x} from={d.from_outside} />}
            <LatestNote detail={d} mine={mine} />
            {d.pulls.length > 0 && (
              <Section title={t("Pull requests that close it")}>
                <ul className="plain">
                  {d.pulls.map((pull) => (
                    <li key={pull.id}>
                      <Reference subject={`pull:${pull.id}`} /> <Stands state={pull.state} />
                    </li>
                  ))}
                </ul>
              </Section>
            )}
            {lists.map(
              ([title, tickets]) =>
                tickets.length > 0 && (
                  <Section key={title} title={title}>
                    <TicketRows label={title} tickets={tickets} />
                  </Section>
                ),
            )}
            <History ticket={x.id} />
          </ObjectPage>
        );
      }}
    </Loaded>
  );
}
