// Which steps an agent takes alone and which it asks a person before (FAC-9), and the one press that changes
// that for this agent only. A rule for everyone in a place is shown too, and changed where it is set.
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { AgentTakesStep, Ops } from "../../api/ops.gen";
import { fromServer, list, t } from "../../text";
import { FormButton, Loaded, Reference, Rows, StatusMark, TextField, Time, Who, usePlaces } from "../../ui";
import { SpeaksFor, went } from "./Record";
import { toolName } from "./tools";

type AgentSteps = Ops["approvals.of_agent"]["output"];

export const useSteps = (agent: string) => useRead("approvals.of_agent", { agent });
const page = (rule: string) => `/agents/rule/${encodeURIComponent(rule)}`;

/** What it asks first, for a line that stands while the rest is folded. */
export function AsksInShort(p: { agent: string }) {
  const asks = useSteps(p.agent).data?.steps.filter((s) => s.stand === "asks");
  if (!asks) return null;
  return <>{asks.length === 0 ? t("Asks nobody first") : t("Asks first: {steps}", { steps: list(asks.map((s) => fromServer(s.title))) })}</>;
}

function Change(p: { of: AgentSteps; step: AgentTakesStep }) {
  const { of: x, step: s } = p;
  const own = [...x.steps.filter((o) => o.own).map((o) => o.name), ...x.others];
  const operations = s.own ? own.filter((o) => o !== s.name) : [...own, s.name];
  return (
    <FormButton
      op="approvals.set_for_agent"
      editing={undefined}
      short={s.own ? t("Let it decide") : t("Have it ask")}
      label={s.own ? t("Let it decide by itself: {step}", { step: fromServer(s.title) }) : t("Have it ask first: {step}", { step: fromServer(s.title) })}
      submit={s.own ? t("Let it decide") : t("Have it ask")}
      input={(form) => ({ agent: x.agent, operations, reason: String(form.get("reason")) })}
    >
      <p>{s.own ? t("It then does this without anyone looking first, as far as no other rule has it ask.") : t("You are shown exactly what it would do, and it goes on when you approve. Other agents are not affected.")}</p>
      <TextField name="reason" label={t("Why")} hint={t("The agent is told, and so is whoever wonders later.")} rows={2} required autoFocus defaultValue={s.record?.propose ? t("So far: {record}.", { record: went(s.record) }) : s.own ? t("I do not need to look at each of these any more.") : t("I want to look at each of these first.")} />
    </FormButton>
  );
}

export function Steps(p: { agent: string }) {
  const read = useSteps(p.agent);
  const kinds = read.data?.steps.flatMap((s) => s.events) ?? [];
  const did = useRead("activity.list", { by: p.agent, kinds, limit: 200 }, kinds.length > 0).data?.changes ?? [];
  const places = usePlaces();
  return (
    <Loaded read={read}>
      {(x) => {
        const can = x.steps.filter((s) => s.stand !== "cannot");
        const cannot = x.steps.filter((s) => s.stand === "cannot" && !s.own);
        return (
          <>
            <Rows label={t("What it does alone, and what it asks first")} className="takes-steps">
              {[...can, ...x.steps.filter((s) => s.stand === "cannot" && s.own)].map((s) => {
                const last = did.find((c) => s.events.includes(c.kind));
                return (
                  <li key={s.name} className="row" data-speaks={s.record?.propose}>
                    <span className="name">{fromServer(s.title)}</span>
                    <span className="takes-how">
                      {s.stand === "asks" || s.own ? (
                        <StatusMark mark="half" tone="wait">{t("Asks first")}</StatusMark>
                      ) : s.asks_in.length > 0 ? (
                        <StatusMark mark="half" tone="wait">{t("Asks first in {places}", { places: list(s.asks_in.map((o) => places.find((x) => x.value === o)?.name ?? o)) })}</StatusMark>
                      ) : (
                        <span className="muted">{t("Alone")}</span>
                      )}
                    </span>
                    <span className="takes-last finger small muted">
                      {s.record ? (
                        went(s.record)
                      ) : last && (
                        <>
                          {t("Last:")} <Reference subject={last.subject} plain /> <Time at={last.at} style="age" />
                        </>
                      )}
                    </span>
                    <span className="takes-change">{x.can_change && (s.own || s.behind.length === 0 || s.asks_in.length > 0) && <Change of={x} step={s} />}</span>
                    {s.record?.propose && (
                      <span className="takes-why speaks small">
                        <SpeaksFor record={s.record} />
                      </span>
                    )}
                    {s.behind.map((b) => (
                      <span key={b.rule} className="takes-why finger small muted">
                        <Who id={b.agreed_by} />: <bdi>{b.reason ?? t("No reason given")}</bdi> <Link to={page(b.rule)}>{t("Open the rule")}</Link>
                      </span>
                    ))}
                  </li>
                );
              })}
            </Rows>
            {x.can_change && (
              <p className="small">
                <Link to="/agents/alone">{t("The same for many agents at once")}</Link>
              </p>
            )}
            {cannot.length > 0 && <p className="small muted">{t("It cannot do these, because nothing gives it the access: {steps}.", { steps: list(cannot.map((s) => fromServer(s.title))) })}</p>}
            {x.others.length > 0 && <p className="small">{t("It also asks before: {actions}.", { actions: list(x.others.map(toolName)) })}</p>}
          </>
        );
      }}
    </Loaded>
  );
}
