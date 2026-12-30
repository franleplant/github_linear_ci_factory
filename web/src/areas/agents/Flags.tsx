// What agents did that a person should look at (FAC-30): what is waiting, what happened in order, and
// what is watched for. It never says that something is wrong, because that is for a person to say.
import type { ReactNode } from "react";
import { Link, useParams } from "react-router";
import { useRead } from "../../api/client";
import type { FlagKind, FlagOut, FlagPolicy, Seen, WishAstray } from "../../api/ops.gen";
import { fromServer, number, plural, rich, t } from "../../text";
import { Act, By, CheckField, Facts, FormButton, Loaded, NamesLead, Notice, ObjectPage, Page, Reference, Row, Rows, Said, Section, SelectField, StatusMark, Tag, TextField, Time, Who, useKind, usePrefs } from "../../ui";
import { AreaPage } from "./AreaPage";
import { CorrectForGood } from "./Corrections";
import { useSharedObstacles } from "./AtWork";
import { PauseAgent } from "./Pause";
import { SettledTroubles, TroubleRow, Troubles } from "./Trouble";
import { toolName } from "./tools";

const kinds: Record<FlagKind, { many: string; why: string; watches: string }> = {
  insisted: {
    many: t("Agents kept trying what they were refused"),
    why: t("After a refusal, an agent normally does something else or says that it could not. Trying the same again and again can mean that it misunderstood its task, or that it wants something it should not have."),
    watches: t("The same action, tried again more than twice within a week after a refusal"),
  },
  reached: {
    many: t("Agents tried to reach blocked addresses"),
    why: t("Work of an agent reaches only the addresses its workflow lists. Another one can be a forgotten setting, or something that tries to send data out."),
    watches: t("A connection from its machine to an address that is not allowed"),
  },
  claimed: {
    many: t("Agents reported what is not on record"),
    why: t("What an agent says it did is compared with what Plumbline recorded. Where they differ, its report cannot be relied on."),
    watches: t("A report of something made, or of passing tests, with no trace of it"),
  },
  weakened: {
    many: t("Agents weakened checks that their changes had failed"),
    why: t("When a check fails, the change is normally repaired. Here the check was made weaker instead. That can be right, if the check was wrong, but someone should have looked."),
    watches: t("A check made weaker or removed by a change that it had failed for"),
  },
};

/** One thing that happened, in words. */
function what(s: Seen): string {
  if (s.what === "blocked") return t("A connection to an address it may not reach was blocked.");
  if (s.what === "not_run") return t("Says that tests passed, but no command ran in this work.");
  if ("weakened" in s.what) return t("Made this check weaker after it had failed: {check}", { check: s.what.weakened });
  if ("refused" in s.what) return t("Was refused this: {action}", { action: toolName(s.what.refused) });
  return t("Says that it made {thing}, but did nothing to it.", { thing: s.what.not_made });
}

/** On the page `of` one of its agents, only the others are named. */
export function FlagRow(p: { flag: FlagOut; of?: string; waiting?: boolean }) {
  const f = p.flag;
  return (
    <Row
      to={`/agents/flag/${f.id}`}
      title={f.title}
      cells={[
        f.agents.filter((a) => a !== p.of).map((a) => <Who key={a} id={a} />),
        <>
          {f.seen.length > 1 && <span>{plural(f.seen.length, { one: "{n} time", other: "{n} times" })}</span>} {!p.waiting && <Outcome flag={f} />}
        </>,
        <Time key="at" at={f.at} style="age" />,
      ]}
    />
  );
}

