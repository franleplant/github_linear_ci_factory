// Agents that get in each other's way (FAC-37). It is apart from flags: nobody did wrong, nothing is
// held up, and it goes away by itself when it ends.
import { Link, useParams } from "react-router";
import { useRead } from "../../api/client";
import type { SignShown, TroubleKind, TroubleOut } from "../../api/ops.gen";
import { fromServer, number, plural, t } from "../../text";
import { By, CheckField, Facts, FormButton, Loaded, ObjectPage, Reference, Row, Rows, Section, StatusMark, Tag, TextField, Time, Who, useKind, useMembers, usePrefs } from "../../ui";
import { CorrectForGood } from "./Corrections";
import { PauseAgent } from "./List";
import { dollars } from "./parts";

const kinds: Record<TroubleKind, { name: string; why: string; end: string }> = {
  undone: {
    name: t("Agents undo each other's changes"),
    why: t("The same lines were changed, changed back, and changed again. Each merge looks fine by itself, but together they are no progress."),
    end: t("Say which of the two stands."),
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
};

/** What it is about, beside its name. What someone said is part of the title instead. */
function Short(p: { of: TroubleOut }) {
  const x = p.of;
  const file = x.signs.find((s) => s.what)?.what;
  if (x.kind === "undone" && file) return <bdi className="mono small">{file}</bdi>;
  return x.about.startsWith("ticket:") ? <Reference subject={x.about} plain /> : null;
}
export function troubleTitle(x: TroubleOut): string {
  const says = x.signs.find((s) => s.says)?.says;
  return says ? t("{what}: “{quote}”", { what: kinds[x.kind].name, quote: says }) : kinds[x.kind].name;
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
        <>
          <Short of={x} /> {x.cost != null && <span>{dollars(x.cost)}</span>}
        </>,
        <Time key="at" at={x.last} style="age" />,
      ]}
    />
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
        <Who id={s.agent} /> {s.says ? <Said at={at} says={s.says} /> : <>{p.kind === "undone" && s.what && <bdi className="mono small">{s.what}</bdi>} {at && <Reference subject={at} />} {p.stands && <Tag>{t("Stands now")}</Tag>}</>}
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
          <Showed key={`${s.on} ${s.what ?? ""}`} of={s} kind={x.kind} stands={last.get(s.what) === s} />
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

function Tell(p: { of: TroubleOut }) {
  const x = p.of;
  const kept = (x.kept ?? []).filter((k) => k.can_retire);
  const quote = x.kind === "invented" ? x.signs.find((s) => s.says)?.says : undefined;
  return (
    <FormButton op="trouble.settle" primary editing={`trouble:${x.id}`} label={t("Tell them what to do")} submit={t("Send")} input={(form) => ({ trouble: x.id, say: String(form.get("say")), retire: kept.filter((k) => form.get(`retire:${k.fact}`) != null).map((k) => k.fact) })}>
      <TextField name="say" label={kinds[x.kind].end} hint={t("All agents in this get it as a direct message from you.")} rows={3} required defaultValue={quote ? t("This is not a rule, because nobody set it: “{quote}”", { quote }) : ""} />
      {kept.map((k) => (
        <CheckField key={k.fact} name={`retire:${k.fact}`} defaultChecked label={t("Also end the saved fact “{text}”", { text: k.text })} hint={t("Otherwise agents that start there later still get it.")} />
      ))}
    </FormButton>
  );
}

/** What shows it and what ends it, on Now. */
export function TroubleInShort(p: { id: string }) {
  const x = useRead("trouble.get", { trouble: p.id }).data;
  if (!x) return null;
  return (
    <div className="flag-short">
      <p className="muted">{kinds[x.kind].why}</p>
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
            <p>{kind.why}</p>
            <Section title={t("What shows it")}>
              <Shown of={x} />
              <Kept of={x} />
              {x.kind === "invented" && <Link to="/agents/rules">{t("See the rules that people agreed to, or propose this one")}</Link>}
              {x.hidden && <p className="muted">{t("Some of it is in places that you cannot read.")}</p>}
            </Section>
            {x.open && x.can_pause.length > 0 && (
              <details open={full || x.can_pause.length === 1}>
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
            {x.settled && (
              <p className="small muted">
                {t("Settled by")} <By of={x.settled.by} /> <Time at={x.settled.at} />
              </p>
            )}
          </ObjectPage>
        );
      }}
    </Loaded>
  );
}
