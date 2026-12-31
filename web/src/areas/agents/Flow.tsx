// All work of all workflows on one page (FAC-21). Each workflow is a line, and its work moves along it.
import { ChevronDown, OctagonX, Plus } from "lucide-react";
import { useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { useRead } from "../../api/client";
import type { FlowDay, FlowItem, FlowLane, FlowStage, Ops } from "../../api/ops.gen";
import { About, Act, By, Dialog, FormButton, Loaded, Menu, Notice, RunMark, Section, SelectField, Time, Who, useMembers, usePlaces, useRunFlags } from "../../ui";
import { duration, fromServer, fullTime, number, plural, shortDate, t } from "../../text";
import { AreaPage } from "./AreaPage";
import { WhoDoesWhat } from "./AtWork";
import { LatestBetween } from "./Between";
import { OpenFlags } from "./Flags";
import { dollars } from "./parts";
import { AloneInShort } from "./Record";
import { RulesInShort } from "./Rules";
import { RunInPlace } from "./Work";

type FlowOut = Ops["agents.flow"]["output"];

const stages: [FlowStage, string][] = [
  ["waiting", t("Waiting")],
  ["running", t("Running")],
  ["blocked", t("Needs a person")],
  ["done", t("Done")],
];
const periods = [1, 7, 30, 90];
const periodName = (days: number) => (days === 1 ? t("Last 24 hours") : plural(days, { one: "Last {n} day", other: "Last {n} days" }));

/** What ended on each day: a solid bar for what went well, and a hatched one on top for what failed. */
function Days(p: { days: FlowDay[] }) {
  const most = Math.max(1, ...p.days.map((d) => d.ended.succeeded + d.ended.failed));
  return (
    <figure className="per-day">
      <ol style={{ gridTemplateColumns: `repeat(${p.days.length}, minmax(2px, 24px))` }}>
        {p.days.map((d) => {
          const { succeeded, failed, cost } = d.ended;
          const said = t("{day}: {done}, {failed}, {cost}", { day: shortDate(d.until), done: plural(succeeded, { one: "{n} succeeded", other: "{n} succeeded" }), failed: plural(failed, { one: "{n} failed", other: "{n} failed" }), cost: dollars(cost) });
          return (
            <li key={d.until} title={`${said}\n${t("24 hours up to {time}", { time: fullTime(d.until) })}`}>
              <span className="unseen">{said}</span>
              <i data-of="failed" style={{ blockSize: `${(failed / most) * 100}%` }} />
              <i data-of="succeeded" style={{ blockSize: `${(succeeded / most) * 100}%` }} />
            </li>
          );
        })}
      </ol>
      <figcaption className="small muted">
        <span data-of="succeeded">{t("Succeeded")}</span>
        <span data-of="failed">{t("Failed")}</span>
        <span>{t("at most {n} in a day", { n: most })}</span>
      </figcaption>
    </figure>
  );
}

function Numbers(p: { flow: FlowOut }) {
  const sum = (of: "succeeded" | "partly" | "failed" | "cost") => p.flow.days.reduce((n, d) => n + d.ended[of], 0);
  type Cell = [string, string, string | undefined];
  const all: Cell[] = [
    [t("Succeeded"), number(sum("succeeded")), undefined],
    ...(sum("partly") > 0 ? [[t("Of these, partly done"), number(sum("partly")), "wait"] as Cell] : []),
    [t("Failed"), number(sum("failed")), sum("failed") > 0 ? "bad" : undefined],
    [t("Cost"), dollars(sum("cost")), undefined],
  ];
  return (
    <dl className="agents-numbers">
      {all.map(([name, value, tone]) => (
        <div key={name} data-tone={tone}>
          <dt>{name}</dt>
          <dd className="tabular">{value}</dd>
        </div>
      ))}
    </dl>
  );
}

type Flags = ReturnType<typeof useRunFlags>;

function Item(p: { item: FlowItem; flags: Flags }) {
  const x = p.item;
  const agent = x.agents[0];
  return (
    <li className="work finger" data-stage={x.stage}>
      <Link to={`/agents/run/${x.run}`} className="work-open">
        <RunMark run={{ id: x.run, state: x.state, partly: x.partly }} flags={p.flags} />
        <Time at={x.since} style="age" />
      </Link>
      {x.about && !x.about.startsWith("workflow:") && <About subject={x.about} plain whenNear />}
      {agent && (
        <span className="small">
          <Who id={agent.agent} /> {agent.at && <span dir="auto">{agent.at}</span>}
          {x.agents.length > 1 && <span className="muted">{t("and {n} more", { n: x.agents.length - 1 })}</span>}
        </span>
      )}
      {!agent && x.note && x.stage !== "done" && <span className="small muted" dir="auto">{fromServer(x.note)}</span>}
    </li>
  );
}

const busy = (l: FlowLane): boolean => l.items.some((i) => i.stage !== "done");

/** What is shown at a stage. What ended is counted, and the last few are enough to open one. */
const shownAt = (lane: FlowLane, stage: FlowStage): FlowItem[] => lane.items.filter((i) => i.stage === stage).slice(0, stage === "done" ? 3 : undefined);

function Lane(p: { lane: FlowLane; flags: Flags }) {
  const { lane, flags } = p;
  const done = lane.ended.succeeded + lane.ended.failed + lane.ended.cancelled;
  const facts = [
    done > 0 && plural(done, { one: "{n} ended", other: "{n} ended" }),
    lane.ended.partly > 0 && plural(lane.ended.partly, { one: "{n} partly done", other: "{n} partly done" }),
    lane.ended.failed > 0 && plural(lane.ended.failed, { one: "{n} failed", other: "{n} failed" }),
    lane.usual_time != null && t("usually takes {time}", { time: duration(lane.usual_time) }),
    lane.ended.cost >= 500 && dollars(lane.ended.cost),
  ].filter(Boolean);
  // Not a region of the page: there can be many, and two workflows can have the same name.
  return (
    <article className="lane" aria-label={lane.place_name ? t("Work of {name} in {place}", { name: lane.name, place: lane.place_name }) : t("Work of {name}", { name: lane.name })}>
      <header>
        <h2>
          <Link to={lane.agent ? `/agents/a/${lane.agent}` : `/workflows/w/${lane.workflow}`}>
            <bdi>{lane.name}</bdi>
          </Link>
        </h2>
        {lane.place_name && <bdi className="small muted">{lane.place_name}</bdi>}
        <span className="small muted">{facts.join(" · ")}</span>
      </header>
      <div className="stages">
        {stages.map(([stage, name]) => {
          const items = shownAt(lane, stage);
          return (
            <div key={stage} data-empty={items.length === 0}>
              <h3>
                {name} {items.length > 0 && <span className="tabular">{number(stage === "done" ? done : items.length)}</span>}
              </h3>
              {items.length > 0 && (
                <ul>
                  {items.map((i) => (
                    <Item key={i.run} item={i} flags={flags} />
                  ))}
                </ul>
              )}
            </div>
          );
        })}
      </div>
    </article>
  );
}

/** Those with work going on come first, and otherwise their order stays. */
function Lanes(p: { lanes: FlowLane[] }) {
  // Asked once for all of them, because there can be very many.
  const flags = useRunFlags(p.lanes.flatMap((l) => stages.flatMap(([stage]) => shownAt(l, stage))).map((i) => ({ id: i.run, state: i.state })));
  return [...p.lanes.filter(busy), ...p.lanes.filter((l) => !busy(l))].map((l) => <Lane key={l.workflow} lane={l} flags={flags} />);
}

/** An emergency stop in force, and the two ways to lift it (FAC-17). */
function Stopped(p: { flow: FlowOut }) {
  const places = usePlaces();
  return p.flow.stops.map((s) => (
    <Notice key={s.place} title={s.place === "org" ? t("All agents are stopped") : t("Agents in {place} are stopped", { place: places.find((x) => x.value === s.place)?.name ?? s.place.slice(s.place.indexOf(":") + 1) })} state="stopped">
      <p>
        <By of={s.by} /> <Time at={s.at} />
      </p>
      <p>{s.place === "org" ? t("No agent run starts or goes on until this is lifted. Nothing was cleaned up.") : t("No agent run starts or goes on there until this is lifted. Nothing was cleaned up.")}</p>
      <div className="actions">
        <Act op="agents.lift_stop" input={{ place: s.place, resume: true }} label={t("Lift, and continue every run")} primary />
        <Act op="agents.lift_stop" input={{ place: s.place }} label={t("Lift, and keep runs paused")} />
      </div>
    </Notice>
  ));
}

/** Stops them everywhere, or in one team or repository (FAC-17). */
function StopAgents(p: { everywhere: boolean; stops: FlowOut["stops"] }) {
  const some = [...useMembers().values()].some((m) => m.kind === "agent");
  const all = [...(p.everywhere ? [{ value: "org", name: t("Everywhere") }] : []), ...usePlaces(true)];
  const places = all.filter((x) => !p.stops.some((s) => s.place === x.value || s.place === "org"));
  // Nobody is offered what would be refused, or what stops nobody.
  if (places.length === 0 || !some) return null;
  return (
    <FormButton op="agents.stop_all" {...(p.everywhere ? {} : { label: t("Stop agents") })} icon={<OctagonX aria-hidden="true" />} submit={t("Stop them now")} input={(form) => ({ place: String(form.get("place")) })}>
      <p className="muted">{t("Every agent run there pauses at once, and no new one starts until this is lifted. Machines are taken away at once, with everything that was not pushed. To only look for a moment, pause the agents of a team on its page instead.")}</p>
      <SelectField name="place" label={t("Where")} options={places} />
    </FormButton>
  );
}

export function Flow() {
  const [days, setDays] = useState(1);
  const { run } = useParams();
  const go = useNavigate();
  const read = useRead("agents.flow", { days });
  const me = useRead("access.me", {}).data;
  const atWork = (useRead("home.agents", {}).data?.agents.length ?? 0) > 0;
  return (
    <AreaPage
      at="/agents"
      actions={
        <StopAgents everywhere={me?.role === "owner" || me?.role === "admin"} stops={read.data?.stops ?? []} />
      }
      more={
        <>
          <Link to="/workflows/new" className="button">
            <Plus aria-hidden="true" />
            {t("New workflow")}
          </Link>
          <Menu
            label={t("Choose a period")}
            button={
              <>
                {periodName(days)} <ChevronDown aria-hidden="true" />
              </>
            }
            choices={periods.map((d) => ({ name: periodName(d), chosen: d === days, run: () => setDays(d) }))}
          />
        </>
      }
    >
      <Loaded read={read}>
        {(flow) => (
          <div className="flow">
            <Stopped flow={flow} />
            <OpenFlags />
            <WhoDoesWhat />
            <LatestBetween />
            <AloneInShort />
            <RulesInShort />
            {flow.lanes.length === 0 && atWork ? (
              // Who is at work is what the page is about then.
              <p className="muted">
                {t("No work has gone through a workflow yet.")} <Link to="/agents/ready">{t("Choose a ready-made one")}</Link>
              </p>
            ) : flow.lanes.length === 0 ? (
              <Notice title={t("No work has gone through a workflow yet")}>
                <p>{t("A workflow starts work by itself when something happens, such as a new ticket. Once one is on, everything it does is on this page while it happens.")}</p>
                <Link className="button" to="/agents/ready">{t("Choose a ready-made one")}</Link>
              </Notice>
            ) : (
              <Section title={t("What goes through workflows")} folded note={plural(flow.lanes.length, { one: "{n} workflow", other: "{n} workflows" })}>
                <div className="overview">
                  <Numbers flow={flow} />
                  {days > 1 && <Days days={flow.days} />}
                </div>
                {flow.cut && <p className="small muted">{t("There is more than can be counted here, so these numbers are too low. Choose a shorter period.")}</p>}
                <div className="lanes">
                  <div className="lanes-head small muted" aria-hidden="true">
                    <span>{t("Workflow")}</span>
                    {stages.map(([stage, name]) => {
                      // How much ended is above, with how it went.
                      const n = stage === "done" ? 0 : flow.lanes.flatMap((l) => l.items).filter((i) => i.stage === stage).length;
                      return (
                        <span key={stage}>
                          {name} {n > 0 && <strong className="tabular">{number(n)}</strong>}
                        </span>
                      );
                    })}
                  </div>
                  <Lanes lanes={flow.lanes} />
                </div>
              </Section>
            )}
          </div>
        )}
      </Loaded>
      <Dialog open={run !== undefined} label={t("Run")} wide onClose={() => void go("/agents")}>
        {run && <RunInPlace run={run} />}
      </Dialog>
    </AreaPage>
  );
}
