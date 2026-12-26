import { ChevronDown, Plus, SlidersHorizontal } from "lucide-react";
import { type ReactNode, useEffect } from "react";
import { Link, Route, Routes, useNavigate, useParams } from "react-router";
import { useAll, useBack, useRead } from "../../api/client";
import type { Brief, Place } from "../../api/ops.gen";
import { number, t } from "../../text";
import { Act, Loaded, Menu, More, Notice, Nowhere, Page, Tabs, prefs, useCommand, setPrefs, yoursFirst } from "../../ui";
import { Conflicts } from "./Conflicts";
import { StartingContext } from "./Context";
import { GroupName, Looking, SavedLook } from "./Look";
import { Memory, OneRemembered, Remember } from "./Memory";
import { AskForTickets, OneProposal, Proposals } from "./Proposals";
import { Flagged } from "./Flagged";
import { OneRepeating, Repeat, Repeating } from "./Recurring";
import { Selecting } from "./Select";
import { TeamSettings } from "./Settings";
import { Triage, useTriage } from "./Triage";
import { NewTemplate, OneTemplate, Templates } from "./Templates";
import { One } from "./Ticket";
import { NewTicket } from "./NewTicket";
import { StateName, TicketRows, useFlow, useMe } from "./state";
import "./tickets.css";

const idOf = (p: Place): string => p.scope.slice("team:".length);

const empty: Record<string, string> = {
  ready: t("Nothing is ready. Work that waits on something, or that someone holds, is under Open."),
  open: t("There is no open work. Add a ticket when something needs doing."),
  closed: t("Nothing has been closed yet. Tickets come here when they are done or cancelled."),
};

/** What is set up once, or looked for now and then. Open, with what is ready marked in it, is what people come for. */
const rare = new Set(["ready", "closed", "views", "proposals", "templates", "repeating", "memory", "workflow"]);

type Showing = { team: string; view: string; teams: Place[] };

/** What the pages of one team have in common: which team, and which of its lists. */
function TeamPage(p: Showing & { actions?: ReactNode; children: ReactNode }) {
  const { team, view, teams } = p;
  const go = useNavigate();
  const here = teams.find((x) => idOf(x) === team);
  const waiting = useAll("tickets.conflicts", { team }).data?.items.length ?? 0;
  const toDecide = useTriage(team).data?.groups.reduce((n, g) => n + g.tickets.length, 0) ?? 0;
  useEffect(() => {
    if (here && prefs().team !== team) setPrefs({ team });
  }, [here, team]);
  const counts: Record<string, number> = { conflicts: waiting, ...(toDecide ? { triage: toDecide } : {}) };
  const tabs: [string, string][] = [
    ["open", t("Open")],
    ["yours", t("Yours")],
    ...(waiting > 0 || view === "conflicts" ? [["conflicts", t("Edits to decide on")] as [string, string]] : []),
    ["triage", t("Triage")],
    ["ready", t("Ready")],
    ["closed", t("Closed")],
    ["views", t("Views")],
    ["proposals", t("Proposals")],
    ["templates", t("Templates")],
    ["repeating", t("Repeating")],
    ["memory", t("Memory")],
    ["workflow", t("Statuses and fields")],
  ];
  return (
    <Page
      title={t("Tickets")}
      wide={view === "views" || view === "triage"}
      actions={
        <>
          {teams.length > 1 && view !== "yours" && (
            <Menu
              label={t("Choose a team")}
              button={
                <>
                  <bdi>{here?.name ?? team}</bdi> <ChevronDown aria-hidden="true" />
                </>
              }
              choices={teams.map((x) => ({ name: x.name, chosen: idOf(x) === team, run: () => void go(`/tickets/${idOf(x)}/${view === "yours" ? "open" : view}`) }))}
            />
          )}
          {p.actions}
        </>
      }
      tabs={
        <Tabs
          label={t("Which tickets")}
          at={view === "yours" ? "/tickets/yours" : `/tickets/${team}/${view}`}
          tabs={tabs.map(([path, name]) => ({ to: path === "yours" ? "/tickets/yours" : `/tickets/${team}/${path}`, name, rare: rare.has(path) || (path === "triage" && toDecide === 0), ...(path in counts ? { count: counts[path] } : {}) }))}
        />
      }
    >
      {p.children}
    </Page>
  );
}

