// Pages of chosen numbers and lists, for a team or for a wall screen (PLAN-18). Everything on one is
// worked out for whoever looks, so it shows nobody more than they may read.
import { ArrowDown, ArrowUp, Expand, LayoutDashboard, Pencil, Plus, Trash2, X } from "lucide-react";
import { type ReactNode, useEffect, useLayoutEffect, useRef, useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { useAct, useAll, useRead } from "../../api/client";
import type { Look, Ops, TileNumbers, TileOf, TileSeen } from "../../api/ops.gen";
import { number, plural, shortDate, t } from "../../text";
import { Act, By, CheckField, FormButton, Loaded, Menu, Notice, ObjectPage, Reference, RefusalText, Row, Rows, SelectField, Share, TextField, useTeams } from "../../ui";
import { money } from "../queue/state";
import { paramsOf } from "../tickets/Look";
import { State } from "../tickets/state";
import "./plans.css";

type DashboardSeen = Ops["dashboards.get"]["output"];
const DAY = 86_400_000;
type TileIn = Ops["dashboards.save"]["input"]["tiles"][number];
type Kind = TileOf["of"];
const kinds: [Kind, string][] = [
  ["tickets", t("Tickets")],
  ["finished", t("Tickets finished by week")],
  ["project", t("How far a project is")],
  ["runs", t("Runs by day")],
  ["cost", t("Cost by day")],
  ["evidence", t("What is supported by evidence")],
  ["queue", t("Merge queues")],
];
/** Usual questions about tickets, with what a tile of each is called. Any other is a saved view. */
const which: [string, string, Partial<Look>, string][] = [
  ["open", t("Open"), {}, t("Open tickets")],
  ["ready", t("Ready to start"), { filter: { ready: true } }, t("Tickets ready to start")],
  ["waiting", t("Waiting on something"), { filter: { waiting: true } }, t("Tickets waiting on something")],
  ["urgent", t("Urgent"), { filter: { priority: 0 } }, t("Urgent tickets")],
  ["working", t("In progress"), { filter: { categories: ["in_progress", "in_review"] } }, t("Tickets in progress")],
  ["wanted", t("Open, with what most customers want first"), { sort: "wanted" }, t("Open tickets, most wanted first")],
];
/** What makes one of those questions different from the others. */
const asks = (look: Partial<Look>): string => JSON.stringify([look.sort === "wanted", look.filter?.ready ?? false, look.filter?.waiting ?? false, look.filter?.priority ?? null, look.filter?.categories ?? []]);
const ticketsNamed = (look: Look): string => which.find(([, , x]) => asks(x) === asks(look))?.[3] ?? t("Tickets");
const text = (form: FormData, name: string): string => String(form.get(name) ?? "").trim();

/** What was chosen in `TileFields`. */
function showOf(form: FormData): TileOf {
  const of = text(form, "of") as Kind;
  const about = text(form, "about");
  const back = Number(text(form, "back") || 0);
  const place = about || null;
  const repo = about ? about.replace(/^repo:/, "") : null;
  switch (of) {
    case "finished":
      return { of, team: about, weeks: back };
    case "project":
      return { of, project: about };
    case "runs":
    case "cost":
      return { of, place, days: back };
    case "evidence":
    case "queue":
      return { of, repo };
    default: {
      if (about.startsWith("view:")) return { of: "tickets", view: about.slice("view:".length) };
      const look = which.find(([id]) => id === text(form, "which"))?.[2] ?? {};
      return { of: "tickets", look: { ...look, teams: about ? [about] : [] } };
    }
  }
}
function TileFields() {
  const [kind, setKind] = useState<Kind>("tickets");
  const [about, setAbout] = useState("");
  const teams = [...useTeams()].map(([value, name]) => ({ value, name }));
  const views = (useRead("views.list", {}).data ?? []).map((v) => ({ value: `view:${v.id}`, name: t("View: {name}", { name: v.name }) }));
  const projects = (useAll("projects.list", {}, kind === "project").data?.items ?? []).map((p) => ({ value: p.project.id, name: p.project.name }));
  const repos = (useAll("code.repositories", {}).data?.items ?? []).map((r) => ({ value: `repo:${r.id}`, name: r.name }));
  const everything = { value: "", name: t("Everything you can see") };
  const choices = {
    tickets: [everything, ...teams, ...views],
    finished: teams,
    project: projects,
    runs: [everything, ...teams.map((x) => ({ ...x, value: `team:${x.value}` })), ...repos],
    cost: [everything, ...teams.map((x) => ({ ...x, value: `team:${x.value}` })), ...repos],
    evidence: [everything, ...repos],
    queue: [everything, ...repos],
  }[kind];
  return (
    <>
      <SelectField name="of" label={t("What it shows")} options={kinds.map(([value, name]) => ({ value, name }))} defaultValue={kind} onChange={(k) => (setKind(k as Kind), setAbout(""))} />
      <SelectField key={`${kind}${choices.length}`} name="about" label={t("Of what")} options={choices} onChange={setAbout} />
      {kind === "tickets" && !about.startsWith("view:") && <SelectField name="which" label={t("Which tickets")} options={which.map(([value, name]) => ({ value, name }))} />}
      {kind === "finished" && <TextField name="back" label={t("How many weeks back")} type="number" required defaultValue="12" />}
      {(kind === "runs" || kind === "cost") && <TextField name="back" label={t("How many days back")} type="number" required defaultValue="30" />}
      <TextField name="title" label={t("Title")} hint={t("Named after what it shows, if you leave it empty.")} maxLength={100} />
      <CheckField name="wide" label={t("Use the whole width")} />
    </>
  );
}

const titleOf = (x: TileSeen): string => {
  const { show } = x;
  if (x.title) return x.title;
  if (!show) return t("Not for you to see");
  const what = show.of === "tickets" && !show.view ? ticketsNamed(show.look ?? {}) : (kinds.find(([k]) => k === show.of)?.[1] ?? "");
  return x.about ? t("{what}: {about}", { what, about: x.about }) : what;
};
/** Where everything behind the number is. */
function behind(show: TileOf): string {
  switch (show.of) {
    case "tickets": {
      if (show.view) return `/tickets/view/${show.view}`;
      const team = show.look?.teams?.[0];
      const q = paramsOf(show.look ?? {}).toString();
      return team ? `/tickets/${team}/views${q ? `?${q}` : ""}` : "/tickets";
    }
    case "finished":
      return `/plans/insights/${show.team}`;
    case "project":
      return `/plans/p/${show.project}`;
    case "runs":
    case "cost":
      return `/workflows/usage${show.place ? `?in=${encodeURIComponent(show.place)}` : ""}`;
    case "evidence":
      return show.repo ? `/evidence/r/${show.repo}` : "/evidence";
    case "queue":
      return "/queue";
  }
}

/** One bar for each day or week. The part that failed is solid and at the bottom. */
function Bars(p: { show: TileOf; of: TileNumbers; said: (n: number) => string }) {
  const step = p.show.of === "finished" ? 7 * DAY : DAY;
  const { points } = p.of;
  const back = p.show.of === "runs" || p.show.of === "cost" ? p.show.days : points.length;
  const last = points.at(-1)?.at ?? 0;
  // Days on which nothing happened are not sent.
  const end = p.show.of === "finished" ? last : Math.floor(Date.now() / DAY) * DAY;
  const by = new Map(points.map((x) => [x.at, x]));
  const all = p.show.of === "finished" ? points : Array.from({ length: back }, (_, i) => end - (back - 1 - i) * step).map((at) => by.get(at) ?? { at, number: 0, bad: 0 });
  const most = Math.max(1, ...all.map((x) => x.number));
  const day = (at: number): string => shortDate(at + DAY / 2);
  return (
    <figure className="tile-bars">
      <div role="list" aria-label={p.show.of === "finished" ? t("By week") : t("By day")}>
        {all.map((x) => {
          const name = t("{day}: {n}", { day: day(x.at), n: p.said(x.number) }) + (x.bad > 0 ? `, ${t("{n} failed", { n: number(x.bad) })}` : "");
          return (
            <span key={x.at} role="listitem" title={name} aria-label={name}>
              {x.number > 0 && (
                <i style={{ blockSize: `${(x.number / most) * 100}%` }}>
                  <b style={{ blockSize: `${(x.bad / x.number) * 100}%` }} />
                </i>
              )}
            </span>
          );
        })}
      </div>
      <figcaption className="muted small" aria-hidden="true">
        <span>{all[0] && day(all[0].at)}</span>
        <span>{t("Most: {n}", { n: p.said(most) })}</span>
        <span>{t("now")}</span>
      </figcaption>
    </figure>
  );
}

function Numbers(p: { show: TileOf; of: TileNumbers }) {
  const { show, of } = p;
  const said = (n: number): string => (show.of === "cost" ? money(n) : number(n));
  const failed = show.of === "runs" ? t("{n} failed", { n: number(of.bad) }) : show.of === "queue" ? plural(of.bad, { one: "1 stands still", other: "{n} stand still" }) : plural(of.bad, { one: "1 needs a look", other: "{n} need a look" });
  return (
    <>
      <p className="tile-number">
        <strong className="tabular">{show.of === "project" ? t("{n}%", { n: of.number }) : said(of.number)}</strong>
        {of.out_of != null && show.of !== "project" && <span className="muted">{t("of {n}", { n: number(of.out_of) })}</span>}
        {of.bad > 0 && <span className="tile-bad">{failed}</span>}
      </p>
      {show.of === "project" && <Share percent={of.number} label={t("{n} percent of the work can be shown to be done", { n: of.number })} />}
      {of.points.length > 0 && <Bars show={show} of={of} said={said} />}
      {of.rows.length > 0 && (
        <ul className="tile-rows">
          {of.rows.map((r, i) => (
            <li key={`${r.subject}${i}`}>
              {show.of === "project" ? <span dir="auto">{r.name}</span> : show.of === "queue" ? <Link to={`/queue/${r.subject.replace(/^repo:/, "")}/${encodeURIComponent(r.name.slice(r.name.lastIndexOf(", ") + 2))}`}><bdi>{r.name}</bdi></Link> : <Reference subject={r.subject} plain />}
              {r.ticket ? (
                <span className="small">
                  <State ticket={{ ...r.ticket, holder: null }} />
                </span>
              ) : (
                <span className="tabular">
                  {show.of === "project" ? t("{n}%", { n: r.number }) : r.out_of != null ? t("{n} of {all}", { n: number(r.number), all: number(r.out_of) }) : said(r.number)}
                </span>
              )}
            </li>
          ))}
        </ul>
      )}
      {show.of === "tickets" && of.number === 0 && <p className="muted">{t("None at the moment.")}</p>}
      {of.more > 0 && (
        <p className="small tile-more">
          <Link to={behind(show)}>{t("{n} more", { n: number(of.more) })}</Link>
        </p>
      )}
      {of.leaves_out && <p className="muted small">{t("Counts only what you can see.")}</p>}
    </>
  );
}
function OneTile(p: { of: TileSeen; menu?: ReactNode }) {
  const { of } = p;
  return (
    <section className="tile" data-wide={of.wide || undefined} aria-label={titleOf(of)}>
      <header>
        <h2 dir="auto">{of.show ? <Link to={behind(of.show)}>{titleOf(of)}</Link> : titleOf(of)}</h2>
        {p.menu}
      </header>
      {of.show && of.numbers ? <Numbers show={of.show} of={of.numbers} /> : <p className="muted">{t("This is about something that you cannot see.")}</p>}
    </section>
  );
}

const sent = (d: DashboardSeen): TileIn[] => d.tiles.map((x) => ({ id: x.id, title: x.title, wide: x.wide, show: x.show ?? null }));
const keep = (d: DashboardSeen) => ({ dashboard: d.id, name: d.name, share_with: d.place });

function PlaceField(p: { now?: string }) {
  const teams = [...useTeams()].map(([id, name]) => ({ value: `team:${id}`, name }));
  const all = [{ value: "", name: t("Only you") }, { value: "org", name: t("Everyone in the organization") }, ...teams];
  const now = p.now && all.some((x) => x.value === p.now) ? p.now : "";
  return <SelectField key={all.length} name="share" label={t("Who sees it")} hint={t("Each of them sees only the numbers that they may read.")} options={all} defaultValue={now} />;
}

function TileMenu(p: { of: DashboardSeen; at: number; save: (tiles: TileIn[]) => void }) {
  const tiles = sent(p.of);
  const own = tiles[p.at];
  if (!own) return null;
  const without = tiles.filter((x) => x !== own);
  const move = (to: number) => () => p.save([...without.slice(0, to), own, ...without.slice(to)]);
  return (
    <Menu
      label={t("Change {tile}", { tile: titleOf(p.of.tiles[p.at] as TileSeen) })}
      choices={[
        ...(p.at > 0 ? [{ name: t("Move forward"), icon: <ArrowUp aria-hidden="true" />, run: move(p.at - 1) }] : []),
        ...(p.at < without.length ? [{ name: t("Move back"), icon: <ArrowDown aria-hidden="true" />, run: move(p.at + 1) }] : []),
        { name: t("Use the whole width"), chosen: own.wide ?? false, run: () => p.save(tiles.map((x) => (x === own ? { ...x, wide: !x.wide } : x))) },
        { name: t("Take it off"), icon: <Trash2 aria-hidden="true" />, run: () => p.save(without) },
      ]}
    />
  );
}

export function OneDashboard() {
  const { id = "" } = useParams();
  const read = useRead("dashboards.get", { dashboard: id });
  return <Loaded read={read}>{(d) => <Page of={d} />}</Loaded>;
}
function Page(p: { of: DashboardSeen }) {
  const { of: d } = p;
  const go = useNavigate();
  const editing = { subject: `dashboard:${d.id}`, version: d.version };
  const save = useAct("dashboards.save", () => ({ expect: editing }));
  const change = (tiles: TileIn[]) => save.mutate({ ...keep(d), tiles });
  return (
    <ObjectPage
      subject={`dashboard:${d.id}`}
      title={d.name}
      crumbs={[
        { to: "/plans", name: t("Goals") },
        { to: "/plans/dashboards", name: t("Dashboards") },
      ]}
      facts={
        <span>
          <By of={d.by} />
        </span>
      }
      actions={
          d.can_change && (
            <FormButton op="dashboards.save" primary label={t("Add a tile")} icon={<Plus aria-hidden="true" />} submit={t("Add")} editing={editing} input={(form) => ({ ...keep(d), tiles: [...sent(d), { title: text(form, "title"), wide: form.get("wide") !== null, show: showOf(form) }] })}>
              <TileFields />
            </FormButton>
          )
      }
      more={
        <>
          <Link className="button" to={`/plans/dashboards/${d.id}/wall`}>
            <Expand aria-hidden="true" />
            {t("Wall screen")}
          </Link>
          {d.can_change && (
            <>
              <FormButton op="dashboards.save" label={t("Edit")} icon={<Pencil aria-hidden="true" />} submit={t("Save")} editing={editing} input={(form) => ({ dashboard: d.id, name: text(form, "name"), share_with: text(form, "share") || null, tiles: sent(d) })}>
                <TextField name="name" label={t("Name")} required autoFocus maxLength={100} defaultValue={d.name} />
                <PlaceField now={d.place} />
              </FormButton>
              <Act op="dashboards.remove" input={{ dashboard: d.id }} icon={Trash2} onDone={() => void go("/plans/dashboards")} />
            </>
          )}
        </>
      }
    >
      <RefusalText error={save.error} />
      {d.tiles.length === 0 ? (
        <Notice title={t("Nothing on it yet")}>
          <p>{t("Add a tile for each number or list that you want to see here.")}</p>
        </Notice>
      ) : (
        <div className="tiles">
          {d.tiles.map((x, i) => (
            <OneTile key={x.id} of={x} menu={d.can_change && <TileMenu of={d} at={i} save={change} />} />
          ))}
        </div>
      )}
    </ObjectPage>
  );
}

/** From across a room nothing smaller can be read. A small screen is held in the hand, and scrolls. */
const SMALLEST = 13;
const READABLE = 18;
const LARGEST = 40;
/** How long lists may be, tried in this order until the letters are large enough. The number above a list stays. */
const LENGTHS = ["", "5", "3", "0"];
/** The largest letters with which everything fits on the screen, worked out again when either changes. */
function useFit(what: unknown) {
  const box = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    const fit = () => {
      if (window.innerWidth < 720) {
        el.style.fontSize = "";
        delete el.dataset.rows;
        return;
      }
      for (const rows of LENGTHS) {
        el.dataset.rows = rows;
        let [low, high] = [SMALLEST, LARGEST];
        while (high - low > 0.5) {
          const size = (low + high) / 2;
          el.style.fontSize = `${size}px`;
          if (el.scrollHeight > el.clientHeight) high = size;
          else low = size;
        }
        el.style.fontSize = `${low}px`;
        if (low >= READABLE) return;
      }
    };
    fit();
    window.addEventListener("resize", fit);
    // Names of tickets arrive after the numbers. In the next frame, because fitting changes what is observed.
    let next = 0;
    const seen = new ResizeObserver(() => {
      cancelAnimationFrame(next);
      next = requestAnimationFrame(fit);
    });
    for (const tile of el.querySelectorAll(".tile")) seen.observe(tile);
    return () => {
      window.removeEventListener("resize", fit);
      seen.disconnect();
      cancelAnimationFrame(next);
    };
  }, [what]);
  return box;
}

