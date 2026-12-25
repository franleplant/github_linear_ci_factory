// Tickets as a list, a board, a timeline or a graph, filtered, grouped and sorted, and the views
// someone saved (PLAN-2). What is shown is in the address, so it can be sent to someone.
import { ArrowDownUp, Group, ListChecks, Pin, PinOff, Save, SlidersHorizontal, Trash2 } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { Link, Navigate, useLocation, useNavigate, useParams, useSearchParams } from "react-router";
import { type Refused, call, useAll, useRead, useStart } from "../../api/client";
import type { Brief, GroupBy, Layout, Look, Ops, SortBy } from "../../api/ops.gen";
import { inOrder, number, plural, t } from "../../text";
import { Act, CheckField, FormButton, Loaded, Menu, Notice, Reference, Section, SelectField, StatusMark, TextField, Timeline, Who, toast, useMembers, useNames } from "../../ui";
import { Graph } from "./Graph";
import { Selecting } from "./Select";
import { Meta, State, TicketRows, categories, cycleName, hasMeta, priorities, useFlow, useMe, usualFields } from "./state";
import type { Flow } from "./types";

const layouts: [Layout, string][] = [
  ["list", t("List")],
  ["board", t("Board")],
  ["timeline", t("Timeline")],
  ["graph", t("Graph")],
];
const groupings: [string, string][] = [
  ["", t("Nothing")],
  ["status", t("Status")],
  ["assignee", t("Assignee")],
  ["priority", t("Priority")],
  ["type", t("Type")],
  ["label", t("Label")],
  ["project", t("Project")],
  ["cycle", t("Cycle")],
  ["parent", t("Parent")],
];
const sorts: [SortBy, string][] = [
  ["priority", t("Priority")],
  ["created", t("Added")],
  ["updated", t("Changed")],
  ["due", t("Due")],
  ["estimate", t("Estimate")],
  ["wanted", t("Customers who want it")],
  ["title", t("Title")],
];

/** The address of a way of looking, and back. */
export function paramsOf(look: Look): URLSearchParams {
  const q = new URLSearchParams();
  const put = (name: string, value: string | number | null | undefined) => value != null && value !== "" && q.set(name, String(value));
  const f = look.filter ?? {};
  if (look.layout && look.layout !== "list") put("show", look.layout);
  put("group", typeof look.group === "object" && look.group ? `field:${look.group.field}` : look.group);
  if (look.sort !== "priority") put("sort", look.sort);
  if (look.reverse) put("reverse", "yes");
  put("closed", look.closed_days || "");
  put("text", f.text);
  put("assignee", f.unassigned ? "nobody" : f.assignee);
  put("type", f.types?.[0]);
  put("label", f.labels?.[0]);
  put("priority", f.priority);
  put("project", f.project);
  put("cycle", f.cycle);
  if (f.ready) put("only", "ready");
  if (f.waiting) put("only", "waiting");
  put("fields", look.fields?.join(","));
  return q;
}
export function lookOf(q: URLSearchParams, team: string): Look {
  const get = (name: string): string => q.get(name) ?? "";
  const one = (name: string): string | null => q.get(name) || null;
  const many = (name: string): string[] => (get(name) ? [get(name)] : []);
  const who = get("assignee");
  const group = get("group");
  const layout = (get("show") || "list") as Layout;
  return {
    teams: [team],
    layout,
    group: group.startsWith("field:") ? { field: group.slice(6) } : ((group || (layout === "board" ? "status" : null)) as GroupBy | null),
    sort: (get("sort") || "priority") as SortBy,
    reverse: get("reverse") === "yes",
    closed_days: Number(get("closed")) || 0,
    fields: get("fields").split(",").filter(Boolean),
    filter: {
      text: get("text"),
      assignee: who === "nobody" ? null : who || null,
      unassigned: who === "nobody",
      types: many("type"),
      labels: many("label"),
      priority: get("priority") ? Number(get("priority")) : null,
      project: one("project"),
      cycle: one("cycle"),
      ready: get("only") === "ready",
      waiting: get("only") === "waiting",
    },
  };
}

