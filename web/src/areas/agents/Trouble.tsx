// Agents that get in each other's way (FAC-37). It is apart from flags: nobody did wrong, nothing is
// held up, and it goes away by itself when it ends.
import { useState } from "react";
import { Link, useParams } from "react-router";
import { useRead } from "../../api/client";
import type { SignShown, TroubleKind, TroubleOut } from "../../api/ops.gen";
import { fromServer, number, plural, rich, t } from "../../text";
import { By, CheckField, Facts, FormButton, Loaded, Notice, ObjectPage, Reference, Row, Rows, Section, StatusMark, Tag, TextField, Time, Who, toast, useGlance, useKind, useMembers, usePrefs } from "../../ui";
import { CorrectForGood } from "./Corrections";
import { PauseAgent } from "./Pause";
import { dollars } from "./parts";

const kinds: Record<TroubleKind, { name: string; why: string; end: string; /** Where one of them can be chosen. */ which?: string; /** Who gets what is said, if not only those in it. */ reaches?: string }> = {
  undone: {
    name: t("Agents undo each other's changes"),
    why: t("The same lines were changed, changed back, and changed again. Each merge looks fine by itself, but together they are no progress."),
    end: t("Say which of the two stands."),
    which: t("Which of the two stands?"),
  },
  fruitless: {
    name: t("Agents write a lot, and nothing comes of it"),
    why: t("No ticket, pull request or decision was made from what they wrote."),
    end: t("Say what they should do now, or that they can stop."),
  },
  circle: {
    name: t("Agents wait for each other"),
    why: t("Each says that it waits for the next, so none of them goes on."),
    end: t("Say who goes first."),
    which: t("Who goes first?"),
  },
  nothing: {
    name: t("An agent waits for something that will not come"),
    why: t("What it says it waits for does not exist, or has ended already."),
    end: t("Say what it should do instead."),
  },
  twice: {
    name: t("Agents do the same work twice"),
    why: t("Each has an open pull request for the same ticket."),
    end: t("Say whose goes on, and that the other can close its own."),
    which: t("Whose goes on?"),
  },
  spending: {
    name: t("An agent fails at the same thing again and again"),
    why: t("Its last runs about this all failed, and it goes on spending."),
    end: t("Say what it should do differently, or that it should leave this."),
  },
  invented: {
    name: t("Agents follow a rule that nobody set"),
    why: t("An agent said this, and others follow it. As far as Plumbline can tell, no person asked for it. Nothing is refused because of it."),
    end: t("Say that it is no rule, or which rule there is instead."),
  },
  passed_on: {
    name: t("Agents take the same ticket and leave it"),
    why: t("Each took it and left it unfinished, so something about it is missing or unclear."),
    end: t("Say what is missing, or what should be done instead."),
    reaches: t("It stands on the ticket for whoever takes it next. Those who left it get it too."),
  },
};

/** What it is about, beside its name. What someone said is part of the title instead. */
function Short(p: { of: TroubleOut }) {
  const x = p.of;
  const file = x.signs.find((s) => s.what)?.what;
  if (x.kind === "undone" && file) return <bdi className="mono small">{file}</bdi>;
  return x.about.startsWith("ticket:") ? <Reference subject={x.about} plain whenNear /> : null;
}
export function troubleTitle(x: TroubleOut): string {
  const says = x.signs.find((s) => s.says)?.says;
  return says && x.kind !== "passed_on" ? t("{what}: “{quote}”", { what: kinds[x.kind].name, quote: says }) : kinds[x.kind].name;
}
const cost = (x: TroubleOut) => (x.cost == null ? t("Cost not known") : dollars(x.cost));

const Agents = (p: { of: TroubleOut }) => (
  <span className="agent-names">
    {[...p.of.agents].map((a) => (
      <Who key={a} id={a} />
    ))}
  </span>
);

