// Agents that get in each other's way (FAC-37). It is apart from flags: nobody did wrong, nothing is
// held up, and it goes away by itself when it ends.
import { Link, useParams } from "react-router";
import { useRead } from "../../api/client";
import type { SignShown, TroubleKind, TroubleOut } from "../../api/ops.gen";
import { fromServer, plural, t } from "../../text";
import { By, Facts, FormButton, Loaded, Page, Reference, Row, Rows, Section, StatusMark, TextField, Time, Who, useMembers } from "../../ui";
import { PauseAgent } from "./List";
import { dollars } from "./parts";

const kinds: Record<TroubleKind, { name: string; why: string; end: string }> = {
  undone: {
    name: t("Undo each other's changes"),
    why: t("The same lines were changed, changed back, and changed again. Each merge looks fine by itself, but together they are no progress."),
    end: t("Say which of the two stands."),
  },
  fruitless: {
    name: t("Write a lot, and nothing comes of it"),
    why: t("No ticket, pull request or decision was made from what they wrote."),
    end: t("Say what they should do now, or that they can stop."),
  },
  circle: {
    name: t("Wait for each other"),
    why: t("Each says that it waits for the next, so none of them goes on."),
    end: t("Say who goes first."),
  },
  nothing: {
    name: t("Waits for something that will not come"),
    why: t("What it says it waits for does not exist, or has ended already."),
    end: t("Say what it should do instead."),
  },
  twice: {
    name: t("Do the same work twice"),
    why: t("Each has an open pull request for the same ticket."),
    end: t("Say whose goes on, and that the other can close its own."),
  },
  spending: {
    name: t("Fails at the same thing again and again"),
    why: t("Its last runs about this all failed, and it goes on spending."),
    end: t("Say what it should do differently, or that it should leave this."),
  },
  invented: {
    name: t("Follow a rule that nobody set"),
    why: t("An agent said this, and others hold to it. No rule in force and no message of a person asks for it, as far as Plumbline can tell, and it refuses nothing because of it."),
    end: t("Say that it is no rule, or what holds instead."),
  },
};

/** The first thing that shows it, in one line. */
function Short(p: { of: TroubleOut }) {
  const x = p.of;
  const says = x.signs.find((s) => s.says)?.says;
  if (says) return <q dir="auto">{says}</q>;
  const file = x.signs.find((s) => s.what)?.what;
  if (x.kind === "undone" && file) return <bdi className="mono small">{file}</bdi>;
  return x.about.startsWith("ticket:") ? <Reference subject={x.about} plain /> : null;
}
const cost = (x: TroubleOut) => (x.cost == null ? t("Cost not known") : dollars(x.cost));

function TroubleRow(p: { of: TroubleOut }) {
  const x = p.of;
  return (
    <Row
      to={`/agents/trouble/${x.id}`}
      title={kinds[x.kind].name}
      meta={
        <>
          {[...x.agents].map((a) => (
            <Who key={a} id={a} />
          ))}{" "}
          <Short of={x} /> · {cost(x)} · <Time at={x.last} />
        </>
      }
    />
  );
}

/** One line for the first page. Nothing at all if there is nothing. */
export function TroublesInShort() {
  const n = useRead("trouble.list", {}).data?.items.length ?? 0;
  if (n === 0) return null;
  return (
    <p>
      <Link to="/agents/flags">{plural(n, { one: "In {n} case, agents are in each other's way", other: "In {n} cases, agents are in each other's way" })}</Link>
    </p>
  );
}

export function Troubles() {
  const read = useRead("trouble.list", {});
  return (
    <Section title={t("In each other's way")}>
      <Loaded read={read}>
        {(x) => (
          <>
            {x.items.length > 0 ? (
              <Rows label={t("In each other's way")}>
                {x.items.map((i) => (
                  <TroubleRow key={i.id} of={i} />
                ))}
              </Rows>
            ) : (
              <p className="muted">{t("No agents that you answer for are known to be in each other's way.")}</p>
            )}
            <details>
              <summary>{t("What is looked for")}</summary>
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
function Showed(p: { of: SignShown; kind: TroubleKind }) {
  const s = p.of;
  const at = where(p.kind, s);
  return (
    <li>
      <Time at={s.at} />
      <div>
        <Who id={s.agent} /> {s.says ? <q dir="auto">{s.says}</q> : p.kind === "undone" && s.what ? <bdi className="mono small">{s.what}</bdi> : null} {at && <Reference subject={at} plain={s.says != null} />}
      </div>
    </li>
  );
}

export function OneTrouble() {
  const { id = "" } = useParams();
  const read = useRead("trouble.get", { trouble: id });
  const names = useMembers();
  return (
    <Loaded read={read}>
      {(x) => {
        const kind = kinds[x.kind];
        const quote = x.kind === "invented" ? x.signs.find((s) => s.says)?.says : undefined;
        return (
          <Page
            title={kind.name}
            crumbs={[{ name: t("Agents"), to: "/agents" }, { name: t("Odd behavior"), to: "/agents/flags" }]}
            actions={
              x.open && (
                <FormButton op="trouble.settle" primary editing={`trouble:${x.id}`} label={t("Tell them what holds")} submit={t("Send")} input={(form) => ({ trouble: x.id, say: String(form.get("say")) })}>
                  <TextField name="say" label={kind.end} hint={t("All agents in this get it as a direct message from you.")} rows={3} required defaultValue={quote ? t("This is not a rule, because nobody set it: “{quote}”", { quote }) : ""} />
                </FormButton>
              )
            }
          >
            <p>
              {x.open ? <StatusMark mark="half" tone="wait">{t("Goes on")}</StatusMark> : <StatusMark mark="done" tone="good">{t("Over")}</StatusMark>} {kind.why}
            </p>
            <Section title={t("What shows it")}>
              <ol className="record">
                {x.signs.map((s) => (
                  <Showed key={`${s.on} ${s.what ?? ""}`} of={s} kind={x.kind} />
                ))}
              </ol>
              {x.kind === "fruitless" && <Link to={`/agents/between/${encodeURIComponent(x.about)}`}>{t("Read what they wrote")}</Link>}
              {x.kind === "invented" && <Link to="/agents/rules">{t("See the rules that people agreed to, or propose this one")}</Link>}
              {x.hidden && <p className="muted">{t("Some of it is in places that you cannot read.")}</p>}
            </Section>
            {x.open && x.can_pause.length > 0 && (
              <div className="actions">
                {x.can_pause.map((a) => (
                  <PauseAgent key={a} agent={a} name={names.get(a)?.name ?? a} because={kind.name} />
                ))}
              </div>
            )}
            <Facts
              facts={[
                [t("Agents"), <span key="a">{[...x.agents].map((a) => <Who key={a} id={a} />)}</span>],
                [t("Spent since it began"), cost(x)],
                [t("Last seen"), <Time key="t" at={x.last} />],
              ]}
            />
            {x.settled && (
              <p className="small muted">
                {t("Settled by")} <By of={x.settled.by} /> <Time at={x.settled.at} />
              </p>
            )}
          </Page>
        );
      }}
    </Loaded>
  );
}
