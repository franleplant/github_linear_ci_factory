// How freely an agent works, next to how its work turned out (FAC-35). What the numbers speak for is only
// said: a person agrees to more, and gives back what was lost.
import { Fragment } from "react";
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { FreedomPolicy, FreedomRisk, FreedomRow, FreedomTally } from "../../api/ops.gen";
import { fromServer, number, plural, t } from "../../text";
import { By, FormButton, Loaded, Reference, StatusMark, TextField, Time, usePlaces } from "../../ui";
import { useSteps } from "./Steps";

type Stand = "alone" | "asks" | "cannot" | undefined;
const useMerges = (agent: string): Stand => useSteps(agent).data?.steps.find((s) => s.name === "step:merge")?.stand;

const kinds: Record<FreedomRow["work"], Record<FreedomRisk, string>> = {
  change: { low: t("Changes with a low risk"), medium: t("Changes with a medium risk"), high: t("Changes with a high risk") },
  ticket: { low: t("Tickets it closed"), medium: t("Urgent tickets it closed"), high: t("Urgent tickets it closed") },
};

function Tally(p: { of: FreedomTally }) {
  const n = p.of;
  if (n.ended === 0) return <>{t("Nothing yet")}</>;
  return (
    <>
      {plural(n.ended, { one: "{n} done", other: "{n} done" })}, {t("{n} taken back", { n: number(n.reverted) })},{" "}
      {(n.brought ?? 0) > 0 && <>{plural(n.brought ?? 0, { one: "{n} brought a fault", other: "{n} brought a fault" })}, </>}
      {n.looked > 0 ? t("{bad} of {looked} looked at not accepted", { bad: number(n.disliked), looked: number(n.looked) }) : t("none looked at afterwards")}
    </>
  );
}

function Policy(p: { agent: string; row: FreedomRow; of: FreedomPolicy }) {
  const x = p.of;
  const input = (form: FormData) => ({ agent: p.agent, policy: x.policy, place: p.row.place, why: String(form.get("why")) });
  const given = x.standing?.given;
  return (
    <div className="freedom-policy">
      <p>
        <Link to={x.address} dir="auto">
          {x.title}
        </Link>{" "}
        {!x.on ? (
          <StatusMark mark="dashed">{t("Only reports")}</StatusMark>
        ) : x.stand === "inside" ? (
          <StatusMark mark="done" tone="good">{t("Holds")}</StatusMark>
        ) : (
          <StatusMark mark="warn" tone="wait">{x.stand === "fell" ? t("Does not hold any more") : t("Waits for a person")}</StatusMark>
        )}
      </p>
      {x.why && <p className="small">{fromServer(x.why)}</p>}
      {x.ask_again && <p className="small">{t("The agent changed since a person agreed to this. It goes on until one has looked.")}</p>}
      {x.over.length > 0 && (
        <p className="small">
          {x.over.map((s, i) => (
            <Fragment key={s}>
              {i > 0 && ", "}
              <Reference subject={s} />
            </Fragment>
          ))}
        </p>
      )}
      {given && (
        <p className="small muted">
          {t("Given back by")} <By of={given.by} /> <Time at={given.at} />: <span dir="auto">{given.why}</span>
        </p>
      )}
      {p.row.can_decide && (
        <div className="actions">
          {(x.stand !== "inside" || x.ask_again) && (
            <FormButton op="freedom.give" label={t("Let it work alone again")} submit={t("Let it")} input={input} lasting={t("This takes effect at once. You can have it work with a person again at any time.")}>
              <p>{t("What counted against it so far does not count again.")}</p>
              <TextField name="why" label={t("Why")} rows={2} required autoFocus />
            </FormButton>
          )}
          {x.on && x.stand === "inside" && (
            <FormButton op="freedom.take" label={t("Have it work with a person")} submit={t("Save")} input={input}>
              <p>{t("The policy goes on for others. Only a person can put this agent back.")}</p>
              <TextField name="why" label={t("Why")} rows={2} required autoFocus />
            </FormButton>
          )}
        </div>
      )}
    </div>
  );
}