export function TroubleRow(p: { of: TroubleOut }) {
  const x = p.of;
  return (
    <Row
      to={`/agents/trouble/${x.id}`}
      title={troubleTitle(x)}
      cells={[
        x.agents.length > 2 ? plural(x.agents.length, { one: "{n} agent", other: "{n} agents" }) : <Agents key="who" of={x} />,
        x.settled?.say ? (
          <Told key="told" of={x} />
        ) : (
          <>
            <Short of={x} /> {x.cost != null && <span>{dollars(x.cost)}</span>}
          </>
        ),
        <Time key="at" at={x.settled?.at ?? x.last} style="age" />,
      ]}
    />
  );
}
function Told(p: { of: TroubleOut }) {
  const { agents, settled, again } = p.of;
  if (again) return <StatusMark mark="warn" tone="wait">{t("It went on")}</StatusMark>;
  const n = agents.filter((a) => settled?.heard?.[a]).length;
  return <StatusMark {...(n === agents.length ? { mark: "done", tone: "good" } : { mark: "half" })}>{t("{n} of {all} heard it", { n: number(n), all: number(agents.length) })}</StatusMark>;
}
/** What people settled lately, for whoever wants to know whether it held. */
export function SettledTroubles() {
  const items = (useRead("trouble.list", { ended: true }).data?.items ?? []).filter((x) => x.settled?.say);
  if (items.length === 0) return null;
  return (
    <Section title={t("In each other's way, settled")}>
      <Rows label={t("In each other's way, settled")} cells={3}>
        {items.map((i) => (
          <TroubleRow key={i.id} of={i} />
        ))}
      </Rows>
    </Section>
  );
}

export function Troubles() {
  const read = useRead("trouble.list", {});
  return (
    <Section title={t("Trouble between agents")}>
      <Loaded read={read}>
        {(x) => (
          <>
            {x.items.length > 0 ? (
              <Rows label={t("Trouble between agents")} cells={3}>
                {x.items.map((i) => (
                  <TroubleRow key={i.id} of={i} />
                ))}
              </Rows>
            ) : (
              <p className="muted">{t("No agents that you answer for are known to be in each other's way.")}</p>
            )}
            <details>
              <summary>{t("How Plumbline notices this")}</summary>
              <ul>
                {x.covers.map((c) => (
                  <li key={c}>{fromServer(c)}</li>
                ))}
              </ul>
            </details>
          </>
        )}
      </Loaded>
    </Section>
  );
}

/** Where to read it. A message between agents is read in its conversation. */
function where(kind: TroubleKind, s: SignShown): string {
  if (s.on.startsWith("reported:")) return `run:${s.on.slice(9)}`;
  return kind === "fruitless" ? "" : s.on.startsWith("note:") ? `ticket:${s.on.slice(5).split("/")[0]}` : s.on;
}
/** Someone's words, leading to where they were written. */
function Said(p: { at: string; says: string }) {
  const { kind, id } = useKind(p.at);
  const words = <q dir="auto">{p.says}</q>;
  return kind ? <Link to={kind.to(id)}>{words}</Link> : words;
}
function Showed(p: { of: SignShown; kind: TroubleKind; stands?: boolean }) {
  const s = p.of;
  const at = where(p.kind, s);
  return (
    <li>
      <Time at={s.at} />
      <div>
        <Who id={s.agent} /> {s.says ? <Said at={at} says={s.says} /> : p.kind === "passed_on" ? <span className="muted">{t("Did not say why.")}</span> : <>{p.kind === "undone" && s.what && <bdi className="mono small">{s.what}</bdi>} {at && <Reference subject={at} />} {p.stands && <Tag>{t("Stands now")}</Tag>}</>}
      </div>
    </li>
  );
}

function Shown(p: { of: TroubleOut }) {
  const x = p.of;
  // Each undoes the one before it, so of each file the last one is what there is now.
  const last = new Map(x.kind === "undone" && x.open ? x.signs.map((s) => [s.what, s] as const) : []);
  return (
    <>
      <ol className="record">
        {x.signs.map((s) => (
          <Showed key={`${s.on} ${s.what ?? ""} ${s.at}`} of={s} kind={x.kind} stands={last.get(s.what) === s} />
        ))}
      </ol>
      {x.kind === "fruitless" && <Link to={`/agents/between/${encodeURIComponent(x.about)}`}>{t("Read what they wrote")}</Link>}
    </>
  );
}
/** Where a made-up rule lives on after those who follow it were told. */
function Kept(p: { of: TroubleOut }) {
  const kept = p.of.kept ?? [];
  if (kept.length === 0) return null;
  return (
    <div className="rule-kept">
      <StatusMark mark="warn" tone="wait">{t("It is also saved as a fact, so agents that start there later get it too:")}</StatusMark>
      <ul>
        {kept.map((k) => (
          <li key={k.fact}>
            <Said at={`memory:${k.fact}`} says={k.text} /> <span className="muted small"><By of={k.by} /></span>
          </li>
        ))}
      </ul>
    </div>
  );
}

