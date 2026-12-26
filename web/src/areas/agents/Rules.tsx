// Every rule that people set for others, why it is there and which person agreed (FAC-28). What agents
// propose waits at the top until a person agrees to exactly that text.
import { Plus } from "lucide-react";
import { Link, useNavigate, useParams } from "react-router";
import { useAll, useRead } from "../../api/client";
import type { ProposalOut, RuleOut, RuleReads } from "../../api/ops.gen";
import { fromServer, plural, t } from "../../text";
import { Act, By, Facts, FormButton, Loaded, Menu, Page, Reference, Rows, Said, Section, StatusMark, TextField, Time, Who } from "../../ui";
import { AreaPage } from "./AreaPage";
import { AllCorrections } from "./Corrections";

const page = (id: string) => `/agents/rule/${encodeURIComponent(id)}`;

/** What changes: the sentences that come, those that go, and how many stay as they are. */
function Changes(p: { now?: RuleReads | null | undefined; reads: RuleReads }) {
  const before = p.now?.says ?? [];
  const come = p.reads.says.filter((x) => !before.includes(x));
  const go = before.filter((x) => !p.reads.says.includes(x));
  const stay = p.reads.says.length - come.length;
  return (
    <ul className="rule-says">
      {go.map((x) => (
        <li key={`-${x}`}>
          <span className="muted">{t("No longer:")}</span> <del>{fromServer(x)}</del>
        </li>
      ))}
      {come.map((x) => (
        <li key={`+${x}`}>
          {p.now && <span className="muted">{t("New:")}</span>} {fromServer(x)}
        </li>
      ))}
      {stay > 0 && <li className="muted">{plural(stay, { one: "{n} thing stays as it is", other: "{n} things stay as they are" })}</li>}
    </ul>
  );
}

export function ProposedRule(p: { of: ProposalOut }) {
  const x = p.of;
  return (
    <section className="proposed-rule" aria-label={x.reads.title}>
      <h3>
        <Link to={page(x.id)}>{fromServer(x.reads.title)}</Link>
      </h3>
      <Changes now={x.now} reads={x.reads} />
      <Said text={x.reason} />
      <p className="small muted">
        {t("Proposed by")} <By of={x.by} /> <Time at={x.at} />
      </p>
      {x.state === "agreed" && <StatusMark mark="done" tone="good">{t("Agreed")}</StatusMark>}
      {x.state === "carried_out" && <StatusMark mark="done" tone="good">{t("Agreed, and the rule ended")}</StatusMark>}
      {x.state === "declined" && <StatusMark mark="failed">{t("Declined")}</StatusMark>}
      {x.state === "dropped" && <StatusMark mark="crossed">{t("Dropped")}</StatusMark>}
      {x.closed && (
        <div className="small">
          <By of={x.closed.by} /> <Time at={x.closed.at} />
          {x.closed.reason && <Said text={x.closed.reason} />}
        </div>
      )}
      {x.out_of_date && <p>{t("What this is about is not there any more, so nobody can agree to it.")}</p>}
      {x.can_agree && (
        <span className="actions">
          <Act op="rules.agree" input={{ proposal: x.id, version: x.version }} label={t("Agree")} />
          <FormButton op="rules.decline" label={t("Decline")} submit={t("Decline")} input={(form) => ({ proposal: x.id, reason: String(form.get("reason")) })}>
            <TextField name="reason" label={t("Why not?")} rows={2} required autoFocus />
          </FormButton>
        </span>
      )}
    </section>
  );
}

/** How many rules there are and what about them waits for a person, in one line. */
export function RulesInShort() {
  const x = useRead("rules.list", {}).data;
  const waiting = useAll("approvals.list", { waiting: true }).data?.items.length ?? 0;
  if (!x) return null;
  const confirm = x.rules.filter((r) => r.to_confirm).length;
  // Rules have a tab of their own. Here is only what somebody has to settle.
  if (x.proposed.length + confirm + waiting === 0) return null;
  const parts = [
    { to: "/agents/rules", says: plural(x.rules.length, { one: "{n} rule", other: "{n} rules" }), waits: false },
    { to: "/agents/rules", says: plural(x.proposed.length, { one: "{n} proposed", other: "{n} proposed" }), waits: x.proposed.length > 0, only: true },
    { to: "/agents/rules", says: plural(confirm, { one: "{n} to confirm", other: "{n} to confirm" }), waits: confirm > 0, only: true },
    { to: "/agents/approvals", says: plural(waiting, { one: "{n} action waits for approval", other: "{n} actions wait for approval" }), waits: waiting > 0, only: true },
  ].filter((one) => one.waits || !one.only);
  return (
    <Section title={t("Rules")}>
      <ul className="rules-short">
        {parts.map((one) => (
          <li key={one.says}>
            <Link to={one.to}>{one.waits ? <StatusMark mark="paused" tone="wait">{one.says}</StatusMark> : one.says}</Link>
          </li>
        ))}
      </ul>
    </Section>
  );
}