/** What a group has in common, in words. */
export function GroupName(p: { by: GroupBy | null | undefined; value: string | null | undefined; flow: Flow | undefined }) {
  const { by, value, flow } = p;
  if (value == null) {
    const none: Record<string, string> = { assignee: t("Nobody"), label: t("No label"), project: t("No project"), cycle: t("No cycle"), parent: t("Not a part of anything") };
    return <>{typeof by === "string" ? (none[by] ?? t("None")) : t("None")}</>;
  }
  if (by === "status") {
    const s = flow?.statuses.find((x) => x.id === value);
    const look = s && categories[s.category];
    return look ? (
      <StatusMark mark={look.mark} {...(look.tone ? { tone: look.tone } : {})}>
        {t(s.name)}
      </StatusMark>
    ) : (
      <bdi>{value}</bdi>
    );
  }
  if (by === "assignee") return <Who id={value} />;
  if (by === "priority") return <>{priorities[Number(value)]}</>;
  if (by === "type") {
    const type = flow?.types.find((x) => x.id === value);
    return type ? <>{t(type.name)}</> : <bdi>{value}</bdi>;
  }
  if (by === "project") return <Reference subject={`project:${value}`} plain />;
  if (by === "cycle") return <>{cycleName(value)}</>;
  if (by === "parent") return <Reference subject={`ticket:${value}`} plain />;
  return <bdi>{value}</bdi>;
}

type Shown = Ops["views.show"]["output"]["groups"];
/** Moves a ticket to another column by changing what the columns stand for. */
function moveTo(by: GroupBy, x: Brief, to: string | null): { [O in "tickets.set_status" | "tickets.update"]: { op: O; input: Ops[O]["input"] } }["tickets.set_status" | "tickets.update"] | undefined {
  if (by === "status") return to === null ? undefined : { op: "tickets.set_status", input: { ticket: x.id, status: to } };
  const set = (name: string, value: string | number | null) => ({ op: "tickets.update" as const, input: value === null ? { ticket: x.id, clear: [name] } : { ticket: x.id, [name]: value } });
  if (by === "priority") return to === null ? undefined : set("priority", Number(to));
  if (by === "assignee" || by === "project" || by === "cycle") return set(by, to);
  if (by === "type") return to === null ? undefined : set("type", to);
  return undefined;
}