function Advice(p: { row: FreedomRow; enough: number; merges: Stand }) {
  const r = p.row;
  if (r.says === "too_few") return <span className="muted">{t("Too few to say anything. It takes {n}.", { n: number(p.enough) })}</span>;
  if (r.says === "less") return r.alone || (r.work === "change" && p.merges === "alone") ? <StatusMark mark="warn" tone="bad">{t("The record speaks for less")}</StatusMark> : <>{t("The record speaks for a person")}</>;
  if (r.says === "more" && r.propose) return <StatusMark mark="done" tone="good">{t("The record speaks for more")}</StatusMark>;
  return <>{t("The record speaks for leaving it as it is")}</>;
}

/** What the record speaks for is something to act on, so this shows while the rest is folded. */
export function FreedomWarns(p: { agent: string }) {
  const rows = useRead("freedom.show", { agent: p.agent }).data?.rows;
  const steps = useSteps(p.agent).data?.steps ?? [];
  const speaks = (what: "asks" | "alone") => steps.some((s) => s.record?.propose === what);
  if (speaks("asks") || rows?.some((r) => r.says === "less" && r.alone)) return <StatusMark mark="warn" tone="bad">{t("The record speaks for less")}</StatusMark>;
  return speaks("alone") ? <StatusMark mark="done" tone="good">{t("The record speaks for more")}</StatusMark> : null;
}
/** What it may do without anyone looking, beside how that went. A part of what it may do. */
export function Freedom(p: { agent: string }) {
  const read = useRead("freedom.show", { agent: p.agent });
  const merges = useMerges(p.agent);
  const places = usePlaces();
  const name = (place: string) => places.find((x) => x.value === place)?.name ?? place.slice(place.indexOf(":") + 1);
  return (
    <>
      <Loaded read={read}>
        {(x) =>
          x.rows.length === 0 ? (
            <p className="muted">{t("None of its work is over yet, so there is no record to go by.")}</p>
          ) : (
            <>
              <div className="scroll">
                <table className="freedom">
                  <thead>
                    <tr>
                      {[t("Work"), t("How it turned out"), t("Without a person"), t("What that speaks for")].map((h) => (
                        <th key={h} scope="col">
                          {h}
                        </th>
                      ))}
                    </tr>
                  </thead>
                  <tbody>
                    {x.rows.map((r) => (
                      <tr key={`${r.place} ${r.work} ${r.risk}`}>
                        <th scope="row">
                          {kinds[r.work][r.risk]} <bdi className="small muted">{name(r.place)}</bdi>
                        </th>
                        <td data-name={t("How it turned out")}>
                          <Tally of={r.now} />
                          {r.earlier.ended > 0 && (
                            <p className="small muted">
                              {t("Before it changed:")} <Tally of={r.earlier} />
                            </p>
                          )}
                        </td>
                        <td data-name={t("Without a person")}>
                          {r.work === "ticket" ? (
                            t("Yes, where it can change tickets")
                          ) : r.policies.length === 0 ? (
                            merges === "alone" ? t("It may merge them itself, once the branch asks for nothing more") : merges === "asks" ? t("After a person approved each one") : t("No, someone else merges them")
                          ) : (
                            r.policies.map((o) => <Policy key={o.policy} agent={p.agent} row={r} of={o} />)
                          )}
                        </td>
                        <td data-name={t("What that speaks for")}>
                          <Advice row={r} enough={x.enough} merges={merges} />
                          {r.propose && r.can_decide && (
                            <FormButton op="pulls.set_unattended" editing={undefined} label={t("Let these merge by themselves")} submit={t("Let it")} input={(form) => ({ ...(r.propose?.input as { repo: string; policy: never }), reason: String(form.get("why")) })}>
                              <p>{t("Changes of this kind by this agent then merge once nothing the branch asks for is missing. It stops after two that were taken back or not accepted within a week, and when the agent changes.")}</p>
                              <TextField name="why" label={t("Why")} rows={2} required autoFocus defaultValue={t("{bad} of {n} such changes turned out badly.", { bad: number(r.now.bad), n: number(r.now.ended) })} />
                            </FormButton>
                          )}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
              <p className="small muted">
                {x.eras.length > 1 ? t("Counting began anew when its model, instructions or tools last changed, with version {n}.", { n: number(x.eras[0]?.first ?? 1) }) : x.eras.length === 0 ? t("It works in a program of its own, so nobody here can tell when that changes.") : t("Its model, instructions and tools have not changed since it was made.")}{" "}
                {x.cut && t("There is older work that is not counted.")}
              </p>
            </>
          )
        }
      </Loaded>
    </>
  );
}
