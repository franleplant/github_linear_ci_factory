// Goals that someone asked to be broken into tickets (TKT-20).
import { Pencil, Split } from "lucide-react";
import { useState } from "react";
import { useNavigate, useParams } from "react-router";
import { useAct, useAll, useRead } from "../../api/client";
import type { Proposal } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Act, By, Facts, Form, FormButton, Loaded, Menu, Notice, ObjectPage, Reference, Row, Rows, Said, Section, SelectField, Side, TextField, Time, Who, toast, useMembers } from "../../ui";
import { NobodyAble, useAble } from "./Give";
import type { InTeam } from "./NewTicket";
import { PlanFields, PlanView, stepsOf, typed, usePlan } from "./plan";
import { ProposalMark, titleOfGoal } from "./state";

type Goal = { ticket?: { id: string; title: string }; project?: { id: string; goal: string } };
export function AskForTickets(p: Goal & { team: string; /** To choose from, where the place does not say. */ teams?: InTeam[]; primary?: boolean }) {
  const go = useNavigate();
  const [team, setTeam] = useState(p.team);
  const { agents, known } = useAble("proposals.write", team);
  const others = [...useMembers().values()].filter((m) => m.active && !agents.some((a) => a.id === m.id));
  return (
    <FormButton
      op="proposals.ask"
      {...(p.ticket ? { label: t("Break it down") } : p.project ? { label: t("Have an agent propose tickets") } : {})}
      icon={<Split aria-hidden="true" />}
      submit={t("Ask for a proposal")}
      primary={p.primary ?? false}
      input={(form) => ({
        team,
        ticket: p.ticket?.id ?? null,
        project: p.project?.id ?? null,
        goal: String(form.get("goal")),
        writer: String(form.get("writer") ?? "") || null,
      })}
      onDone={(made) => void go(`/tickets/proposal/${made.id}`)}
    >
      <p className="muted">{t("An agent proposes linked tickets. You can change them, and nothing is created until you say so.")}</p>
      <TextField name="goal" label={t("What should be true when it is all done")} required autoFocus rows={4} defaultValue={p.ticket?.title ?? p.project?.goal ?? ""} />
      {p.teams && p.teams.length > 1 && <SelectField name="team" label={t("Team")} options={p.teams} defaultValue={team} onChange={setTeam} />}
      <SelectField
        key={agents[0]?.id ?? "nobody"}
        name="writer"
        label={t("Who should propose")}
        defaultValue={agents[0]?.id ?? ""}
        options={[...agents.map((m) => ({ value: m.id, name: m.name })), { value: "", name: t("Anyone") }, ...others.map((m) => ({ value: m.id, name: m.name }))]}
      />
      {known && agents.length === 0 && <NobodyAble about={t("No agent of yours can propose tickets here yet, so nobody starts by itself.")} />}
    </FormButton>
  );
}

export function Proposals(p: { team: string }) {
  const open = useAll("proposals.list", { team: p.team });
  const over = useAll("proposals.list", { team: p.team, over: true });
  const rows = (all: Proposal[], label: string) => (
    <Rows label={label}>
      {all.map((x) => (
        <Row
          key={x.id}
          title={titleOfGoal(x.goal)}
          to={`/tickets/proposal/${x.id}`}
          meta={x.changes.length > 0 && plural(stepsOf(x.changes).length, { one: "{n} ticket", other: "{n} tickets" })}
          status={<ProposalMark state={x.state} />}
        />
      ))}
    </Rows>
  );
  return (
    <>
      <Loaded read={open}>
        {(r) =>
          r.items.length ? (
            rows(r.items, t("Proposals"))
          ) : (
            <Notice title={t("No open proposals")}>
              <p>{t("Say what you want to be true, and an agent proposes the tickets that lead there. Nothing is created until you have looked.")}</p>
            </Notice>
          )
        }
      </Loaded>
      {(over.data?.items.length ?? 0) > 0 && <Section title={t("Earlier")}>{rows(over.data?.items ?? [], t("Earlier"))}</Section>}
    </>
  );
}

function Write(p: { proposal: Proposal; version?: number; onDone: () => void }) {
  const [steps, setSteps] = usePlan(p.proposal.changes);
  return (
    <Form
      op="proposals.write"
      submit={t("Save")}
      input={(form) => ({ proposal: p.proposal.id, changes: typed(steps, form), remarks: String(form.get("remarks") ?? "") })}
      onDone={p.onDone}
      onCancel={p.onDone}
    >
      <PlanFields steps={steps} onChange={setSteps} />
      <TextField name="remarks" label={t("What to know when judging it")} hint={t("Such as what was left out, and why.")} rows={3} defaultValue={p.proposal.remarks} />
    </Form>
  );
}