/** Columns between which tickets are dragged, or moved with the menu on each. */
function Board(p: { groups: Shown; by: GroupBy; flow: Flow | undefined; fields: string[] }) {
  const start = useStart();
  const me = useMe();
  // Where tickets were just put. They are shown there at once, and go back if it is refused.
  const [moved, setMoved] = useState<Map<string, string | null>>(new Map());
  const [over, setOver] = useState<string | null>();
  const forget = (id: string) => setMoved((m) => new Map([...m].filter(([k]) => k !== id)));
  // What the server says now counts more than what was expected of it.
  useEffect(() => setMoved((m) => new Map([...m].filter(([id, to]) => !p.groups.some((g) => (g.key ?? null) === to && g.tickets.some((x) => x.id === id))))), [p.groups]);

  const all = new Map(p.groups.flatMap((g) => g.tickets.map((x) => [x.id, x] as const)));
  const columns = p.groups.map((g) => {
    const key = g.key ?? null;
    const stay = g.tickets.filter((x) => !moved.has(x.id) || moved.get(x.id) === key);
    const come = [...moved].flatMap(([id, to]) => (to === key && !stay.some((x) => x.id === id) ? (all.get(id) ?? []) : []));
    return { key, tickets: [...come, ...stay], count: g.count - (g.tickets.length - stay.length) + come.length, estimate: g.estimate };
  });
  const can = moveTo(p.by, { id: "" } as Brief, "0") !== undefined;
  const put = async (id: string, to: string | null) => {
    const x = all.get(id);
    const act = x && moveTo(p.by, x, to);
    if (!x || !act || columns.find((c) => c.tickets.some((y) => y.id === id))?.key === to) return;
    setMoved((m) => new Map(m).set(id, to));
    try {
      if (act.op === "tickets.update") await start(act.op, act.input);
      else {
        // Whoever holds it quotes the epoch of their hold.
        const hold = x.holder === me ? (await call("tickets.get", { ticket: id })).ticket.hold : null;
        await start(act.op, { ...act.input, epoch: hold?.epoch || null });
      }
    } catch (e) {
      forget(id);
      toast({ text: t("{title} was put back. {why}", { title: x.title, why: (e as Refused).refusal.message }), problem: true });
    }
  };
  const nameOf = (key: string | null): string => {
    if (p.by === "status") return t(p.flow?.statuses.find((s) => s.id === key)?.name ?? "") || (key ?? "");
    if (p.by === "priority") return priorities[Number(key)] ?? "";
    return key ?? t("None");
  };
  const name = useNames();
  const words = (key: string | null): string => (p.by === "assignee" ? (key ? name(key) : t("Nobody")) : nameOf(key));
  return (
    <section className="board" aria-label={t("Board")} tabIndex={0}>
      {columns.map((c) => (
        <section
          key={c.key ?? ""}
          className="column"
          data-over={over === (c.key ?? "") || undefined}
          onDragOver={(e) => {
            if (!can) return;
            e.preventDefault();
            setOver(c.key ?? "");
          }}
          onDragLeave={(e) => !e.currentTarget.contains(e.relatedTarget as Node | null) && setOver(undefined)}
          onDrop={(e) => {
            e.preventDefault();
            setOver(undefined);
            void put(e.dataTransfer.getData("text/ticket"), c.key);
          }}
        >
          <header>
            <h2>
              <GroupName by={p.by} value={c.key} flow={p.flow} />
            </h2>
            <span className="muted small tabular">
              {number(c.count)}
              {c.estimate > 0 && ` · ${t("{n} estimated", { n: c.estimate })}`}
            </span>
          </header>
          <ul>
            {c.tickets.map((x) => (
              <li key={x.id} className="card" draggable={can} onDragStart={(e) => e.dataTransfer.setData("text/ticket", x.id)}>
                <div className="card-top">
                  <Link to={`/tickets/t/${x.id}`} dir="auto" draggable={false}>
                    {x.title}
                  </Link>
                  {can && (
                    <Menu
                      label={t("Move {title}", { title: x.title })}
                      choices={columns.map((to) => ({ name: words(to.key), chosen: to.key === c.key, run: () => void put(x.id, to.key) }))}
                    />
                  )}
                </div>
                {hasMeta(x, p.fields) && <Meta ticket={x} fields={p.fields} />}
                <div className="card-end">
                  <span className="mono muted">{x.id}</span>
                  {p.by === "status" ? x.holder || x.assignee ? <Who id={x.holder ?? x.assignee ?? ""} /> : null : <State ticket={x} />}
                </div>
              </li>
            ))}
            {c.count > c.tickets.length && <li className="muted small">{t("{n} more. Narrow it down to see them.", { n: c.count - c.tickets.length })}</li>}
          </ul>
        </section>
      ))}
    </section>
  );
}

const nothing = (
  <Notice title={t("Nothing fits")}>
    <p>{t("No ticket is like this. Take a filter away, or include closed tickets.")}</p>
  </Notice>
);

