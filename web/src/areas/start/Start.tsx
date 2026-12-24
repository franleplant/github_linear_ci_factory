// What a new organization begins with, and how far it is from its first merged change (NAV-10).
import { Coffee, FolderGit2, Import } from "lucide-react";
import type { ReactNode } from "react";
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { Ops, SampleProject as Sample } from "../../api/ops.gen";
import { t } from "../../text";
import { Act, Loaded, Page, Row, Rows, Section, StatusMark } from "../../ui";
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
  if (state === "ready") return <span className="muted">{t("It is there, see below.")}</span>;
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

function Choice(p: { icon: typeof Import; title: string; about: string; children: ReactNode }) {
  return (
    <li>
      <p.icon aria-hidden="true" />
      <div>
        <h3>{p.title}</h3>
        <p className="muted">{p.about}</p>
      </div>
      <div className="start-do">{p.children}</div>
    </li>
  );
}

function Shown(p: { first: FirstUse }) {
  const { has, sample } = p.first;
  const steps: [boolean, string, string, string][] = [
    [has.team, t("Create a team"), t("Tickets, repositories and channels belong to one."), "/tickets"],
    [has.repository || sample?.state === "ready", t("Have a repository"), t("Create one and push to it, bring one with its tickets, or use the sample."), "/code"],
    [has.provider, t("Connect a model provider"), t("With your own key, for agents that work here. Agents of your own can connect without one."), "/agents/models"],
    [has.agent, t("Add an agent"), t("It takes a ticket and opens a pull request with evidence."), "/agents/new"],
    [has.merged, t("Merge its change"), t("Look at the evidence first, then at the code that matters."), "/pulls"],
  ];
  const next = steps.findIndex(([done]) => !done);
  return (
    <>
      <Section title={t("What do you start with?")}>
        <ul className="start-with">
          <Choice icon={Import} title={t("What you have elsewhere")} about={t("Tickets, repositories, messages and people from the tools you use now. Nothing changes there, and nobody is notified.")}>
            <Link className="button" to="/imports">{t("Import")}</Link>
          </Choice>
          <Choice icon={FolderGit2} title={t("A repository")} about={t("Create one here and push to it with Git, with its whole history.")}>
            <Link className="button" to="/code">{t("Repositories")}</Link>
          </Choice>
          <Choice icon={Coffee} title={t("A sample project")} about={t("A small café with a ticket, an agent's pull request with evidence, a question for you and more. It can be removed again.")}>
            <SampleChoice first={p.first} />
          </Choice>
        </ul>
      </Section>
      {sample?.state === "ready" && (
        <Section title={t("In the sample")} actions={p.first.yours && <Act op="start.remove_sample" input={{}} />}>
          <InSample of={sample} />
        </Section>
      )}
      <Section title={t("To your first merged change")}>
        <ol className="start-steps">
          {steps.map(([done, title, about, to], n) => (
            <li key={title} aria-current={n === next ? "step" : undefined}>
              <StatusMark mark={done ? "done" : "empty"} {...(done ? { tone: "good" as const } : {})}>
                {done ? t("Done") : n === next ? t("Next") : t("Later")}
              </StatusMark>
              <div>
                <Link className="finger" to={to}>{title}</Link>
                <p className="muted">{about}</p>
              </div>
            </li>
          ))}
        </ol>
      </Section>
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
