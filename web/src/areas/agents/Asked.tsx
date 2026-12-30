// Access that agents asked for: given or refused in the inbox for all who lack the same, and here one by one,
// with what was refused and can still be given.
import type { ReactNode } from "react";
import { useRead } from "../../api/client";
import type { AccessAskOut, LevelName, NeedAction, Ops } from "../../api/ops.gen";
import { fromServer, number, rich, t } from "../../text";
import { Act, By, FormButton, Loaded, Section, TextField, Time, Who } from "../../ui";
import { AreaPage } from "./AreaPage";

/** What it asked for, at a place that is named beside it. */
const asksFor = (l: LevelName, place: string): string => {
  switch (l) {
    case "manage":
      return t("Manage access to {place}", { place });
    case "write":
      return t("Write access to {place}", { place });
    default:
      return t("Read access to {place}", { place });
  }
};

function Refuse(p: { asks: string[]; /** Whom, where several stand below each other. */ name?: string }) {
  return (
    <FormButton op="agents.refuse_access" label={p.name ? t("Refuse {name}", { name: p.name }) : t("Refuse")} short={t("Refuse")} submit={t("Refuse")} input={(form) => ({ asks: p.asks, why: String(form.get("why")) || null })}>
      <p>{t("They go on without it, and do not ask for the same again. You can still give it later.")}</p>
      <TextField name="why" label={t("Why, or what to do instead")} hint={t("They are told. You can leave it empty.")} rows={2} autoFocus />
    </FormButton>
  );
}

/** In the inbox, for all who lack the same. */
export function AskedNeed(p: { actions: NeedAction[]; children: ReactNode }) {
  const inputOf = (op: string) => (p.actions.find((a) => a.op === op)?.input as Ops["agents.give_access"]["input"] | undefined)?.asks;
  const give = inputOf("agents.give_access");
  const refuse = inputOf("agents.refuse_access");
  return (
    <div className="actions">
      {give && <Act op="agents.give_access" input={{ asks: give }} label={give.length > 1 ? t("Give them access") : t("Give it access")} primary done={t("Given. Their work goes on.")} />}
      {refuse && <Refuse asks={refuse} />}
      {p.children}
    </div>
  );
}

function One(p: { of: AccessAskOut; named: boolean }) {
  const x = p.of;
  return (
    <li className="row asked-row">
      <span className="asked-what">
        <span className="asked-who">
          {p.named && <Who id={x.agent} />}
          <span className="small muted">{x.refused ? rich("refused by {who} {when}", { who: <By key="who" of={x.refused.by} />, when: <Time key="when" at={x.refused.at} /> }) : <Time at={x.at} />}</span>
        </span>
        <span dir="auto">{x.why ?? <span className="muted">{t("You may not see why.")}</span>}</span>
        {x.because && <span className="small muted">{fromServer(x.because)}</span>}
        {x.untrusted && <span className="small muted">{t("It read something from outside before it asked.")}</span>}
        {!x.untrusted && x.from_outside && <span className="small muted">{t("It works outside of Plumbline, which does not know what it read before it asked.")}</span>}
        {x.refused?.why && <span className="small muted">{t("Refused because: {why}", { why: x.refused.why })}</span>}
      </span>
      <span className="actions">
        {x.can_give ? (
          <Act op="agents.give_access" input={{ asks: [x.id] }} of={x.agent_name} label={x.refused ? t("Give it after all") : t("Give access")} done={t("Given. Its work goes on.")} />
        ) : (
          <span className="small muted">{x.who_can.length > 0 ? t("{who} can give it", { who: x.who_can.join(", ") }) : t("Someone who manages it can give it")}</span>
        )}
        {!x.refused && <Refuse asks={[x.id]} name={x.agent_name} />}
      </span>
    </li>
  );
}
/** What several lack is said once above them. */
function Many(p: { all: AccessAskOut[]; named?: boolean }) {
  const same = new Map<string, AccessAskOut[]>();
  for (const x of p.all) {
    const what = asksFor(x.level, x.place_name);
    same.set(what, [...(same.get(what) ?? []), x]);
  }
  return [...same].map(([what, all]) => (
    <div key={what}>
      {p.named ? <h3>{what}</h3> : <h4>{what}</h4>}
      <ul className="rows">
        {all.map((x) => (
          <One key={x.id} of={x} named={p.named ?? false} />
        ))}
      </ul>
    </div>
  ));
}

export function AskedList() {
  const read = useRead("agents.access_asked", {});
  return (
    <AreaPage at="/agents/asked">
      <Loaded read={read}>
        {({ items }) => {
          const waits = items.filter((x) => !x.refused);
          const refused = items.filter((x) => x.refused);
          return (
            <>
              <Section title={t("Waits for an answer")} about={t("Agents ask for access that they were refused and that their task needs. They wait for it at no cost.")}>
                {waits.length > 0 ? <Many all={waits} named /> : <p className="muted">{t("No agent asks for access now.")}</p>}
              </Section>
              {refused.length > 0 && (
                <Section title={t("Refused")} folded note={number(refused.length)}>
                  <Many all={refused} named />
                </Section>
              )}
            </>
          );
        }}
      </Loaded>
    </AreaPage>
  );
}

/** On the page of one agent, if there is any. */
export function AskedBy(p: { agent: string }) {
  const all = useRead("agents.access_asked", { agent: p.agent }).data?.items ?? [];
  if (all.length === 0) return null;
  return (
    <>
      <h3>{t("Access it asked for")}</h3>
      <Many all={all} />
    </>
  );
}