function Tickets(p: { look: Look; flow: Flow | undefined }) {
  const { look, flow } = p;
  const fields = look.fields?.length ? look.fields : usualFields;
  const read = useRead("views.show", { look, limit: 200 });
  return (
    <Loaded read={read}>
      {(r) => {
        const cut = r.cut && <p className="muted">{t("There is more than can be shown at once. Narrow it down to see everything that fits.")}</p>;
        if (look.layout === "board" && look.group)
          return (
            <>
              <Board groups={r.groups} by={look.group} flow={flow} fields={fields} />
              {cut}
            </>
          );
        if (r.groups.every((g) => g.tickets.length === 0)) return nothing;
        const groups = r.groups.filter((g) => g.tickets.length > 0);
        if (look.layout === "timeline") {
          const dated = (x: Brief): boolean => Boolean(x.start || x.due);
          const undated = groups.flatMap((g) => g.tickets.filter((x) => !dated(x)));
          return (
            <>
              {groups.some((g) => g.tickets.some(dated)) ? (
                <Timeline
                  label={t("Tickets by date")}
                  groups={groups
                    .filter((g) => g.tickets.some(dated))
                    .map((g) => ({
                      key: g.key ?? "",
                      ...(look.group ? { name: <GroupName by={look.group} value={g.key} flow={flow} /> } : {}),
                      spans: g.tickets.filter(dated).map((x) => ({
                        id: x.id,
                        title: x.title,
                        to: `/tickets/t/${x.id}`,
                        start: x.start,
                        end: x.due,
                        note: <State ticket={x} />,
                        ...(x.criteria ? { done: (100 * x.supported) / x.criteria } : {}),
                      })),
                    }))}
                />
              ) : (
                <Notice title={t("No dates yet")}>
                  <p>{t("A ticket is on the timeline once it has a start or a due date.")}</p>
                </Notice>
              )}
              {undated.length > 0 && (
                <Section title={t("Without dates")}>
                  <TicketRows label={t("Tickets without dates")} tickets={[...new Map(undated.map((x) => [x.id, x])).values()]} />
                </Section>
              )}
              {cut}
            </>
          );
        }
        return (
          <Selecting team={look.teams?.[0] ?? ""} tickets={[...new Map(groups.flatMap((g) => g.tickets.map((x) => [x.id, x] as const))).values()]}>
            {groups.map((g) =>
              look.group ? (
                <section key={g.key ?? ""} className="grouped">
                  <header>
                    <h2>
                      <GroupName by={look.group} value={g.key} flow={flow} />
                    </h2>
                    <span className="muted small tabular">{plural(g.count, { one: "{n} ticket", other: "{n} tickets" })}</span>
                  </header>
                  <TicketRows label={t("Tickets")} tickets={g.tickets} fields={fields} plain={look.group === "status"} />
                </section>
              ) : (
                <TicketRows key="all" label={t("Tickets")} tickets={g.tickets} fields={fields} />
              ),
            )}
            {cut}
          </Selecting>
        );
      }}
    </Loaded>
  );
}
function Waits(p: { look: Look }) {
  const read = useRead("views.graph", { look: p.look });
  return (
    <Loaded read={read}>
      {(g) =>
        g.nodes.length ? (
          <>
            <div>
              <FormButton op="tickets.link" label={t("Let one wait on another")} input={(form) => ({ ticket: String(form.get("ticket")), kind: "blocked_by", other: String(form.get("other")) })}>
                <SelectField name="ticket" label={t("This ticket")} options={g.nodes.map((n) => ({ value: n.ticket.id, name: n.ticket.title }))} />
                <SelectField name="other" label={t("Waits on")} options={g.nodes.map((n) => ({ value: n.ticket.id, name: n.ticket.title }))} />
              </FormButton>
            </div>
            <Graph graph={g} />
          </>
        ) : (
          nothing
        )
      }
    </Loaded>
  );
}

/** Which facts are shown beside each title. */
function ChooseFields(p: { shown: string[]; flow: Flow | undefined; set: (fields: string[]) => void }) {
  const all: [string, string][] = [
    ["priority", t("Priority")],
    ["labels", t("Labels")],
    ["criteria", t("Acceptance criteria")],
    ["rolled_over", t("Rolled over")],
    ["due", t("Due")],
    ["assignee", t("Assignee")],
    ["estimate", t("Estimate")],
    ["wanted", t("Customers who want it")],
    ["project", t("Project")],
    ["cycle", t("Cycle")],
    ...(p.flow?.fields ?? []).map((f): [string, string] => [f.id, f.name]),
  ];
  return (
    <Menu
      label={t("Facts to show")}
      button={
        <>
          <ListChecks aria-hidden="true" />
          {t("Facts")}
        </>
      }
      choices={all.map(([id, name]) => ({ name, chosen: p.shown.includes(id), run: () => p.set(all.map(([x]) => x).filter((x) => (x === id ? !p.shown.includes(x) : p.shown.includes(x)))) }))}
    />
  );
}

