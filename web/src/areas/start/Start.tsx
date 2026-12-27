// What a new organization begins with, and how far it is from its first merged change (NAV-10).
import type { ReactNode } from "react";
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { Ops, SampleProject as Sample } from "../../api/ops.gen";
import { t } from "../../text";
import { Act, Loaded, Page, Reference, Row, Rows, Section, StatusMark } from "../../ui";
import { usePrefs } from "../../ui/prefs";
import { workflows } from "../code/links";
import { NewTicket } from "../tickets/NewTicket";
import "./start.css";

type FirstUse = Ops["start.get"]["output"];
const moving = (s: Sample | null | undefined): boolean => s?.state === "making" || s?.state === "removing";

/** Everything in the sample, by area, each with what is worth a look there. */
function InSample(p: { of: Sample }) {
  const { made } = p.of;
  const all: [string, string, string | undefined, (id: string) => string][] = [
    [t("The agent's pull request"), t("It leads with its evidence. Review it and merge it."), made.pull, (id) => `/pulls/${id}`],
    [t("The ticket it closes"), t("With what has to hold, who took it, and what waits on it."), made.ticket, (id) => `/tickets/t/${id}`],
    [t("A question for you"), t("The agent asks, with options and a recommendation. It waits under Now too."), made.decision, (id) => `/chat/d/${id}`],
    [t("The channel"), t("Where people and the agent speak about the work."), made.channel, (id) => `/chat/c/${id}`],
    [t("The project"), t("Its goal, milestones and tickets."), made.project, (id) => `/plans/p/${id}`],
    [t("The code"), t("A small till, with tests that run in Node."), made.repo_name, (id) => `/code/${id}`],
    [t("A workflow"), t("It runs the tests on each change. It is off until a machine is attached."), made.workflow, (id) => `/workflows/w/${id}`],
    [t("A document"), t("How orders work, and what comes next."), made.document, (id) => `/docs/d/${id}`],
  ];
  return (
    <Rows label={t("In the sample")}>
      {all.map(([title, meta, id, to]) => id && <Row key={title} to={to(id)} title={title} meta={meta} />)}
    </Rows>
  );
}

function SampleChoice(p: { first: FirstUse }) {
  const { sample, yours } = p.first;
  const state = sample?.state;
  if (moving(sample))
    return (
      <StatusMark mark="half" tone="active">
        {state === "making" ? t("It is being made. This takes a few seconds.") : t("It is being removed.")}
      </StatusMark>
    );
  return (
    <>
      {typeof state === "object" && (
        <StatusMark mark="failed" tone="bad">
          {t("It could not be finished:")} {state.failed.why}
        </StatusMark>
      )}
      {yours ? <Act op="start.make_sample" input={{}} /> : <span className="muted">{t("Someone who manages the organization can make it.")}</span>}
    </>
  );
}

type Step = { done: boolean; title: string; about: string; to: string; does: ReactNode };