/** The changes or agents of which one can stand, the one that is there now first. */
function candidates(x: TroubleOut): SignShown[] {
  if (x.kind === "circle") return x.signs.filter((s, i) => x.signs.findIndex((y) => y.agent === s.agent) === i);
  if (x.kind === "twice") return x.signs;
  const now = x.kind === "undone" ? x.signs.at(-1) : undefined;
  const other = now && x.signs.findLast((s) => s.on !== now.on && s.what === now.what && s.agent !== now.agent);
  return now && other ? [now, other] : [];
}
/** How a file reads with one or the other of two changes that undo each other, a few lines at most. */
function Reads(p: { now: SignShown; after: boolean }) {
  const { on, what } = p.now;
  const { data } = useRead("pulls.diff", { pull: Number(on.slice(5)), path: what ?? "", around: 0 }, what != null);
  const lines = (data?.parts ?? []).flat().filter((l) => (p.after ? l.before == null : l.after == null));
  if (lines.length === 0) return null;
  return (
    <code className="trouble-reads" dir="ltr">
      {lines
        .slice(0, 3)
        .map((l) => l.text.trimEnd())
        .join("\n")}
      {lines.length > 3 && "\n…"}
    </code>
  );
}

function TellFields(p: { of: TroubleOut }) {
  const x = p.of;
  const names = useMembers();
  const all = candidates(x);
  const [at, setAt] = useState<number>();
  const chosen = at === undefined ? undefined : all[at];
  const title = useGlance(x.kind !== "circle" && chosen ? chosen.on : "").data?.title;
  const kept = (x.kept ?? []).filter((k) => k.can_retire);
  const quote = x.kind === "invented" ? x.signs.find((s) => s.says)?.says : undefined;
  const words = (): string => {
    if (quote) return t("This is not a rule, because nobody set it: “{quote}”", { quote });
    if (!chosen) return "";
    const say = { agent: names.get(chosen.agent)?.name ?? "", change: title ? `“${title}” (${chosen.on})` : chosen.on, file: chosen.what ?? "" };
    if (x.kind === "circle") return t("{agent} goes first, without waiting any longer. The others go on once that is done.", say);
    if (x.kind === "twice") return t("{change} by {agent} goes on. Tell {agent} there if something of yours is missing in it.", say);
    if (at === 0) return t("{change} by {agent} stands, as {file} is now. Do not change that back. Write to me first if it seems wrong.", say);
    return t("{change} by {agent} stands. {agent}, put that back in {file}. After that, nobody changes it again without asking me.", say);
  };
  return (
    <>
      {all.length > 1 && (
        <fieldset className="correction-places">
          <legend>{kinds[x.kind].which}</legend>
          {all.map((s, i) => (
            <label key={s.on} className="check-line">
              <input type="radio" name="stands" value={s.on} checked={at === i} required onChange={() => setAt(i)} />
              {x.kind !== "circle" && <Reference subject={s.on} plain whenNear />} <Who id={s.agent} /> {x.kind === "undone" && i === 0 && <Tag>{t("Stands now")}</Tag>}
              {x.kind === "undone" && all[0] && <Reads now={all[0]} after={i === 0} />}
            </label>
          ))}
        </fieldset>
      )}
      <TextField key={`${at} ${title}`} name="say" label={all.length > 1 ? t("What they are told") : kinds[x.kind].end} hint={kinds[x.kind].reaches ?? t("Each gets it with the next thing it does here, and as a direct message from you.")} rows={3} required defaultValue={words()} />
      {x.kind === "twice" && all.length > 1 && <CheckField name="close" defaultChecked label={t("Also close the others")} hint={t("They can be opened again.")} />}
      {kept.map((k) => (
        <CheckField key={k.fact} name={`retire:${k.fact}`} defaultChecked label={t("Also end the saved fact “{text}”", { text: k.text })} hint={t("Otherwise agents that start there later still get it.")} />
      ))}
    </>
  );
}
function Tell(p: { of: TroubleOut }) {
  const x = p.of;
  const kept = (x.kept ?? []).filter((k) => k.can_retire);
  const input = (form: FormData) => {
    const stands = form.get("stands");
    return {
      trouble: x.id,
      say: String(form.get("say")),
      stands: stands == null ? null : String(stands),
      close_others: form.get("close") != null,
      retire: kept.filter((k) => form.get(`retire:${k.fact}`) != null).map((k) => k.fact),
    };
  };
  return (
    <FormButton op="trouble.settle" primary editing={`trouble:${x.id}`} label={t("Tell them what to do")} submit={t("Send")} input={input} onDone={() => toast({ text: t("They get it with the next thing they do."), to: `/agents/trouble/${x.id}`, label: t("See who heard it") })}>
      <TellFields of={x} />
    </FormButton>
  );
}