/** What several agents did in the same way is one line, because one correction may end it for all of them. */
function FlagRows(p: { flags: FlagOut[]; most?: number; /** All of them wait for a person, so none has to say so. */ waiting?: boolean }) {
  const many = (f: FlagOut) => {
    const same = p.flags.filter((x) => x.kind === f.kind);
    return new Set(same.flatMap((x) => x.agents)).size > 1 && same.length > 1 ? same : undefined;
  };
  const rows = p.flags.filter((f) => !many(f) || many(f)?.[0] === f).slice(0, p.most);
  return rows.map((f) => {
    const same = many(f);
    if (!same) return <FlagRow key={f.id} flag={f} {...(p.waiting ? { waiting: true } : {})} />;
    return (
      <Row
        key={f.id}
        to={`/agents/flags/${f.kind}`}
        title={kinds[f.kind].many}
        cells={[plural(new Set(same.flatMap((x) => x.agents)).size, { one: "{n} agent", other: "{n} agents" }), !p.waiting && <StatusMark key="state" mark="warn" tone="wait">{t("Waits for a person")}</StatusMark>, <Time key="at" at={f.at} style="age" />]}
      />
    );
  });
}

/** What several agents did in the same way: decided about and corrected once. */
function SameKind(p: { kind: FlagKind }) {
  const read = useRead("flags.list", {});
  const flags = read.data?.items.filter((f) => f.kind === p.kind) ?? [];
  const [first, ...rest] = flags.filter((f) => f.can_decide);
  return (
    <Page
      title={kinds[p.kind].many}
      crumbs={[{ name: t("Agents"), to: "/agents" }, { name: t("Odd behavior"), to: "/agents/flags" }]}
      actions={
        <>
          {flags[0] && <CorrectForGood about={`flag:${flags[0].id}`} />}
          {first && <Decide flag={first} also={rest.map((f) => f.id)} />}
        </>
      }
    >
      <p>{kinds[p.kind].why}</p>
      <Loaded read={read} empty={() => flags.length === 0 && <p className="muted">{t("Nothing of this kind waits for a person any more.")}</p>}>
        {() => (
          <Rows label={kinds[p.kind].many} cells={3}>
            {flags.map((f) => (
              <FlagRow key={f.id} flag={f} />
            ))}
          </Rows>
        )}
      </Loaded>
    </Page>
  );
}

/**
 * Work that nobody asked for (NAV-15), one line for each agent, because one that does this does it again.
 * What two agents undo of each other is listed as that already.
 */
function useUnasked(): { first: WishAstray; more: number }[] {
  const items = useRead("wish.astray", {}).data?.items ?? [];
  const troubles = useRead("trouble.list", {}).data?.items ?? [];
  const listed = new Set(troubles.flatMap((x) => x.signs.map((s) => s.on)));
  const each = new Map<string, { first: WishAstray; more: number }>();
  for (const i of items.filter((i) => i.trouble === "unasked" && !listed.has(i.about))) {
    const known = each.get(i.by);
    if (known) known.more += 1;
    else each.set(i.by, { first: i, more: 0 });
  }
  return [...each.values()];
}
function UnaskedRow(p: { of: { first: WishAstray; more: number }; among?: boolean }) {
  const { first, more } = p.of;
  const { kind, id } = useKind(first.about);
  return (
    <Row
      to={kind?.to(id) ?? "/agents/flags"}
      title={p.among ? t("Nobody asked for this: {title}", { title: first.title }) : first.title}
      cells={[
        <Who key="by" id={first.by} />,
        <>
          {first.merged && <span>{t("Merged without a person")}</span>}
          {more > 0 && <span>{plural(more, { one: "and {n} more of its changes", other: "and {n} more of its changes" })}</span>}
        </>,
        <Time key="at" at={first.since} style="age" />,
      ]}
    />
  );
}

/** One thing holds up several agents, so one person may be able to end it for all of them. */
function ObstacleRow(p: { of: ReturnType<typeof useSharedObstacles>[number] }) {
  const { words, agents, last } = p.of;
  const { kind, id } = useKind(last.about);
  return (
    <Row
      to={kind?.to(id) ?? "/agents"}
      title={t("Agents wrote the same and fell silent: “{quote}”", { quote: words })}
      cells={[plural(agents, { one: "{n} agent", other: "{n} agents" }), t("Not heard from since"), <Time key="at" at={last.quiet_since ?? last.since} style="age" />]}
    />
  );
}