/** All that is between nothing and the first merged change. Each step leads to where it is done. */
function useSteps(first: FirstUse): Step[] {
  const { has, sample } = first;
  const go = (to: string, name: string) => <Link className="button primary" to={to}>{name}</Link>;
  const tests = has.code ? workflows(has.code) : "/workflows/all";
  const begun = has.run !== null && has.run !== undefined;
  return [
    {
      done: has.repository || sample?.state === "ready",
      title: t("Bring your code"),
      about: t("From GitHub or GitLab, with its history, tickets and pull requests. Nothing changes there, and nobody is notified. Or push to a new repository."),
      to: "/code",
      does: (
        <>
          <Link className="button primary" to="/imports?from=github">{t("Import")}</Link>
          <Link className="button" to="/code">{t("Create a repository")}</Link>
        </>
      ),
    },
    ...(has.to_accept
      ? [
          {
            done: false,
            title: t("Say whether agents can rely on it"),
            about: t("What was imported counts as written by outsiders. An agent that reads it can change nothing after that, until someone accepts it."),
            to: `/imports/${has.to_accept}`,
            does: go(`/imports/${has.to_accept}`, t("Decide")),
          },
        ]
      : []),
    { done: has.provider, title: t("Connect a model"), about: t("With your own key, for agents that work here. Agents of your own can connect without one."), to: "/agents/models", does: go("/agents/models", t("Connect a model")) },
    { done: has.machine === true, title: t("Attach a machine"), about: t("Tests and agents run there, each in a container of its own. Until one is there, they wait."), to: "/workflows/machines", does: go("/workflows/machines", t("Attach a machine")) },
    { done: has.checks === true, title: t("Test each change"), about: t("Its files say how it is tested. What passes is the evidence that a change leads with."), to: tests, does: go(tests, t("Set up checks")) },
    // An import makes one. Whoever began with a repository of their own has none yet.
    ...(has.repository && !has.team ? [{ done: false, title: t("Create a team"), about: t("Tickets belong to a team, and agents get theirs from one."), to: "/tickets", does: go("/tickets", t("Create a team")) }] : []),
    { done: has.builder !== null && has.builder !== undefined, title: t("Add an agent"), about: t("Builder takes a ticket and opens a pull request with evidence. You can change how it works."), to: "/agents/ready", does: go("/agents/ready?add=ticket-to-pull", t("Add Builder")) },
    { done: begun, title: t("Give it a ticket"), about: t("It begins at once. Something small is best, with a line on what has to be true when it is done."), to: "/tickets", does: has.builder ? <TicketFor agent={has.builder} /> : go("/tickets", t("Tickets")) },
    {
      done: has.merged_from_agent === true,
      title: t("Merge its change"),
      about: t("Look at the evidence first, then at the code that matters."),
      to: has.pull ? `/pulls/${has.pull}` : "/pulls",
      does: has.pull ? go(`/pulls/${has.pull}`, t("Review")) : begun && has.run ? <Reference subject={`run:${has.run}`} /> : go("/pulls", t("Pull requests")),
    },
  ];
}

function TicketFor(p: { agent: string }) {
  // The first page of teams is enough here, because someone who begins has one or two.
  const team = useRead("access.teams", {}).data?.items[0]?.scope.slice("team:".length);
  return (
    <>
      {team && <NewTicket team={team} to={p.agent} primary stay />}
      <Link className="button" to="/tickets">{t("Give it one of yours")}</Link>
    </>
  );
}

function Shown(p: { first: FirstUse }) {
  const { has, sample } = p.first;
  const { full } = usePrefs();
  const steps = useSteps(p.first);
  const next = steps.findIndex((s) => !s.done);
  return (
    <>
      <Section title={t("To the first change by an agent")}>
        <ol className="start-steps">
          {steps.map((s, n) => (
            <li key={s.title} aria-current={n === next ? "step" : undefined}>
              <StatusMark mark={s.done ? "done" : "empty"} {...(s.done ? { tone: "good" as const } : {})}>
                {s.done ? t("Done") : n === next ? t("Next") : t("Later")}
              </StatusMark>
              <div>
                <Link className="finger" to={s.to}>{s.title}</Link>
                {(n === next || (full && !s.done)) && <p className="muted">{s.about}</p>}
              </div>
              {n === next && <div className="start-do">{s.does}</div>}
            </li>
          ))}
        </ol>
      </Section>
      <Section title={t("What else can come along")}>
        <Rows label={t("What else can come along")}>
          {!has.others && <Row to="/members?invite" title={t("People")} meta={t("Invite them first, so that what they wrote elsewhere carries their name here.")} />}
          <Row to="/imports?from=linear" title={t("Tickets from Linear or Jira")} meta={t("With their projects, comments and links.")} />
          <Row to="/imports?from=slack" title={t("Channels from Slack")} meta={t("Private ones come only if everyone in them is here.")} />
        </Rows>
      </Section>
      {sample?.state === "ready" ? (
        <Section title={t("In the sample")} actions={p.first.yours && <Act op="start.remove_sample" input={{}} />}>
          <InSample of={sample} />
        </Section>
      ) : next < 0 && !sample ? null : (
        <Section title={t("Look around first")}>
          <div className="start-sample">
            <p className="muted">{t("A small café with a ticket, an agent's pull request with evidence, a question for you and more. It can be removed again.")}</p>
            <SampleChoice first={p.first} />
          </div>
        </Section>
      )}
    </>
  );
}

export function Start() {
  const read = useRead("start.get", {}, true, (f) => moving(f.sample));
  return (
    <Page title={t("First steps")}>
      <Loaded read={read}>{(first) => <Shown first={first} />}</Loaded>
    </Page>
  );
}