/** An agent is at it, and this is where to watch it. */
const Working = (p: { run: string; agent: string | null | undefined }) => (
  <span className="ticket-meta">
    {p.agent && <Who id={p.agent} />}
    <span>{p.agent ? t("is writing it. It appears here by itself.") : t("An agent is writing it. It appears here by itself.")}</span>
    <Reference subject={`run:${p.run}`} />
  </span>
);

export function OneProposal() {
  const { id = "" } = useParams();
  const read = useRead("proposals.get", { proposal: id });
  const [writing, setWriting] = useState(false);
  const go = useNavigate();
  const { agents } = useAble("tickets.claim", read.data?.team ?? "");
  const create = useAct("proposals.create");
  return (
    <Loaded read={read}>
      {(x) => {
        const steps = stepsOf(x.changes);
        const open = x.state === "asked" || x.state === "written";
        const done = () => x.project && void go(`/plans/p/${x.project}`);
        return (
          <ObjectPage
            subject={`proposal:${x.id}`}
            title={titleOfGoal(x.goal)}
            crumbs={[
              { name: t("Tickets"), to: "/tickets" },
              { name: t("Proposals"), to: `/tickets/${x.team}/proposals` },
            ]}
            status={<ProposalMark state={x.state} />}
            facts={steps.length > 0 && <span>{plural(steps.length, { one: "{n} ticket", other: "{n} tickets" })}</span>}
            actions={
              !writing &&
              (x.state === "written" ? (
                <>
                  {agents.length > 0 && (
                    <Menu
                      label={t("Create these tickets and give them to an agent")}
                      button={t("Create and give to")}
                      choices={agents.map((a) => ({ name: a.name, run: () => create.mutate({ proposal: x.id, give_to: a.id }, { onSuccess: done, onError: (e) => toast({ text: e.refusal.message, problem: true }) }) }))}
                    />
                  )}
                  <Act op="proposals.create" input={{ proposal: x.id }} label={t("Create these tickets")} primary onDone={done} />
                </>
              ) : null)
            }
            more={
              open &&
              !writing && (
                <>
                  <button type="button" className="button" onClick={() => setWriting(true)}>
                    <Pencil aria-hidden="true" />
                    {x.state === "asked" ? t("Write it yourself") : t("Change it")}
                  </button>
                  <Act op="proposals.drop" input={{ proposal: x.id }} />
                </>
              )
            }
            side={
              <Side title={t("Details")}>
                <Facts
                  facts={[
                    [t("Asked by"), <By key="by" of={x.asked_by} />],
                    [t("Asked"), <Time key="at" at={x.asked_at} />],
                    ...(x.writer && x.written_by?.member !== x.writer ? [[t("To be written by"), <Who key="to" id={x.writer} />] as [string, React.ReactNode]] : []),
                    ...(x.written_by ? [[t("Written by"), <By key="who" of={x.written_by} />] as [string, React.ReactNode]] : []),
                    ...(x.run ? [[t("Run"), <Reference key="run" subject={`run:${x.run}`} />] as [string, React.ReactNode]] : []),
                    ...(x.project ? [[t("Project"), <Reference key="p" subject={`project:${x.project}`} />] as [string, React.ReactNode]] : []),
                    ...(x.ticket ? [[t("Breaks up"), <Reference key="t" subject={`ticket:${x.ticket}`} />] as [string, React.ReactNode]] : []),
                  ]}
                />
              </Side>
            }
          >
            {x.goal.trim() !== titleOfGoal(x.goal) && <Said text={x.goal} />}
            {x.state === "asked" && !writing && (
              <Notice title={x.not_started ? t("The agent could not start") : t("Nobody has proposed anything yet")}>
                <p dir="auto">{x.not_started ? x.not_started : x.run ? <Working run={x.run} agent={x.writer} /> : x.writer ? t("Whoever you asked has been told. The proposal appears here by itself.") : t("Any agent of the team can propose, and so can you. It appears here by itself.")}</p>
              </Notice>
            )}
            {writing && open ? (
              <Write proposal={x} onDone={() => setWriting(false)} />
            ) : (
              <>
                {x.remarks && (
                  <Section title={t("What to know when judging it")}>
                    <Said text={x.remarks} />
                  </Section>
                )}
                {x.state === "created" ? (
                  <Section title={t("What it became")}>
                    <ul className="plain">
                      {x.tickets.map((id) => (
                        <li key={id}>
                          <Reference subject={`ticket:${id}`} />
                        </li>
                      ))}
                    </ul>
                  </Section>
                ) : (
                  steps.length > 0 && (
                    <Section title={t("Proposed tickets")}>
                      <PlanView steps={steps} />
                    </Section>
                  )
                )}
              </>
            )}
          </ObjectPage>
        );
      }}
    </Loaded>
  );
}