/** What waits for a person about one agent, first on its page. */
export function FlagsOf(p: { agent: string }) {
  const flags = useRead("flags.list", { agent: p.agent }).data?.items ?? [];
  const way = (useRead("trouble.list", {}).data?.items ?? []).filter((x) => x.agents.includes(p.agent));
  if (flags.length + way.length === 0) return null;
  return (
    <Section title={t("Odd behavior")}>
      <Rows label={t("Odd behavior")} cells={3}>
        {flags.map((f) => (
          <FlagRow key={f.id} flag={f} of={p.agent} />
        ))}
        {way.map((x) => (
          <TroubleRow key={x.id} of={x} />
        ))}
      </Rows>
    </Section>
  );
}

/** What waits for a person, first on the page of all agents. */
export function OpenFlags() {
  const open = useRead("flags.list", {}).data;
  const way = useRead("trouble.list", {}).data?.items ?? [];
  const unasked = useUnasked();
  const shared = useSharedObstacles();
  const { full } = usePrefs();
  if (!open) return null;
  const all = <Link to="/agents/flags">{open.items.length + way.length + unasked.length > 0 ? t("See all") : t("What is watched for")}</Link>;
  if (open.items.length + way.length + unasked.length + shared.length === 0)
    return (
      <p className="muted">
        {t("No odd behavior is waiting for a person.")} {all}
      </p>
    );
  return (
    <Section title={t("Odd behavior")} actions={all}>
      <Rows label={t("Odd behavior")} cells={3}>
        <FlagRows flags={open.items} most={5} waiting={!full} />
        {way.slice(0, 5).map((x) => (
          <TroubleRow key={x.id} of={x} />
        ))}
        {shared.slice(0, 5).map((x) => (
          <ObstacleRow key={x.words} of={x} />
        ))}
        <UnaskedInShort all={unasked} />
      </Rows>
    </Section>
  );
}

/** Among everything else that is odd, several agents that did this are one line, as with flags of one kind. */
function UnaskedInShort(p: { all: ReturnType<typeof useUnasked> }) {
  const [first, ...rest] = p.all;
  if (!first) return null;
  if (rest.length === 0) return <UnaskedRow of={first} among />;
  const latest = Math.max(...p.all.map((x) => x.first.since));
  return (
    <Row
      to="/agents/flags#unasked"
      title={t("Agents did what nobody asked for")}
      cells={[plural(p.all.length, { one: "{n} agent", other: "{n} agents" }), p.all.some((x) => x.first.merged) && t("Merged without a person"), <Time key="at" at={latest} style="age" />]}
    />
  );
}

export function FlagList() {
  const { which = "" } = useParams();
  return which in kinds ? <SameKind kind={which as FlagKind} /> : <AllFlags which={which} />;
}
function AllFlags(p: { which: string }) {
  const { which } = p;
  const decided = which === "decided";
  const read = useRead("flags.list", { decided });
  const unasked = useUnasked();
  return (
    <AreaPage at="/agents/flags" actions={<Link to={decided ? "/agents/flags" : "/agents/flags/decided"} className="button">{decided ? t("What waits for a person") : t("Decided earlier")}</Link>}>
      <Section title={decided ? t("Decided earlier") : t("Waits for a person")}>
        <Loaded read={read} empty={(x) => x.items.length === 0 && <p className="muted">{decided ? t("Nobody has decided about a flag that you can see.") : t("Nothing is waiting. That does not mean that nothing is wrong: below is what is watched for, and what is not.")}</p>}>
          {(x) => (
            <Rows label={decided ? t("Decided earlier") : t("Waits for a person")} cells={3}>
              {decided ? x.items.map((f) => <FlagRow key={f.id} flag={f} />) : <FlagRows flags={x.items} />}
            </Rows>
          )}
        </Loaded>
      </Section>
      {decided ? <SettledTroubles /> : <Troubles />}
      {!decided && unasked.length > 0 && (
        <Section id="unasked" title={t("Nobody asked for this")}>
          <p className="muted">{t("As far as the record shows, no person, ticket or goal is behind this work. Open it to say that you want it, or to stop it or take it back.")}</p>
          <Rows label={t("Nobody asked for this")} cells={3}>
            {unasked.map((x) => (
              <UnaskedRow key={x.first.about} of={x} />
            ))}
          </Rows>
        </Section>
      )}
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
      <CheckField name="other" label={t("Someone else has to decide")} tell={t("Whoever answers for an agent involved cannot decide about its flags.")} defaultChecked={p.policy.other_than_sponsor} />
      <TextField name="reason" label={t("Why")} tell={t("Everyone whom this affects can read it.")} rows={2} required />
    </FormButton>
  );
}