/** The page alone on the whole screen, large enough to read from across a room. It stays up to date by itself. */
export function Wall() {
  const { id = "" } = useParams();
  const go = useNavigate();
  const read = useRead("dashboards.get", { dashboard: id });
  const leave = () => void go(`/plans/dashboards/${id}`);
  const box = useFit(read.data);
  useEffect(() => {
    const key = (e: KeyboardEvent) => e.key === "Escape" && leave();
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  });
  return (
    <Loaded read={read}>
      {(d) => (
        <div className="wall" ref={box}>
          <header>
            <h1 dir="auto">{d.name}</h1>
            <button type="button" className="button" onClick={() => void document.documentElement.requestFullscreen()}>
              <Expand aria-hidden="true" />
              {t("Fill the screen")}
            </button>
            <button type="button" className="icon-button" aria-label={t("Leave the wall screen")} onClick={leave}>
              <X aria-hidden="true" />
            </button>
          </header>
          <div className="tiles">
            {d.tiles.map((x) => (
              <OneTile key={x.id} of={x} />
            ))}
          </div>
        </div>
      )}
    </Loaded>
  );
}

export function NewDashboard() {
  const go = useNavigate();
  return (
    <FormButton op="dashboards.save" primary label={t("New dashboard")} icon={<Plus aria-hidden="true" />} submit={t("Create dashboard")} input={(form) => ({ name: text(form, "name"), share_with: text(form, "share") || null, tiles: [] })} onDone={(d) => void go(`/plans/dashboards/${d.id}`)}>
      <TextField name="name" label={t("Name")} required autoFocus maxLength={100} />
      <PlaceField />
    </FormButton>
  );
}
export function Dashboards() {
  const read = useAll("dashboards.list", {});
  const teams = useTeams();
  const who = (place: string): ReactNode => {
    const team = teams.get(place.replace(/^team:/, ""));
    return place === "org" ? t("Everyone in the organization") : team ? <bdi>{team}</bdi> : t("Only you");
  };
  return (
    <Loaded read={read}>
      {(all) =>
        all.items.length === 0 ? (
          <Notice title={t("No dashboards yet")}>
            <p>{t("Put the numbers and lists that matter to you on one page: tickets, runs, cost, evidence and merge queues. Share it, or show it on a wall screen.")}</p>
          </Notice>
        ) : (
          <Rows label={t("Dashboards")}>
            {all.items.map((d) => (
              <Row key={d.id} to={`/plans/dashboards/${d.id}`} title={d.name} lead={<LayoutDashboard aria-hidden="true" />} meta={<span className="project-meta">{who(d.place)}</span>} status={<span className="muted">{plural(d.tiles, { one: "1 tile", other: "{n} tiles" })}</span>} />
            ))}
          </Rows>
        )
      }
    </Loaded>
  );
}