/** By how far they are, the furthest first. */
const furthest = ["in_review", "in_progress", "not_started", "backlog", "triage"];
function ByState(p: { team: string; tickets: Brief[] }) {
  const flow = useFlow(p.team);
  const states = [...new Set(p.tickets.map((x) => x.status))].map((status) => ({ status, tickets: p.tickets.filter((x) => x.status === status) }));
  const order = (g: { tickets: Brief[] }) => furthest.indexOf(g.tickets[0]?.category ?? "");
  return states
    .sort((a, b) => order(a) - order(b))
    .map((g) => (
      <section key={g.status} className="grouped">
        <header>
          <h2>
            <GroupName by="status" value={g.status} flow={flow} />
          </h2>
          <span className="muted">{number(g.tickets.length)}</span>
        </header>
        <TicketRows label={t("Tickets")} tickets={g.tickets} plain />
      </section>
    ));
}

const shown = (tickets: Brief[], view: string): ReactNode =>
  tickets.length ? (
    view === "open" && tickets[0] ? (
      <ByState team={tickets[0].team} tickets={tickets} />
    ) : (
      <TicketRows label={t("Tickets")} tickets={tickets} plain={view === "ready"} />
    )
  ) : (
    <Notice title={t("Nothing here")}>
      <p>{empty[view]}</p>
    </Notice>
  );
function Ready(p: { team: string }) {
  const read = useRead("tickets.ready", { team: p.team, limit: 100 });
  return (
    <Loaded read={read}>
      {(r) => (
        <Selecting team={p.team} tickets={r.tickets}>
          <Flagged team={p.team} />
          {shown(r.tickets, "ready")}
        </Selecting>
      )}
    </Loaded>
  );
}
function Listed(p: { team: string; view: string }) {
  const input = { team: p.team, closed: p.view === "closed", limit: 100 };
  const { first, pages, busy, more } = useBack("tickets.list", input, (page) => (page.next ? { ...input, after: page.next } : undefined));
  // What nobody has accepted yet has a page of its own.
  const items = pages.flatMap((page) => page.items).filter((x) => x.category !== "triage");
  return (
    <Loaded read={first}>
      {() => (
        <>
          {p.view === "open" ? (
            <Selecting team={p.team} tickets={items}>
              <Flagged team={p.team} />
              {shown(items, p.view)}
            </Selecting>
          ) : (
            shown(items, p.view)
          )}
          {more && <More next={String(pages.length)} busy={busy} onMore={more} />}
        </>
      )}
    </Loaded>
  );
}

/** What someone has taken on or was given, in every team. */
function Yours() {
  const me = useMe();
  const read = useAll("tickets.list", { filter: { assignee: me ?? "" } }, me !== undefined);
  return (
    <Loaded read={read}>
      {(r) => {
        const states = furthest.map((c) => r.items.filter((x) => x.category === c)).filter((g) => g.length > 0);
        if (states.length === 0)
          return (
            <Notice title={t("You have no open tickets")}>
              <p>{t("Those that you take, or that someone gives you, come here from every team.")}</p>
            </Notice>
          );
        return states.map((g) => (
          <section key={g[0]?.category} className="grouped">
            <header>
              <h2>{g[0] && <StateName of={g[0].category} />}</h2>
              <span className="muted">{number(g.length)}</span>
            </header>
            <TicketRows label={t("Tickets")} tickets={g} plain />
          </section>
        ));
      }}
    </Loaded>
  );
}