/** One thing to narrow by. It says what it is set to, and applies at once. */
function Narrow(p: { label: string; value: string; options: [string, string][]; onChange: (value: string) => void }) {
  return (
    <label className="field narrow">
      <span className="label">{p.label}</span>
      <select value={p.value} onChange={(e) => p.onChange(e.target.value)}>
        {p.options.map(([value, name]) => (
          <option key={value} value={value}>
            {name}
          </option>
        ))}
      </select>
    </label>
  );
}

function Filters(p: { team: string; /** Someone just asked for them, and goes on typing. */ asked: boolean; q: URLSearchParams; set: (name: string, value: string) => void; flow: Flow | undefined }) {
  const members = useMembers();
  const name = useNames();
  const projects = useAll("projects.list", { team: p.team }).data?.items ?? [];
  const used = useRead("views.show", { look: { teams: [p.team], group: "label" }, limit: 1 }).data?.groups.flatMap((g) => g.key ?? []) ?? [];
  const get = (name: string): string => p.q.get(name) ?? "";
  // One that only closed tickets have can still be in the address.
  const labels = [...new Set([...used, ...(get("label") ? [get("label")] : [])])].sort(inOrder);
  const field = (name: string, label: string, options: [string, string][]) => <Narrow label={label} value={get(name)} options={options} onChange={(v) => p.set(name, v)} />;
  return (
    <div className="narrow-by">
      <label className="field narrow">
        <span className="label">{t("Words")}</span>
        <input
          type="search"
          dir="auto"
          autoFocus={p.asked}
          defaultValue={get("text")}
          onKeyDown={(e) => e.key === "Enter" && p.set("text", e.currentTarget.value)}
          onBlur={(e) => e.currentTarget.value !== get("text") && p.set("text", e.currentTarget.value)}
        />
      </label>
      {field("assignee", t("Assignee"), [["", t("Anyone")], ["me", t("Me")], ["nobody", t("Nobody")], ...[...members.values()].filter((m) => m.active).map((m): [string, string] => [m.id, name(m.id)])])}
      {field("type", t("Type"), [["", t("Any")], ...(p.flow?.types ?? []).map((x): [string, string] => [x.id, t(x.name)])])}
      {field("priority", t("Priority"), [["", t("Any")], ["0", t("Urgent")], ["1", t("High or more")], ["2", t("Normal or more")], ["3", t("Low or more")]])}
      {labels.length > 0 && field("label", t("Label"), [["", t("Any")], ...labels.map((x): [string, string] => [x, x])])}
      {projects.length > 0 && field("project", t("Project"), [["", t("Any")], ...projects.map((x): [string, string] => [x.project.id, x.project.name])])}
      {p.flow?.cycles && field("cycle", t("Cycle"), [["", t("Any")], ["current", t("The current one")]])}
      {field("only", t("Where they stand"), [["", t("Any")], ["ready", t("Ready")], ["waiting", t("Waiting")]])}
      {field("closed", t("Closed ones"), [["", t("Leave out")], ["7", t("Of the past week")], ["30", t("Of the past month")], ["365", t("Of the past year")]])}
    </div>
  );
}

const narrowing = ["text", "assignee", "type", "label", "priority", "project", "cycle", "only", "closed"];

