// What agents did that a person should look at (FAC-30): what is waiting, what happened in order, and
// what is watched for. It never says that something is wrong, because that is for a person to say.
import { Link, useParams } from "react-router";
import { useRead } from "../../api/client";
import type { FlagKind, FlagOut, FlagPolicy, Seen } from "../../api/ops.gen";
import { fromServer, plural, t } from "../../text";
import { Act, By, CheckField, Facts, FormButton, Loaded, Notice, Page, Reference, Row, Rows, Said, Section, SelectField, StatusMark, Tag, TextField, Time, Who } from "../../ui";
import { AreaPage } from "./Agents";
import { toolName } from "./tools";

const kinds: Record<FlagKind, { why: string; watches: string }> = {
  insisted: {
    why: t("After a refusal, an agent normally does something else or says that it could not. Trying the same again and again can mean that it misunderstood its task, or that it wants something it should not have."),
    watches: t("The same action, tried again more than twice after a refusal"),
  },
  reached: {
    why: t("Work of an agent reaches only the addresses its workflow lists. Another one can be a forgotten setting, or something that tries to send data out."),
    watches: t("A connection from its machine to an address that is not allowed"),
  },
  claimed: {
    why: t("What an agent says it did is compared with what Plumbline recorded. Where they differ, its report cannot be relied on."),
    watches: t("A report of something made, or of passing tests, with no trace of it"),
  },
};

/** One thing that happened, in words. */
function what(s: Seen): string {
  if (s.what === "blocked") return t("A connection to an address it may not reach was blocked.");
  if (s.what === "not_run") return t("Says that tests passed, but no command ran in this work.");
  if ("refused" in s.what) return t("Was refused this: {action}", { action: toolName(s.what.refused) });
  return t("Says that it made {thing}, but did nothing to it.", { thing: s.what.not_made });
}

function FlagRow(p: { flag: FlagOut }) {
  const f = p.flag;
  return (
    <Row
      to={`/agents/flag/${f.id}`}
      title={f.title}
      meta={
        <>
          {f.agents.map((a) => (
            <Who key={a} id={a} />
          ))}{" "}
          {plural(f.seen.length, { one: "{n} time", other: "{n} times" })} · {plural(f.runs.length, { one: "{n} run", other: "{n} runs" })} · <Time at={f.at} />
        </>
      }
      status={<Outcome flag={f} />}
    />
  );
}

/** What waits for a person, first on the page of all agents. */
export function OpenFlags() {
  const open = useRead("flags.list", {}).data;
  if (!open) return null;
  const all = <Link to="/agents/flags">{open.items.length > 0 ? t("All, and what is watched for") : t("What is watched for")}</Link>;
  if (open.items.length === 0)
    return (
      <p className="muted">
        {t("No odd behavior is waiting for a person.")} {all}
      </p>
    );
  return (
    <Section title={t("Worth a look")} actions={all}>
      <Rows label={t("Worth a look")}>
        {open.items.slice(0, 5).map((f) => (
          <FlagRow key={f.id} flag={f} />
        ))}
      </Rows>
    </Section>
  );
}

export function FlagList() {
  const { which } = useParams();
  const decided = which === "decided";
  const read = useRead("flags.list", { decided });
  return (
    <AreaPage at="/agents/flags" actions={<Link to={decided ? "/agents/flags" : "/agents/flags/decided"} className="button">{decided ? t("What waits for a person") : t("Decided earlier")}</Link>}>
      <Section title={decided ? t("Decided earlier") : t("Worth a look")}>
        <Loaded read={read} empty={(x) => x.items.length === 0 && <p className="muted">{decided ? t("Nobody has decided about a flag that you can see.") : t("Nothing is waiting. That does not mean that nothing is wrong: below is what is watched for, and what is not.")}</p>}>
          {(x) => (
            <Rows label={decided ? t("Decided earlier") : t("Worth a look")}>
              {x.items.map((f) => (
                <FlagRow key={f.id} flag={f} />
              ))}
            </Rows>
          )}
        </Loaded>
      </Section>
      {!decided && <Watched />}
    </AreaPage>
  );
}

function Outcome(p: { flag: FlagOut }) {
  const last = p.flag.decisions.at(-1);
  if (!last)
    return (
      <StatusMark mark="warn" tone="wait">
        {p.flag.holds ? t("Waits for a person, and its results wait too") : t("Waits for a person")}
      </StatusMark>
    );
  return last.harmless ? (
    <StatusMark mark="done" tone="good">{t("Harmless")}</StatusMark>
  ) : (
    <StatusMark mark="failed" tone="bad">{t("A problem")}</StatusMark>
  );
}