/** The same list with everything it can be narrowed by. */
function Filter(p: { team: string }) {
  const go = useNavigate();
  const to = `/tickets/${p.team}/views?group=status`;
  const state = { filter: true };
  useCommand({ id: "filter:tickets", name: t("Filter tickets"), keys: "f", run: () => void go(to, { state }) });
  return (
    <Link className="button quiet" to={to} state={state} aria-keyshortcuts="f">
      <SlidersHorizontal aria-hidden="true" />
      {t("Filter")}
    </Link>
  );
}

function Team(p: { teams: Place[]; team?: string; view?: string }) {
  const { team = p.team ?? "", view = p.view ?? "open" } = useParams();
  const page = (children: ReactNode, actions: ReactNode = <NewTicket team={team} primary />) => (
    <TeamPage key={team} teams={p.teams} team={team} view={view} actions={actions}>
      {children}
    </TeamPage>
  );
  switch (view) {
    case "proposals":
      return page(<Proposals team={team} />, <AskForTickets team={team} primary />);
    case "templates":
      return page(
        <Templates team={team} />,
        <Link className="button primary" to={`/tickets/${team}/new-template`}>
          <Plus aria-hidden="true" />
          {t("New template")}
        </Link>,
      );
    case "memory":
      return page(<Memory team={team} />, <Remember team={team} />);
    case "triage":
      return page(<Triage team={team} />);
    case "repeating":
      return page(<Repeating team={team} />, <Repeat team={team} primary />);
    case "workflow":
      return page(<TeamSettings team={team} />, null);
    case "conflicts":
      return page(<Conflicts team={team} />);
    case "views":
      return page(<Looking team={team} />);
    case "yours":
      return page(<Yours />);
    case "ready":
      return page(<Ready team={team} />);
    case "open":
      return page(
        <Listed team={team} view={view} />,
        <>
          <Filter team={team} />
          <NewTicket team={team} primary />
        </>,
      );
    case "closed":
      return page(<Listed team={team} view={view} />);
    default:
      return <Nowhere />;
  }
}

export function Tickets() {
  const teams = useAll("access.teams", {});
  return (
    <Loaded read={teams}>
      {(page) => {
        // Where someone was last, or else where they work.
        const first = page.items.find((x) => idOf(x) === prefs().team) ?? yoursFirst(page.items)[0];
        if (!first)
          return (
            <Page title={t("Tickets")}>
              <Notice title={t("No team yet")}>
                <p>{t("Tickets belong to a team. Create the first one.")}</p>
                <Act op="access.create_team" input={{ name: "Core", handle: "core" }} label={t("Create the Core team")} primary />
              </Notice>
            </Page>
          );
        return (
          <Routes>
            <Route path="t/:id" element={<One />} />
            <Route path="t/:id/context" element={<StartingContext />} />
            <Route path="proposal/:id" element={<OneProposal />} />
            <Route path="view/:id" element={<SavedLook />} />
            <Route path="template/:id" element={<OneTemplate />} />
            <Route path="repeating/:id" element={<OneRepeating />} />
            <Route path="fact/:id" element={<OneRemembered />} />
            <Route path=":team/new-template" element={<NewTemplate />} />
            <Route path=":team/:view" element={<Team teams={page.items} />} />
            {/* An address without a team, such as /tickets/open, is that list of the first team. It is
                shown here and not sent on, which could undo where someone went meanwhile. */}
            {!page.items.some((x) => idOf(x) === "yours") && <Route path="yours" element={<Team teams={page.items} team={idOf(first)} view="yours" />} />}
            {!page.items.some((x) => idOf(x) in empty) &&
              Object.keys(empty).map((view) => <Route key={view} path={view} element={<Team teams={page.items} team={idOf(first)} view={view} />} />)}
            <Route path=":team" element={<Team teams={page.items} />} />
            <Route path="*" element={<Team teams={page.items} team={idOf(first)} />} />
          </Routes>
        );
      }}
    </Loaded>
  );
}
