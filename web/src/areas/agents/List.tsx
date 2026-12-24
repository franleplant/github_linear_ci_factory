// The agents there are, and the page of one.
import { Pause, Pencil, Plus } from "lucide-react";
import { useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { useRead } from "../../api/client";
import type { AgentDefinition, Member, Ops, Scope } from "../../api/ops.gen";
import { t } from "../../text";
import { Act, Avatar, By, Facts, FormButton, Loaded, Notice, ObjectPage, Row, Rows, Said, Section, SelectField, Side, StatusMark, Tag, TextField, Time, Who, useNames, usePlaces } from "../../ui";
import { AreaPage } from "./Agents";
import { Comparisons } from "./Compare";
import { effortNames, levelNames } from "./Editor";
import { Improve } from "./Improve";
import { Memory } from "./Memory";
import { Quality } from "./Quality";
import { toolName } from "./tools";

type AgentPage = Ops["agents.get"]["output"];

function Sponsor(p: { member: Member }) {
  const s = p.member.sponsor;
  if (!s) return t("Nobody");
  return "member" in s ? <Who id={s.member} /> : t("The {team} team", { team: s.team });
}

export function AgentList() {
  const read = useRead("agents.list", {});
  const name = useNames();
  return (
    <AreaPage
      at="/agents/all"
      actions={
        <Link to="/agents/new" className="button primary">
          <Plus aria-hidden="true" />
          {t("New agent")}
        </Link>
      }
    >
      <Loaded
        read={read}
        empty={(x) =>
          x.items.length === 0 && (
            <Notice title={t("There are no agents yet")}>
              <p>{t("An agent has instructions, a model to think with, and only the access you give it. Workflows hand it work.")}</p>
            </Notice>
          )
        }
      >
        {(x) => (
          <>
            {!x.can_think && (
              <Notice title={t("Agents have no model to think with yet")}>
                <p>{t("You can describe agents already. They start to work once a model is connected.")}</p>
                <Link to="/agents/models" className="button">
                  {t("Connect a model")}
                </Link>
              </Notice>
            )}
            <Rows label={t("Agents")}>
              {x.items.map((a) => (
                <Row
                  key={a.member.id}
                  to={`/agents/a/${a.member.id}`}
                  lead={<Avatar member={a.member} />}
                  title={a.member.name}
                  meta={a.about ? <span dir="auto">{a.about}</span> : (a.member.sponsor && "member" in a.member.sponsor ? t("Answered for by {name}", { name: name(a.member.sponsor.member) }) : undefined)}
                  status={
                    a.paused ? (
                      <StatusMark mark="paused" tone="wait">{t("Paused")}</StatusMark>
                    ) : (
                      a.outside && <span className="muted small">{t("Works elsewhere")}</span>
                    )
                  }
                />
              ))}
            </Rows>
          </>
        )}
      </Loaded>
    </AreaPage>
  );
}

/** What a place is called, by its scope. */
function usePlaceName(): (s: Scope) => string {
  const known = usePlaces();
  return (s) => (s === "org" ? t("The organization") : (known.find((x) => x.value === s)?.name ?? s.slice(s.indexOf(":") + 1)));
}
function May(p: { d: AgentDefinition }) {
  const placeName = usePlaceName();
  const { may = {}, tools = [] } = p.d;
  const places = (["read", "write", "manage"] as const).flatMap((level) => (may[level] ?? []).map((s) => ({ s, level })));
  return (
    <Section title={t("What it may do")}>
      {tools.length === 0 ? (
        <p className="muted">{t("It can use nothing in Plumbline. It only answers with what it was given.")}</p>
      ) : (
        <ul className="may">
          {tools.map((x) => (
            <li key={x}>{toolName(x)}</li>
          ))}
        </ul>
      )}
      {places.length > 0 && (
        <ul className="may">
          {places.map(({ s, level }) => (
            <li key={`${level} ${s}`}>
              <bdi>{placeName(s)}</bdi> <span className="muted small">{levelNames[level]}</span>
            </li>
          ))}
        </ul>
      )}
      <p className="small muted">{t("In a workflow it is also held to what the workflow, whoever owns that, and whoever asked for the work can do.")}</p>
    </Section>
  );
}

/** Work for it alone, without a workflow around it. */
function Assign(p: { agent: string; d: AgentDefinition }) {
  const go = useNavigate();
  const placeName = usePlaceName();
  const places = [...new Set([...(p.d.may?.manage ?? []), ...(p.d.may?.write ?? []), ...(p.d.may?.read ?? [])])];
  if (places.length === 0) return null;
  const options = places.map((s) => ({ value: s, name: placeName(s) }));
  return (
    <FormButton
      op="agents.assign"
      primary
      submit={t("Start")}
      input={(form) => ({ agent: p.agent, task: String(form.get("task")), place: String(form.get("place")) as Scope, ...(form.get("dollars") ? { dollars: Number(form.get("dollars")) } : {}) })}
      onDone={(run) => void go(`/agents/run/${run.id}`)}
    >
      <TextField name="task" label={t("What should it do?")} hint={t("It works on its own and reports back, so say everything it needs to know.")} rows={5} required autoFocus />
      <SelectField name="place" label={t("For")} options={options} />
      <TextField name="dollars" type="number" label={t("The most it may cost, in dollars")} hint={t("What the agent allows, if left empty.")} />
    </FormButton>
  );
}

/** Who added it or changed what it is, what follows from that, and how a person ends it (CODE-18). */
function AddedBy(p: { page: AgentPage }) {
  const { member, agent, tree } = p.page;
  const places = usePlaces();
  if (tree.by.length === 0) return null;
  return (
    <div className="notice boxed" role="status">
      <strong>{t("Added or changed by an agent, and no person has taken it over since")}</strong>
      <p className="who-list">
        {tree.by.map((id) => (
          <Who key={id} id={id} />
        ))}
      </p>
      <p>
        {tree.held_by ? (
          <>
            {t("It is paused, because this agent is paused or gone:")} <Who id={tree.held_by} />
          </>
        ) : (
          t("It can do no more than each of them may, spends from their budgets too, and pauses when one of them does.")
        )}
      </p>
      {tree.can_take_over && (
        <div className="actions">
          <FormButton op="agents.take_over" editing={`agent:${member.id}`} input={() => ({ agent: member.id, ...(agent ? { version: agent.version } : {}) })}>
            <p>{t("You agree with all of it as it is now. It no longer depends on those agents, and can do at most what you can do at this moment.")}</p>
            {tree.beyond_you.length > 0 && <p>{t("It could do less here than now, because you may not do as much: {places}.", { places: tree.beyond_you.map((b) => places.find((x) => x.value === b)?.name ?? b).join(", ") })}</p>}
          </FormButton>
        </div>
      )}
    </div>
  );
}

/** Everything that holds it. It goes on when all of it is over. */
function Holds(p: { page: AgentPage }) {
  const { member, holds, can_pause } = p.page;
  if (holds.length === 0) return null;
  return (
    <Notice title={t("Paused")}>
      <ul className="plain">
        {holds.map((h) => (
          <li key={h.cause}>
            <bdi>{h.why}</bdi>{" "}
            <span className="small muted">
              <By of={h.by} /> <Time at={h.at} />
            </span>
          </li>
        ))}
      </ul>
      {can_pause && holds.some((h) => h.cause.startsWith("hand:")) && <Act op="agents.resume" input={{ agent: member.id }} />}
    </Notice>
  );
}

/** What it added or changed itself, which pauses with it. */
function Added(p: { page: AgentPage }) {
  const { agents, workflows } = p.page.tree;
  const name = useNames();
  if (agents.length + workflows.length === 0) return null;
  return (
    <Section title={t("What it added")}>
      <p className="muted">{t("This pauses when the agent does, and spends from its budget too.")}</p>
      <Rows label={t("What it added")}>
        {agents.map((id) => (
          <Row key={id} to={`/agents/a/${id}`} title={name(id)} />
        ))}
        {workflows.map((w) => (
          <Row key={w.id} to={`/workflows/w/${w.id}`} title={w.name} />
        ))}
      </Rows>
    </Section>
  );
}

export function OneAgent() {
  const { id = "" } = useParams();
  const go = useNavigate();
  const [version, setVersion] = useState<number>();
  const read = useRead("agents.get", { agent: id, ...(version ? { version } : {}) });
  const versions = useRead("agents.versions", { agent: id }).data?.items ?? [];
  return (
    <Loaded read={read}>
      {(x) => {
        const d = x.agent?.definition;
        return (
          <ObjectPage
            subject={`agent:${id}`}
            title={x.member.name}
            crumbs={[{ name: t("Agents"), to: "/agents/all" }]}
            status={x.paused ? <StatusMark mark="paused" tone="wait">{x.tree.held_by || x.holds.length > 0 ? t("Paused") : t("Paused, nobody answers for it")}</StatusMark> : <StatusMark mark="done" tone="good">{t("Ready to work")}</StatusMark>}
            facts={!d && <Tag>{t("Works elsewhere")}</Tag>}
            actions={
              (d || x.can_pause) && (
                <>
                  {x.can_pause && (
                    <FormButton op="agents.pause" icon={<Pause aria-hidden="true" />} label={t("Pause")} submit={t("Pause")} input={(form) => ({ agent: id, why: String(form.get("why")) })}>
                      <p>{d ? t("It starts nothing new, and its runs wait. So does all that it added.") : t("It can do nothing here until you let it go on. Its own program does not stop.")}</p>
                      <TextField name="why" label={t("Why")} hint={t("Whoever wonders why it does nothing reads it.")} rows={2} required autoFocus />
                    </FormButton>
                  )}
                  {d && x.can_change && (
                    <button type="button" className="button" onClick={() => void go(`/agents/a/${id}/edit`)}>
                      <Pencil aria-hidden="true" />
                      {t("Edit agent")}
                    </button>
                  )}
                  {d && !x.paused && <Assign agent={id} d={d} />}
                </>
              )
            }
            side={
              <>
                <Side title={t("Details")}>
                  <Facts
                    facts={[
                      [t("Answered for by"), <Sponsor key="sponsor" member={x.member} />],
                      ...(d
                        ? ([
                            [t("Model"), d.model ? <span key="model" className="mono">{d.model}</span> : t("The first one connected")],
                            [t("If that does not answer"), d.fallback ? <span key="fallback" className="mono">{d.fallback}</span> : t("It stops")],
                            [t("Thinks"), effortNames[d.effort ?? "medium"]],
                            ...(d.helpers?.length ? [[t("Can ask"), <bdi key="helpers">{d.helpers.join(", ")}</bdi>]] : []),
                            [t("One task"), d.limits?.dollars != null ? t("at most {n} dollars", { n: d.limits.dollars }) : t("as the workflow allows")],
                            [t("30 days"), d.limits?.dollars_a_month != null ? t("at most {n} dollars", { n: d.limits.dollars_a_month }) : t("no limit of its own")],
                          ] as [string, React.ReactNode][])
                        : []),
                    ]}
                  />
                </Side>
                {versions.length > 0 && (
                  <Side title={t("Versions")}>
                    <ul className="plain">
                      {versions.map((v, i) => (
                        <li key={v.number}>
                          <button type="button" className="inline-choice" aria-pressed={(version ?? versions[0]?.number) === v.number} onClick={() => setVersion(i === 0 ? undefined : v.number)}>
                            {t("Version {n}", { n: v.number })}
                          </button>{" "}
                          <span className="small muted">
                            <By of={v.by} /> <Time at={v.at} />
                          </span>
                        </li>
                      ))}
                    </ul>
                  </Side>
                )}
              </>
            }
          >
            {version !== undefined && <Notice title={t("This is an earlier version")}>{t("The agent works by the latest one. To go back to this one, edit the agent and save this text again.")}</Notice>}
            {version === undefined && <Holds page={x} />}
            {version === undefined && <AddedBy page={x} />}
            {d ? (
              <>
                {d.about && <p dir="auto">{d.about}</p>}
                <Section title={t("Instructions")}>
                  <Said text={d.instructions ?? ""} />
                </Section>
                <May d={d} />
                <Added page={x} />
                <Quality agent={id} />
                {x.can_change && !x.paused && <Improve agent={id} />}
                <Comparisons agent={id} versions={versions.map((v) => v.number)} />
                <Memory agent={id} name={x.member.name} on={d.memory ?? false} />
                {x.text && (
                  <details>
                    <summary>{t("As text")}</summary>
                    <pre dir="ltr" className="source">{x.text}</pre>
                  </details>
                )}
              </>
            ) : (
              <>
                <p>{t("Plumbline does not run this agent. It works in its own program, joins with an access token, and can only do what it was given access to.")}</p>
                <Added page={x} />
              </>
            )}
          </ObjectPage>
        );
      }}
    </Loaded>
  );
}