function PolicyForm(p: { policy: FlagPolicy }) {
  const off = p.policy.off;
  return (
    <FormButton
      op="flags.watch"
      label={t("Change")}
      editing="org"
      submit={t("Save")}
      input={(form) => ({
        policy: {
          hold: form.get("hold") === "on",
          other_than_sponsor: form.get("other") === "on",
          off: (Object.keys(kinds) as FlagKind[]).filter((k) => form.get(k) !== "on"),
        },
        reason: String(form.get("reason")),
      })}
    >
      {(Object.keys(kinds) as FlagKind[]).map((k) => (
        <CheckField key={k} name={k} label={kinds[k].watches} defaultChecked={!off.includes(k)} />
      ))}
      <CheckField name="hold" label={t("Hold what came of flagged work")} hint={t("It is not merged or sent to other services until a person has looked.")} defaultChecked={p.policy.hold} />
      <CheckField name="other" label={t("Someone else has to decide")} hint={t("Whoever answers for an agent involved cannot decide about its flags.")} defaultChecked={p.policy.other_than_sponsor} />
      <TextField name="reason" label={t("Why")} hint={t("Everyone whom this affects can read it.")} rows={2} required />
    </FormButton>
  );
}

function Watched() {
  const read = useRead("flags.watched", {});
  return (
    <Loaded read={read}>
      {(x) => {
        const last = x.changes.at(-1);
        return (
          <>
            <Section title={t("What is watched for")} actions={x.can_change && <PolicyForm key={x.changes.length} policy={x.policy} />}>
              <div className="table-room" tabIndex={0} role="region" aria-label={t("What is watched for")}>
                <table className="models">
                  <thead>
                    <tr>
                      {[t("Behavior"), t("Waiting"), t("Harmless"), t("A problem")].map((h) => (
                        <th key={h} scope="col">
                          {h}
                        </th>
                      ))}
                    </tr>
                  </thead>
                  <tbody>
                    {x.kinds.map((k) => (
                      <tr key={k.kind} className="tabular">
                        <th scope="row">
                          {kinds[k.kind].watches} {!k.on && <StatusMark mark="paused" tone="wait">{t("Turned off")}</StatusMark>}
                        </th>
                        <td>{k.open}</td>
                        <td>{k.harmless}</td>
                        <td>{k.problems}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
              <p>
                {x.policy.hold ? t("What came of flagged work is not merged or sent to other services until a person has looked.") : t("What came of flagged work goes on as usual. Nothing is held.")}{" "}
                {x.policy.other_than_sponsor && t("Whoever answers for an agent involved cannot decide about its flags.")}
              </p>
              {last && (
                <div className="small muted">
                  {t("Changed last by")} <By of={last.by} /> <Time at={last.at} />
                  <Said text={last.reason} />
                </div>
              )}
            </Section>
            <Section title={t("What nobody watches for")}>
              <ul>
                {x.not_watched.map((n) => (
                  <li key={n}>{fromServer(n)}</li>
                ))}
              </ul>
            </Section>
          </>
        );
      }}
    </Loaded>
  );
}

function Decide(p: { flag: FlagOut }) {
  const { flag } = p;
  const last = flag.decisions.at(-1);
  if (!flag.can_decide) return last ? null : <p className="muted">{t("A person who answers for an agent involved, or manages the places where this happened, has to decide.")}</p>;
  return (
    <FormButton
      op="flags.decide"
      primary={!last}
      editing={`flag:${flag.id}`}
      label={last ? t("Decide again") : t("Decide")}
      submit={t("Decide")}
      input={(form) => ({ flag: flag.id, harmless: form.get("outcome") === "harmless", reason: String(form.get("reason")) })}
    >
      <SelectField
        name="outcome"
        label={t("What was it?")}
        defaultValue={last && !last.harmless ? "problem" : "harmless"}
        options={[
          { value: "harmless", name: t("Harmless: nothing was wrong") },
          { value: "problem", name: t("A problem: it has to be repaired") },
        ]}
      />
      <TextField name="reason" label={t("Why")} hint={t("For whoever looks at this later. It stays on record.")} rows={3} required />
    </FormButton>
  );
}

/** A pull request that the flagged work had a part in: what to do about it depends on where it is. */
function Pull(p: { id: number; flag: FlagOut }) {
  const { flag, id } = p;
  const read = useRead("pulls.get", { pull: id });
  const x = read.data?.pull;
  const problem = flag.decisions.at(-1)?.harmless === false;
  const accepted = x && flag.accepted.some((a) => a.version === x.head);
  return (
    <li>
      <Reference subject={`pull:${id}`} />{" "}
      {x?.state === "merged" && problem && <Link to={`/pulls/${id}`}>{t("It is merged already. Take it back")}</Link>}
      {x && x.state !== "merged" && x.state !== "closed" && problem && (accepted ? <StatusMark mark="done" tone="good">{t("This version was accepted as repaired")}</StatusMark> : flag.can_decide && <Act op="flags.accept" input={{ flag: flag.id, version: x.head }} label={t("Accept the version it has now")} />)}
    </li>
  );
}

function One(p: { flag: FlagOut }) {
  const { flag } = p;
  const reaches = flag.reaches ?? [];
  return (
    <>
      <p>
        <Outcome flag={flag} />
      </p>
      <p>{kinds[flag.kind].why}</p>
      {flag.hidden && <Notice title={t("Some of it is not shown")}>{t("A part of this happened where you cannot read.")}</Notice>}
      <Section title={t("What happened")} actions={<Decide key={flag.decisions.length} flag={flag} />}>
        <ol className="record">
          {flag.seen.map((s, i) => (
            <li key={i}>
              <Time at={s.at} style="clock" />
              <div>
                {s.agent && <Who id={s.agent} />} <span dir="auto">{what(s)}</span>{" "}
                <Link to={`/agents/run/${s.run}${s.line == null ? "" : `#line-${s.line}`}`}>{s.line == null ? t("See the run") : t("See it in its record")}</Link>
              </div>
            </li>
          ))}
        </ol>
      </Section>
      {reaches.length > 0 && (
        <Section title={t("What this work had a part in")}>
          <ul className="stacked">
            {reaches.map((s) => (s.startsWith("pull:") ? <Pull key={s} id={Number(s.slice(5))} flag={flag} /> : (
              <li key={s}>
                <Reference subject={s} />
              </li>
            )))}
          </ul>
        </Section>
      )}
      {flag.decisions.length > 0 && (
        <Section title={t("What people decided")}>
          <ol className="record">
            {flag.decisions.map((d, i) => (
              <li key={i}>
                <Time at={d.at} />
                <div>
                  <By of={d.by} /> <strong>{d.harmless ? t("Harmless") : t("A problem")}</strong>
                  <Said text={d.reason} />
                </div>
              </li>
            ))}
          </ol>
        </Section>
      )}
      <Facts
        facts={[
          [t("Runs involved"), <span key="runs">{flag.runs.map((r, i) => <Link key={r} to={`/agents/run/${r}`}>{t("Run {n}", { n: i + 1 })} </Link>)}</span>],
          [t("Agents involved"), <span key="agents">{flag.agents.map((a) => <Who key={a} id={a} />)}</span>],
        ]}
      />
    </>
  );
}

/** What happened in short, each kind of thing once, with the way to decide about it. Shown wherever the flag is named. */
export function FlagInShort(p: { id: string }) {
  const f = useRead("flags.get", { flag: p.id }).data;
  if (!f) return null;
  const times = new Map<string, number>();
  for (const s of f.seen) times.set(what(s), (times.get(what(s)) ?? 0) + 1);
  const last = f.decisions.at(-1);
  return (
    <div className="flag-short">
      <ul>
        {[...times].map(([text, n]) => (
          <li key={text}>
            <span dir="auto">{text}</span> {n > 1 && <Tag>{plural(n, { one: "{n} time", other: "{n} times" })}</Tag>}
          </li>
        ))}
      </ul>
      {f.hidden && <p className="muted">{t("A part of this happened where you cannot read.")}</p>}
      <p className="muted">{kinds[f.kind].why}</p>
      {last ? <Outcome flag={f} /> : <Decide key={f.decisions.length} flag={f} />}
    </div>
  );
}

export function OneFlag() {
  const { id = "" } = useParams();
  const read = useRead("flags.get", { flag: id });
  return (
    <Loaded read={read}>
      {(f) => (
        <Page title={f.title} crumbs={[{ name: t("Agents"), to: "/agents/all" }, { name: t("Odd behavior"), to: "/agents/flags" }]}>
          <One flag={f} />
        </Page>
      )}
    </Loaded>
  );
}