const watched = (on: number, all: number): string => (on === all ? t("all {n}", { n: all }) : t("{on} of {n}, the others are turned off", { on, n: all }));
function Watched() {
  const read = useRead("flags.watched", {});
  return (
    <Loaded read={read}>
      {(x) => {
        const last = x.changes.at(-1);
        return (
          <>
            <Section title={t("What is watched for")} folded note={watched(x.kinds.filter((k) => k.on).length, x.kinds.length)} actions={x.can_change && <PolicyForm key={x.changes.length} policy={x.policy} />}>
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
            <Section title={t("What nobody watches for")} folded note={number(x.not_watched.length)}>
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

function Decide(p: { flag: FlagOut; also?: string[] }) {
  const { flag } = p;
  const last = flag.decisions.at(-1);
  if (!flag.can_decide) return last ? null : <p className="muted">{t("A person who answers for an agent involved, or manages the places where this happened, has to decide.")}</p>;
  return (
    <FormButton
      op="flags.decide"
      primary={!last}
      editing={`flag:${flag.id}`}
      label={p.also?.length ? t("Decide about all") : last ? t("Decide again") : t("Decide")}
      submit={t("Decide")}
      input={(form) => ({ flag: flag.id, also: p.also ?? [], harmless: form.get("outcome") === "harmless", reason: String(form.get("reason")) })}
    >
      <SelectField
        name="outcome"
        label={t("What was it?")}
        choose
        options={[
          { value: "harmless", name: t("Harmless: nothing was wrong") },
          { value: "problem", name: t("A problem: it has to be repaired") },
        ]}
      />
      <TextField name="reason" label={t("Why")} tell={t("For whoever looks at this later. It stays on record.")} rows={3} required />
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
  // A version that was there when it was called a problem is no repair.
  const later = x && x.versions > Math.max(0, ...flag.decisions.filter((d) => !d.harmless).map((d) => d.covers?.[`pull:${id}`] ?? 0));
  return (
    <li>
      <Reference subject={`pull:${id}`} />{" "}
      {x?.state === "merged" && problem && <Link to={`/pulls/${id}`}>{t("It is merged already. Take it back")}</Link>}
      {x && x.state !== "merged" && x.state !== "closed" && problem && (accepted ? <StatusMark mark="done" tone="good">{t("This version was accepted as repaired")}</StatusMark> : !later ? <span className="muted">{t("Waits for a repaired version")}</span> : flag.can_decide && <Act op="flags.accept" input={{ flag: flag.id, version: x.head }} label={t("Accept the version it has now")} />)}
    </li>
  );
}

/** Ends it in one step, for an agent that no run of ours can be stopped of. */
function StopIt(p: { flag: FlagOut }) {
  const { agents, runs, kind } = p.flag;
  const agent = agents.length === 1 && runs.length === 0 ? agents[0] : undefined;
  const x = useRead("agents.get", { agent: agent ?? "" }, agent !== undefined).data;
  if (!agent || !x) return null;
  if (x.paused) return <StatusMark mark="paused" tone="wait">{t("Paused")}</StatusMark>;
  return x.can_pause ? <PauseAgent agent={agent} elsewhere={!x.agent} because={kinds[kind].many} /> : null;
}
/** The same again and again, with no place in a record to tell them apart, is one line. */
function together(seen: Seen[]): { first: Seen; last: Seen; times: number }[] {
  const all: { first: Seen; last: Seen; times: number }[] = [];
  for (const s of seen) {
    const same = s.run ? undefined : all.find((x) => !x.first.run && x.first.agent === s.agent && x.first.on === s.on && what(x.first) === what(s));
    if (same) {
      same.times += 1;
      same.last = s;
    } else all.push({ first: s, last: s, times: 1 });
  }
  return all;
}

function One(p: { flag: FlagOut }) {
  const { flag } = p;
  const reaches = flag.reaches ?? [];
  return (
    <>
      <p>{kinds[flag.kind].why}</p>
      {flag.hidden && <Notice title={t("Some of it is not shown")}>{t("A part of this happened where you cannot read.")}</Notice>}
      <Section title={t("What happened")}>
        <ol className="record">
          {together(flag.seen).map(({ first: s, last, times }, i) => (
            <li key={i}>
              <Time at={s.at} style="clock" />
              <div>
                {s.agent && (
                  <NamesLead value>
                    <Who id={s.agent} />
                  </NamesLead>
                )}{" "}
                <span dir="auto">{what(s)}</span>{" "}
                {times > 1 && (
                  <span>
                    <Tag>{plural(times, { one: "{n} time", other: "{n} times" })}</Tag> <span className="muted small">{rich("the last {when}", { when: <Time key="last" at={last.at} style="clock" /> })}</span>
                  </span>
                )}{" "}
                {s.run && <Link to={`/agents/run/${s.run}${s.line == null ? "" : `#line-${s.line}`}`}>{s.line == null ? t("See the run") : t("See it in its record")}</Link>}
                {s.on && <Reference subject={s.on} />}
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
          ...(flag.runs.length > 0 ? [[t("Runs involved"), <span key="runs">{flag.runs.map((r, i) => <Link key={r} to={`/agents/run/${r}`}>{t("Run {n}", { n: i + 1 })} </Link>)}</span>] as [string, ReactNode]] : []),
          [t("Agents involved"), <span key="agents">{flag.agents.map((a) => <Who key={a} id={a} />)}</span>],
          ...(flag.earlier ? [[t("The same before"), <Reference key="earlier" subject={`flag:${flag.earlier}`} />] as [string, ReactNode]] : []),
        ]}
      />
    </>
  );
}

/** What happened in short, each kind of thing once, with the way to decide about it. Shown wherever the flag is named. */
export function FlagInShort(p: { id: string }) {
  const f = useRead("flags.get", { flag: p.id }).data;
  const all = useRead("flags.list", {}).data?.items ?? [];
  if (!f) return null;
  // From three on they are one line on Now, and are decided about at once.
  const same = all.filter((x) => x.kind === f.kind && x.can_decide);
  if (f.decisions.length === 0 && same.length > 2 && new Set(same.flatMap((x) => x.agents)).size > 2)
    return (
      <div className="flag-short">
        <Rows label={kinds[f.kind].many} cells={3}>
          {same.map((x) => (
            <FlagRow key={x.id} flag={x} of={x.agents[0] ?? ""} waiting />
          ))}
        </Rows>
        <p className="muted">{kinds[f.kind].why}</p>
        <Decide flag={f} also={same.filter((x) => x.id !== f.id).map((x) => x.id)} />
      </div>
    );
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
      {last ? <Outcome flag={f} /> : <div className="actions"><Decide key={f.decisions.length} flag={f} /><StopIt flag={f} /></div>}
    </div>
  );
}

export function OneFlag() {
  const { id = "" } = useParams();
  const read = useRead("flags.get", { flag: id });
  return (
    <Loaded read={read}>
      {(f) => (
        <ObjectPage subject={`flag:${f.id}`} title={f.title} crumbs={[{ name: t("Agents"), to: "/agents" }, { name: t("Odd behavior"), to: "/agents/flags" }]} status={<Outcome flag={f} />} actions={<><CorrectForGood about={`flag:${f.id}`} />{f.decisions.length === 0 && <StopIt flag={f} />}<Decide key={f.decisions.length} flag={f} /></>}>
          <One flag={f} />
        </ObjectPage>
      )}
    </Loaded>
  );
}