/** One line: what it is about, what it asks for, why, and which person agreed. */
function RuleRow(p: { of: RuleOut }) {
  const x = p.of;
  const last = x.steps.at(-1);
  const asked = (x.questions ?? []).filter((q) => !q.answer).length;
  const [first, ...more] = x.reads.says;
  return (
    <li className="row">
      <Link className="row-main" to={page(x.id)}>
        <span className="name" dir="auto">
          {fromServer(x.reads.title)}
        </span>
      </Link>
      <span className="rule-asks">
        <span>{first && fromServer(first)}</span> {more.length > 0 && <span className="muted">{plural(more.length, { one: "and {n} more", other: "and {n} more" })}</span>}
      </span>
      <span className="rule-why muted" dir="auto">
        {last?.reason ?? t("No reason given")}
      </span>
      <span className="rule-state">
        {x.to_confirm ? (
          <StatusMark mark="warn" tone="wait">{t("Somebody has to confirm it")}</StatusMark>
        ) : (
          asked > 0 && <StatusMark mark="empty" tone="wait">{plural(asked, { one: "{n} question", other: "{n} questions" })}</StatusMark>
        )}
        {asked === 0 && !x.to_confirm && x.stopped.length > 0 && <span className="muted">{plural(x.stopped.length, { one: "Stopped {n}", other: "Stopped {n}" })}</span>}
      </span>
      <span className="rule-who">{last && <Agreed by={last.agreed_by} />}</span>
      <span className="rule-age muted">{last && <Time at={last.at} style="age" />}</span>
    </li>
  );
}

/** What there is to set rules for. Each is set where it holds, so that it is read there too. */
function NewRule() {
  const go = useNavigate();
  const role = useRead("access.me", {}).data?.role;
  if (role !== "owner" && role !== "admin") return null;
  return (
    <Menu
      label={t("New rule")}
      button={
        <>
          <Plus aria-hidden="true" />
          {t("New rule")}
        </>
      }
      choices={[
        { name: t("What agents have to ask a person for"), run: () => void go("/agents/approvals") },
        { name: t("How much of their work a person looks at"), run: () => void go("/agents/checks") },
        { name: t("What they may spend"), run: () => void go("/workflows/budgets") },
        { name: t("What has to be true before code changes"), run: () => void go("/settings/policy") },
        { name: t("What is allowed at most, everywhere"), run: () => void go("/settings/policy") },
      ]}
    />
  );
}

export function RuleList() {
  const read = useRead("rules.list", {});
  return (
    <AreaPage at="/agents/rules" actions={<NewRule />}>
      <Loaded read={read}>
        {(x) => (
          <>
            <p className="muted">{t("A rule counts once a person has agreed to exactly its text. What an agent says in a message, in its memory or in a file is never a rule.")}</p>
            {x.proposed.length > 0 && (
              <Section title={t("Proposed")}>
                {x.proposed.map((one) => (
                  <ProposedRule key={one.id} of={one} />
                ))}
              </Section>
            )}
            <Section title={t("In force")} actions={<Link to="/agents/approvals">{t("Actions that need approval")}</Link>}>
              {x.rules.length === 0 ? (
                <p className="muted">{t("Nobody has set a rule that you can see.")}</p>
              ) : (
                <Rows label={t("In force")} className="rule-rows">
                  {x.rules.map((one) => (
                    <RuleRow key={one.id} of={one} />
                  ))}
                </Rows>
              )}
            </Section>
            <AllCorrections />
            <details className="built-in-rules">
              <summary>{t("Built in, for everyone")}</summary>
              <dl>
                {x.built_in.map((one) => (
                  <div key={one.says}>
                    <dt>{fromServer(one.says)}</dt>
                    <dd className="muted">{fromServer(one.reason)}</dd>
                  </div>
                ))}
              </dl>
            </details>
          </>
        )}
      </Loaded>
    </AreaPage>
  );
}

/** What was stopped. A branch has no page of its own, so its name has to do. */
function What(p: { about: string }) {
  const branch = /^ref:[^/]+\/refs\/(?:heads|tags)\/(.+)$/.exec(p.about)?.[1];
  return branch ? <span dir="auto">{t("Change to {branch}", { branch })}</span> : <Reference subject={p.about} />;
}
/** The person behind a rule. One from a file can have none until someone stands behind it. */
function Agreed(p: { by: string }) {
  return p.by ? <Who id={p.by} /> : <span className="muted">{t("Nobody yet")}</span>;
}

