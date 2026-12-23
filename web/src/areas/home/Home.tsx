// What needs someone now, whoever is held up first (NAV-2). The server decides the order. Rows
// under one heading hold up the same: people, agents, other work, or nobody.
import { Bot, CircleHelp } from "lucide-react";
import type { ReactNode } from "react";
import { Link, Navigate } from "react-router";
import { useRead } from "../../api/client";
import type { AgentNow, Need, Ops } from "../../api/ops.gen";
import { fromServer, plural, t } from "../../text";
import { Day, Loaded, Notice, Page, Rows, Section, StatusMark, Tag, Time, Who, useKind, useMembers } from "../../ui";
import "./home.css";

const headings = () => ({
  people: t("People wait for you"),
  agents: t("Agents wait for you"),
  work: t("Other work waits for this"),
  nobody: t("Yours, and holding nobody up"),
});
type Now = Ops["home.show"]["output"];
type Held = keyof ReturnType<typeof headings>;

function Title(p: { about: string; title: string | null | undefined }) {
  const { kind, id } = useKind(p.about);
  const title = (
    <span className="name" dir="auto">
      {p.title ?? id}
    </span>
  );
  return kind ? (
    <Link className="row-main" to={kind.to(id)}>
      {title}
    </Link>
  ) : (
    <span className="row-main">{title}</span>
  );
}
function Line(p: { about: string; title: string | null | undefined; what: string; more?: ReactNode; end?: ReactNode; since: number }) {
  const { kind } = useKind(p.about);
  const Icon = kind?.icon ?? CircleHelp;
  return (
    <li className="row home-row">
      <Icon aria-label={kind?.name} className="home-kind" />
      <div className="home-main">
        <Title about={p.about} title={p.title} />
        <p className="home-what">
          <span dir="auto">{fromServer(p.what)}</span>
          {p.more}
        </p>
      </div>
      <span className="row-end">
        {p.end}
        <span className="meta">
          <Time at={p.since} />
        </span>
      </span>
    </li>
  );
}

const SHOWN = 3;
function NeedRow(p: { need: Need }) {
  const { need } = p;
  const more = need.holds_up.length - SHOWN;
  return (
    <Line
      about={need.about}
      title={need.title}
      what={need.what}
      since={need.since}
      more={
        <>
          {need.holds_up.slice(0, SHOWN).map((m) => (
            <Who key={m} id={m} />
          ))}
          {more > 0 && <span>{plural(more, { one: "and {n} more", other: "and {n} more" })}</span>}
          {need.work > 0 && <span>{plural(need.work, { one: "{n} ticket waits for it", other: "{n} tickets wait for it" })}</span>}
        </>
      }
      end={
        <>
          {need.urgent && (
            <StatusMark mark="warn" tone="bad">
              {t("Urgent")}
            </StatusMark>
          )}
          {need.due && (
            <Tag>
              {t("Due")} <Day day={need.due} />
            </Tag>
          )}
        </>
      }
    />
  );
}

function Needs(p: { home: Now }) {
  const members = useMembers();
  const { needs, more } = p.home;
  const held = (n: Need): Held => {
    if (n.holds_up.some((m) => members.get(m)?.kind !== "agent")) return "people";
    if (n.holds_up.length) return "agents";
    return n.work > 0 ? "work" : "nobody";
  };
  const all = headings();
  return (
    <>
      {(Object.keys(all) as Held[]).map((h) => {
        const rows = needs.filter((n) => held(n) === h);
        return (
          rows.length > 0 && (
            <Section key={h} title={all[h]}>
              <Rows label={all[h]}>
                {rows.map((n) => (
                  <NeedRow key={`${n.about} ${n.kind}`} need={n} />
                ))}
              </Rows>
            </Section>
          )
        );
      })}
      {more > 0 && <p className="muted">{plural(more, { one: "{n} more needs you after these.", other: "{n} more need you after these." })}</p>}
    </>
  );
}

function Agent(p: { now: AgentNow }) {
  return (
    <li className="home-agent">
      <h3>
        <Who id={p.now.agent} />
        {p.now.work.length === 0 && <span className="muted small">{t("Doing nothing right now")}</span>}
      </h3>
      {p.now.work.length > 0 && (
        <Rows label={t("What it is doing")}>
          {p.now.work.map((w) => (
            <Line
              key={w.about}
              about={w.about}
              title={w.title}
              what={w.what}
              since={w.since}
              end={
                w.stuck && (
                  <StatusMark mark="paused" tone="wait">
                    {t("Stuck")}
                  </StatusMark>
                )
              }
            />
          ))}
        </Rows>
      )}
    </li>
  );
}

export function Home() {
  const read = useRead("home.show", {});
  const teams = useRead("access.teams", {});
  // Nothing was set up yet, and that starts with a team.
  if (teams.data?.items.length === 0) return <Navigate to="/tickets" replace />;
  return (
    <Page title={t("Home")}>
      <Loaded read={read}>
        {(home) => (
          <div className="home">
            {home.needs.length > 0 ? (
              <Needs home={home} />
            ) : (
              <Notice title={t("Nobody waits for you")}>
                <p>
                  {t("Decisions, reviews and tickets that need you appear here, whoever is held up first.")} <Link to="/tickets">{t("Find something to work on")}</Link>
                </p>
              </Notice>
            )}
            {home.agents.length > 0 && (
              <Section title={t("Your agents")} actions={<Bot aria-hidden="true" className="home-kind" />}>
                <ul className="home-agents">
                  {home.agents.map((a) => (
                    <Agent key={a.agent} now={a} />
                  ))}
                </ul>
              </Section>
            )}
          </div>
        )}
      </Loaded>
    </Page>
  );
}