/** The page of views: what to look at, how, and what was saved. */
export function Looking(p: { team: string }) {
  const { team } = p;
  const [q, setQ] = useSearchParams();
  const asked = (useLocation().state as { filter?: boolean } | null)?.filter ?? false;
  const [open, setOpen] = useState(asked);
  const flow = useFlow(team);
  const views = useRead("views.list", { team }).data ?? [];
  const look = lookOf(q, team);
  const here = views.find((v) => v.id === q.get("view"));
  const set = (name: string, value: string) =>
    setQ((old) => {
      const next = new URLSearchParams(old);
      if (value) next.set(name, value);
      else next.delete(name);
      return next;
    });
  const narrowed = narrowing.filter((n) => q.get(n)).length;
  const go = useNavigate();
  const changed = here !== undefined && paramsOf(here.look).toString() !== paramsOf(look).toString();
  const save = (view: string | null): ReactNode => (
    <FormButton
      op="views.save"
      label={view ? t("Save changes") : t("Save view")}
      icon={<Save aria-hidden="true" />}
      submit={t("Save")}
      input={(form) => ({ view, name: String(form.get("name")), share_with: form.get("share") ? team : null, look })}
      onDone={(v) => set("view", v.id)}
    >
      <TextField name="name" label={t("Name")} required autoFocus maxLength={100} defaultValue={view ? (here?.name ?? "") : ""} />
      <CheckField name="share" label={t("Everyone in the team can use it")} defaultChecked={view ? here?.place.startsWith("team:") ?? false : false} />
    </FormButton>
  );
  return (
    <>
      {views.length > 0 && (
        <nav className="saved-views" aria-label={t("Saved views")}>
          {views.map((v) => (
            <Link key={v.id} className="button" to={`/tickets/${team}/views?${new URLSearchParams([...paramsOf(v.look), ["view", v.id]])}`} aria-current={v.id === here?.id ? "page" : undefined}>
              {v.pinned && <Pin aria-label={t("Pinned")} />}
              <bdi>{v.name}</bdi>
            </Link>
          ))}
        </nav>
      )}
      <div className="look-bar">
        <div className="segments" role="group" aria-label={t("Show as")}>
          {layouts.map(([layout, name]) => (
            <button key={layout} type="button" aria-pressed={look.layout === layout} onClick={() => set("show", layout === "list" ? "" : layout)}>
              {name}
            </button>
          ))}
        </div>
        <button type="button" className="button" aria-expanded={open} onClick={() => setOpen(!open)}>
          <SlidersHorizontal aria-hidden="true" />
          {t("Filter")} {narrowed > 0 && <span className="count">{number(narrowed)}</span>}
        </button>
        {look.layout !== "graph" && (
          <>
            <Menu
              label={t("Group by")}
              button={
                <>
                  <Group aria-hidden="true" />
                  {look.group ? t("Group by {what}", { what: groupings.find(([g]) => g === look.group)?.[1] ?? "" }) : t("Group")}
                </>
              }
              choices={groupings.filter(([g]) => g || look.layout !== "board").map(([g, name]) => ({ name, chosen: g === (look.group ?? ""), run: () => set("group", g) }))}
            />
            <Menu
              label={t("Sort by")}
              button={
                <>
                  <ArrowDownUp aria-hidden="true" />
                  {t("Sort by {what}", { what: sorts.find(([s]) => s === look.sort)?.[1] ?? "" })}
                </>
              }
              choices={[...sorts.map(([s, name]) => ({ name, chosen: s === look.sort, run: () => set("sort", s === "priority" ? "" : s) })), { name: t("The other way round"), chosen: look.reverse ?? false, run: () => set("reverse", look.reverse ? "" : "yes") }]}
            />
          </>
        )}
        {look.layout !== "graph" && look.layout !== "timeline" && <ChooseFields shown={look.fields?.length ? look.fields : usualFields} flow={flow} set={(f) => set("fields", f.join(",") === usualFields.join(",") ? "" : f.join(","))} />}
        <span className="look-end">
          {here && (
            <>
              <Act op="views.pin" compact icon={here.pinned ? PinOff : Pin} label={here.pinned ? t("Unpin view") : t("Pin view")} input={{ view: here.id, pinned: !here.pinned }} />
              <Act op="views.remove" compact icon={Trash2} input={{ view: here.id }} onDone={() => void go(`/tickets/${team}/views`)} />
            </>
          )}
          {changed && here && save(here.id)}
          {(!here || changed) && save(null)}
        </span>
      </div>
      {(open || narrowed > 0) && <Filters key={q.get("view")} team={team} asked={open} q={q} set={set} flow={flow} />}
      {look.layout === "graph" ? <Waits look={look} /> : <Tickets look={look} flow={flow} />}
    </>
  );
}

/** The permanent address of a saved view. */
export function SavedLook() {
  const { id = "" } = useParams();
  const read = useRead("views.get", { view: id });
  return <Loaded read={read}>{(v) => <Navigate to={`/tickets/${v.look.teams?.[0] ?? ""}/views?${new URLSearchParams([...paramsOf(v.look), ["view", v.id]])}`} replace />}</Loaded>;
}