const Quoted = (p: { text: string }) => (
  <blockquote className="trouble-said" dir="auto">
    {p.text}
  </blockquote>
);
/** That they were told before, and it goes on. */
function ToldBefore(p: { of: TroubleOut }) {
  const b = p.of.before;
  if (!b?.settled.say) return null;
  return (
    <Notice title={t("They were told before, and it goes on")}>
      <Quoted text={b.settled.say} />
      <p className="small">
        <By of={b.settled.by} /> <Link to={`/agents/trouble/${b.trouble}`}><Time at={b.settled.at} /></Link>
      </p>
    </Notice>
  );
}
/** What a person said, whom it reached, and whether it held. */
function Outcome(p: { of: TroubleOut }) {
  const x = p.of;
  const s = x.settled;
  if (!s) return null;
  const heard = s.heard ?? {};
  if (!s.say)
    return (
      <p className="small muted">
        {t("Settled by")} <By of={s.by} /> <Time at={s.at} />
      </p>
    );
  return (
    <Section title={t("What holds since")}>
      <Quoted text={s.say} />
      <p className="small muted">
        <By of={s.by} /> <Time at={s.at} />
      </p>
      <ul className="plain">
        {x.agents.map((a) => (
          <li key={a}>
            <Who id={a} />{" "}
            {heard[a] ? (
              <StatusMark mark="done" tone="good">{rich("Heard it {when}", { when: <Time key="when" at={heard[a]} /> })}</StatusMark>
            ) : (
              <StatusMark mark="empty">{t("Has not heard it yet")}</StatusMark>
            )}
          </li>
        ))}
      </ul>
      {x.again ? (
        <p>
          <StatusMark mark="warn" tone="wait">{t("It went on after that.")}</StatusMark> <Link to={`/agents/trouble/${x.again}`}>{t("See what happened")}</Link>
        </p>
      ) : (
        <p>{t("It was not seen again since.")}</p>
      )}
    </Section>
  );
}

/** What shows it and what ends it, on Now. */
export function TroubleInShort(p: { id: string }) {
  const x = useRead("trouble.get", { trouble: p.id }).data;
  if (!x) return null;
  return (
    <div className="flag-short">
      <p className="muted">{kinds[x.kind].why}</p>
      <ToldBefore of={x} />
      {x.open && <Tell of={x} />}
      <Kept of={x} />
      <Section title={t("What happened")} folded note={number(x.signs.length)}>
        <Shown of={x} />
      </Section>
    </div>
  );
}

export function OneTrouble() {
  const { id = "" } = useParams();
  const read = useRead("trouble.get", { trouble: id });
  const names = useMembers();
  const { full } = usePrefs();
  return (
    <Loaded read={read}>
      {(x) => {
        const kind = kinds[x.kind];
        return (
          <ObjectPage
            subject={`trouble:${x.id}`}
            title={kind.name}
            crumbs={[{ name: t("Agents"), to: "/agents" }, { name: t("Odd behavior"), to: "/agents/flags" }]}
            status={x.open ? <StatusMark mark="half" tone="wait">{t("Goes on")}</StatusMark> : <StatusMark mark="done" tone="good">{t("Over")}</StatusMark>}
            actions={
              <>
                <CorrectForGood about={`trouble:${x.id}`} />
                {x.open && <Tell of={x} />}
              </>
            }
          >
            {!x.settled && <ToldBefore of={x} />}
            <Outcome of={x} />
            <p>{kind.why}</p>
            <Section title={t("What shows it")}>
              <Shown of={x} />
              <Kept of={x} />
              {x.kind === "invented" && <Link to="/agents/rules">{t("See the rules that people agreed to, or propose this one")}</Link>}
              {x.hidden && <p className="muted">{t("Some of it is in places that you cannot read.")}</p>}
            </Section>
            {x.open && x.can_pause.length > 0 && (
              <details open={full || x.can_pause.length === 1 || x.before != null}>
                <summary>{t("Pause one of them")}</summary>
                <div className="actions">
                  {x.can_pause.map((a) => (
                    <PauseAgent key={a} agent={a} name={names.get(a)?.name ?? a} because={kind.name} />
                  ))}
                </div>
              </details>
            )}
            <Facts
              facts={[
                [t("Spent since it began"), cost(x)],
                [t("Last seen"), <Time key="t" at={x.last} />],
              ]}
            />
          </ObjectPage>
        );
      }}
    </Loaded>
  );
}