/** What can be done about a rule, beside its title. */
function RuleActions(p: { of: RuleOut }) {
  const x = p.of;
  return (
    <>
      <FormButton op="rules.question" label={t("Question it")} submit={t("Ask")} input={(form) => ({ rule: x.id, text: String(form.get("text")) })}>
        <TextField name="text" label={t("What is unclear or wrong about it?")} hint={t("It goes to whoever can change the rule. The rule counts meanwhile.")} rows={3} required autoFocus />
      </FormButton>
      {x.can_change && (
        <Link className="button" to={x.reads.address}>
          {t("Change it")}
        </Link>
      )}
      {x.can_change && x.to_confirm && (
        <FormButton op="rules.confirm" primary label={t("Keep it")} submit={t("Keep it")} input={(form) => ({ rule: x.id, reason: String(form.get("reason")) })}>
          <TextField name="reason" label={t("Why")} hint={t("Whoever this stops reads it, so that they can tell what it is for.")} rows={2} defaultValue={x.steps.at(-1)?.reason ?? ""} required autoFocus />
        </FormButton>
      )}
    </>
  );
}

function Standing(p: { of: RuleOut }) {
  const x = p.of;
  const last = x.steps.at(-1);
  return (
    <>
      <Section title={t("What it asks for")}>
        <ul className="rule-says rule-text">
          {x.reads.says.map((s) => (
            <li key={s}>{fromServer(s)}</li>
          ))}
        </ul>
      </Section>
      {last && (
        <Facts
          facts={[
            [t("Why"), last.reason ? <Said key="why" text={last.reason} /> : t("No reason given")],
            [t("Proposed by"), <By key="by" of={last.proposed_by} />],
            [t("Agreed by"), <span key="agreed" className="rule-agreed"><Agreed by={last.agreed_by} /> <Time at={last.at} /></span>],
          ]}
        />
      )}
      {(x.questions ?? []).length > 0 && (
        <Section title={t("Questions")}>
          <ol className="record">
            {x.questions.map((q) => (
              <li key={q.id}>
                <Time at={q.at} />
                <div>
                  <By of={q.by} />
                  <Said text={q.text} />
                  {q.answer ? (
                    <>
                      <By of={q.answer.by} /> <Time at={q.answer.at} />
                      <Said text={q.answer.reason} />
                    </>
                  ) : (
                    x.can_change && (
                      <FormButton op="rules.answer" label={t("Answer")} submit={t("Answer")} input={(form) => ({ rule: x.id, question: q.id, text: String(form.get("text")) })}>
                        <TextField name="text" label={t("Answer")} rows={3} required autoFocus />
                      </FormButton>
                    )
                  )}
                </div>
              </li>
            ))}
          </ol>
        </Section>
      )}
      <Section title={t("What it has stopped")}>
        {(x.stopped ?? []).length === 0 ? (
          <p className="muted">{t("Nothing that you can see, since it is kept track of.")}</p>
        ) : (
          <ol className="record">
            {x.stopped.map((s) => (
              <li key={`${s.about} ${s.by.member}`}>
                <Time at={s.at} />
                <div>
                  <By of={s.by} /> <What about={s.about} /> {s.times > 1 && <span className="muted">{plural(s.times, { one: "{n} time", other: "{n} times" })}</span>}
                </div>
              </li>
            ))}
          </ol>
        )}
      </Section>
      {x.steps.length > 1 && (
        <Section title={t("How it came to be")}>
          <ol className="record">
            {x.steps.map((s, i) => (
              <li key={i}>
                <Time at={s.at} />
                <div>
                  <Agreed by={s.agreed_by} />
                  <Said text={s.reason ?? t("No reason given")} />
                </div>
              </li>
            ))}
          </ol>
        </Section>
      )}
    </>
  );
}

export function OneRule() {
  const { id = "" } = useParams();
  const read = useRead("rules.get", { rule: id });
  return (
    <Loaded read={read}>
      {(x) => (
        <Page title={fromServer((x.rule?.reads ?? x.proposal?.reads)?.title ?? "")} crumbs={[{ name: t("Agents"), to: "/agents/all" }, { name: t("Rules"), to: "/agents/rules" }]} actions={x.rule && <RuleActions of={x.rule} />}>
          {x.rule && <Standing of={x.rule} />}
          {x.proposal && <ProposedRule of={x.proposal} />}
        </Page>
      )}
    </Loaded>
  );
}
