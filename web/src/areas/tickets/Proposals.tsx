// Goals that someone asked to be broken into tickets (TKT-20).
import { Pencil, Split } from "lucide-react";
import { useState } from "react";
import { useNavigate, useParams } from "react-router";
import { useRead } from "../../api/client";
import type { Proposal, ProposalState } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Act, Facts, Form, FormButton, Loaded, type Mark, Notice, ObjectPage, Reference, Row, Rows, Said, Section, SelectField, Side, StatusMark, TextField, Time, type Tone, Who, useMembers } from "../../ui";
import { PlanFields, PlanView, stepsOf, typed, usePlan } from "./plan";

const states: Record<ProposalState, { mark: Mark; name: string; tone?: Tone }> = {
  asked: { mark: "dashed", name: t("Waiting for a proposal"), tone: "wait" },
  written: { mark: "half", name: t("Ready to look at"), tone: "active" },
  created: { mark: "done", name: t("Created"), tone: "good" },
  dropped: { mark: "crossed", name: t("Dropped") },
};
export function ProposalMark(p: { state: ProposalState }) {
  const { mark, name, tone } = states[p.state];
  return (
    <StatusMark mark={mark} {...(tone ? { tone } : {})}>
      {name}
    </StatusMark>
  );
}
/** The first line of the goal is its title. */
export const titleOfGoal = (goal: string): string => goal.trim().split("\n")[0]?.slice(0, 200) ?? "";

export function AskForTickets(p: { team: string; ticket?: { id: string; title: string }; primary?: boolean }) {
  const go = useNavigate();
  const agents = [...useMembers().values()].filter((m) => m.kind === "agent" && m.active);
  return (
    <FormButton
      op="proposals.ask"
      icon={<Split aria-hidden="true" />}
      submit={t("Ask for a proposal")}
      primary={p.primary ?? false}
      input={(form) => ({
        team: p.team,
        ticket: p.ticket?.id ?? null,
        goal: String(form.get("goal")),
        writer: String(form.get("writer") ?? "") || null,
      })}
      onDone={(made) => void go(`/tickets/proposal/${made.id}`)}
    >
      <p className="muted">{t("An agent proposes linked tickets. You can change them, and nothing is created until you say so.")}</p>
      <TextField name="goal" label={t("What should be true when it is all done")} required autoFocus rows={4} defaultValue={p.ticket?.title ?? ""} />
      <SelectField name="writer" label={t("Who should propose")} defaultValue="" options={[{ value: "", name: t("Anyone") }, ...agents.map((m) => ({ value: m.id, name: m.name }))]} />
    </FormButton>
  );
}

export function Proposals(p: { team: string }) {
  const open = useRead("proposals.list", { team: p.team });
  const over = useRead("proposals.list", { team: p.team, over: true });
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

export function OneProposal() {
  const { id = "" } = useParams();
  const read = useRead("proposals.get", { proposal: id });
  const [writing, setWriting] = useState(false);
  return (
    <Loaded read={read}>
      {(x) => {
        const steps = stepsOf(x.changes);
        const open = x.state === "asked" || x.state === "written";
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
              open &&
              !writing && (
                <>
                  <button type="button" className="button" onClick={() => setWriting(true)}>
                    <Pencil aria-hidden="true" />
                    {x.state === "asked" ? t("Write it yourself") : t("Change it")}
                  </button>
                  <Act op="proposals.drop" input={{ proposal: x.id }} />
                  {x.state === "written" && <Act op="proposals.create" input={{ proposal: x.id }} label={t("Create these tickets")} primary />}
                </>
              )
            }
            side={
              <Side title={t("Details")}>
                <Facts
                  facts={[
                    [t("Asked by"), <Who key="by" id={x.asked_by} />],
                    [t("Asked"), <Time key="at" at={x.asked_at} />],
                    ...(x.writer ? [[t("To be written by"), <Who key="to" id={x.writer} />] as [string, React.ReactNode]] : []),
                    ...(x.written_by ? [[t("Written by"), <Who key="who" id={x.written_by} />] as [string, React.ReactNode]] : []),
                    ...(x.ticket ? [[t("Breaks up"), <Reference key="t" subject={`ticket:${x.ticket}`} />] as [string, React.ReactNode]] : []),
                  ]}
                />
              </Side>
            }
          >
            {x.goal.trim() !== titleOfGoal(x.goal) && <Said text={x.goal} />}
            {x.state === "asked" && !writing && (
              <Notice title={t("Nobody has proposed anything yet")}>
                <p>{x.writer ? t("Whoever you asked has been told. The proposal appears here by itself.") : t("Any agent of the team can propose, and so can you. It appears here by itself.")}</p>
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
