// What agents told each other, by what came of it (FAC-29). The groups, the counts and the messages come
// from the record. Only the retelling is a model's, and it leads to the messages that it rests on.
import { Link, useParams } from "react-router";
import { useRead } from "../../api/client";
import type { CoinedTerm, AgentExchange as Exchange, ExchangeLine, Ops } from "../../api/ops.gen";
import { fromServer, list, number, plural, t } from "../../text";
import { Act, FormButton, Loaded, Notice, Page, Reference, Rows, Said, Section, StatusMark, TextField, Time, askOrigin, useExplained, useKind, useNames } from "../../ui";
import { AreaPage } from "./AreaPage";

type ExchangeOut = Ops["exchanges.get"]["output"];
const page = (id: string) => `/agents/between/${encodeURIComponent(id)}`;
const kinds: Record<ExchangeLine["kind"], string> = {
  direct: t("Direct message"),
  comment: t("Comment"),
  note: t("Note for whoever comes next"),
  fact: t("Shared fact"),
  asked: t("Asked a helper"),
  reported: t("Reported back"),
};
/** Without anything that came of it, a talk is known by who had it. */
const useTitle = () => {
  const name = useNames();
  return (x: Exchange) => (x.outcome ? titleOf(x) : list([...x.agents.slice(0, 3).map(name), ...(x.agents.length > 3 ? [plural(x.agents.length - 3, { one: "{n} more", other: "{n} more" })] : [])]));
};
const titleOf = (x: Exchange) => x.outcome?.title || (x.outcome ? t("Something you cannot read") : t("Led to nothing so far"));

function ExchangeRow(p: { of: Exchange }) {
  const x = p.of;
  const name = useNames();
  const title = useTitle()(x);
  const more = x.agents.length - 3;
  const flagged = x.flags.length;
  return (
    <li className="row between-row">
      <Link className="row-main" to={page(x.id)}>
        <span className="name" dir="auto">
          {x.says ?? title}
        </span>
      </Link>
      <span className="between-stands">
        {flagged > 0 ? (
          <StatusMark mark="warn" tone="bad">
            {plural(flagged, { one: "{n} thing to look at", other: "{n} things to look at" })}
          </StatusMark>
        ) : (
          <span className="muted small">{x.outcome ? fromServer(x.outcome.what) : titleOf(x)}</span>
        )}
      </span>
      {x.last && (
        <q className="between-last" dir="auto">
          {x.last}
        </q>
      )}
      <span className="meta">
          {x.says && x.outcome && <span dir="auto">{titleOf(x)} · </span>}
          {(x.says || x.outcome) && (
            <>
              <span dir="auto">{x.agents.slice(0, 3).map(name).join(", ")}</span>
              {more > 0 && <span> {plural(more, { one: "and {n} more", other: "and {n} more" })}</span>}
              {" · "}
            </>
          )}
          {plural(x.messages, { one: "{n} message", other: "{n} messages" })} · <Time at={x.last_at} />
      </span>
    </li>
  );
}

/** Whether one agent wrote to another. A note that nobody answered is not an exchange yet. */
const isTalk = (x: Exchange) => x.agents.length > 1 || x.id.startsWith("channel:") || x.flags.length > 0;

function Exchanges(p: { items: Exchange[] }) {
  const talks = p.items.filter(isTalk);
  const notes = p.items.filter((x) => !isTalk(x));
  return (
    <>
      {talks.length === 0 ? (
        <p className="muted">{t("No agent has answered another one lately.")}</p>
      ) : (
        <Rows label={t("What agents told each other")}>
          {talks.map((one) => (
            <ExchangeRow key={one.id} of={one} />
          ))}
        </Rows>
      )}
      {notes.length > 0 && (
        <details className="who-works-goal" open={talks.length === 0}>
          <summary>
            <strong>{t("Notes that no other agent answered")}</strong>
            <span className="muted small tabular">{number(notes.length)}</span>
          </summary>
          <Rows label={t("Notes that no other agent answered")}>
            {notes.map((one) => (
              <ExchangeRow key={one.id} of={one} />
            ))}
          </Rows>
        </details>
      )}
    </>
  );
}

/** The latest of it, on the first page of the area. Nothing is shown while there is none. */
export function LatestBetween() {
  const talks = useRead("exchanges.list", { limit: 200 }).data?.items.filter(isTalk) ?? [];
  if (talks.length === 0) return null;
  return (
    <Section title={t("What agents told each other")} folded note={plural(talks.length, { one: "{n} conversation", other: "{n} conversations" })} actions={<Link to="/agents/between">{t("All of it")}</Link>}>
      <Rows label={t("What agents told each other")}>
        {talks.slice(0, 4).map((one) => (
          <ExchangeRow key={one.id} of={one} />
        ))}
      </Rows>
    </Section>
  );
}

export function BetweenList() {
  // All there are: a talk between two agents is rare among the notes, and must not fall off the end.
  const read = useRead("exchanges.list", { limit: 200 });
  return (
    <AreaPage at="/agents/between">
      <Loaded read={read}>
        {(x) => (
          <>
            {x.items.length === 0 ? (
              <Notice title={t("No agent has written to another one yet")}>{t("What they write shows up here, by what came of it.")}</Notice>
            ) : (
              <Exchanges items={x.items} />
            )}
            {x.cut && <p className="muted small">{t("There are older ones. These are the latest.")}</p>}
            <p className="muted small">{fromServer(x.covers)}</p>
          </>
        )}
      </Loaded>
    </AreaPage>
  );
}

/** Leads to the messages that something rests on, by their numbers in the list below. */
function From(p: { ids: string[]; lines: ExchangeLine[] }) {
  return (
    <span className="between-from">
      {p.ids.map((id) => {
        const n = p.lines.findIndex((l) => l.id === id) + 1;
        return (
          n > 0 && (
            <a key={id} href={`#message-${n}`} aria-label={t("Message {n}", { n })}>
              {n}
            </a>
          )
        );
      })}
    </span>
  );
}

function Word(p: { exchange: string; of: CoinedTerm; lines: ExchangeLine[] }) {
  const x = p.of;
  const name = useNames();
  // What a person said once, for everyone, counts for more than what a model made of these messages.
  const known = useExplained().get(x.term.toLowerCase());
  return (
    <li>
      <p>
        <button type="button" className="explained-word" aria-haspopup="dialog" onClick={() => askOrigin(x.term)}>
          <b dir="auto">{x.term}</b>
        </button>
        : <span dir="auto">{known?.meaning ?? x.meaning}</span>
      </p>
      <p className="small muted between-who">
        {t("First used by")} <bdi>{name(x.by.member)}</bdi> <From ids={[x.first]} lines={p.lines} />
        {(known || x.corrected_by) && (
          <>
            {" · "}
            {t("Explained by")} <bdi>{name(known?.by.member ?? x.corrected_by?.member ?? "")}</bdi>
          </>
        )}{" "}
        {!known && <FormButton op="exchanges.explain" label={t("Correct")} submit={t("Save")} input={(form) => ({ exchange: p.exchange, term: x.term, meaning: String(form.get("meaning")) })}>
          <TextField name="meaning" label={t("What it means")} hint={t("It stays when this is retold again.")} defaultValue={x.meaning} rows={2} required autoFocus />
        </FormButton>}
      </p>
    </li>
  );
}

function Retelling(p: { of: ExchangeOut }) {
  const x = p.of;
  const r = x.retelling;
  const again = r != null && !r.writing;
  const button = !x.cannot && !r?.writing && <Act op="exchanges.retell" input={{ exchange: x.id }} label={again ? t("Retell again") : t("Retell in plain words")} />;
  const left = x.lines.filter((l) => l.left_out).length;
  return (
    <Section title={t("In plain words")} actions={(!r || r.behind > 0 || r.failed) && button}>
      {!r && <p className="muted">{x.cannot ? fromServer(x.cannot) : t("Nobody had this retold yet. A model does it, and each sentence leads to the messages it rests on.")}</p>}
      {r?.writing && <StatusMark mark="half">{t("A model is reading the messages")}</StatusMark>}
      {r?.failed && <p>{fromServer(r.failed)}</p>}
      {r && r.says.length > 0 && (
        <>
          <ul className="between-says">
            {r.says.map((s) => (
              <li key={s.text}>
                <span dir="auto">{s.text}</span> <From ids={s.from} lines={x.lines} />
              </li>
            ))}
          </ul>
          <p className="small muted">
            {t("Written by a model")} <Time at={r.at} />
            {left > 0 && <> · {plural(left, { one: "It leaves out {n} message, marked below", other: "It leaves out {n} messages, marked below" })}</>}
            {r.behind > 0 && <> · {plural(r.behind, { one: "{n} message is newer or changed", other: "{n} messages are newer or changed" })}</>}
          </p>
          {r.terms.length > 0 && (
            <>
              <h3>{t("Words they made up")}</h3>
              <ul className="between-says">
                {r.terms.map((w) => (
                  <Word key={w.term} exchange={x.id} of={w} lines={x.lines} />
                ))}
              </ul>
            </>
          )}
        </>
      )}
    </Section>
  );
}

function Message(p: { of: ExchangeLine; n: number }) {
  const l = p.of;
  const name = useNames();
  const [, id = ""] = l.id.split(/:(.*)/s);
  const { kind, id: which } = useKind(l.kind === "asked" || l.kind === "reported" ? `run:${id}` : l.kind === "note" || l.kind === "fact" ? l.talk : l.id);
  return (
    <li id={`message-${p.n}`}>
      <span className="muted">{p.n}</span>
      <div>
        <p className="small muted between-who">
          <b dir="auto">{name(l.by.member)}</b> · {kinds[l.kind]} · <Time at={l.at} />{" "}
          {kind && !l.gone && (
            <Link to={kind.to(which)}>
              {t("Open")} <span className="unseen">{t("Message {n}", { n: p.n })}</span>
            </Link>
          )}{" "}
          {l.left_out && <StatusMark mark="dashed">{t("Not in the retelling")}</StatusMark>}
        </p>
        {l.text != null ? <Said text={l.text} lines /> : <p className="muted">{l.gone ? t("This is gone from where it was written.") : t("This came from something that you cannot read.")}</p>}
      </div>
    </li>
  );
}

export function OneExchange() {
  const { id = "" } = useParams();
  const read = useRead("exchanges.get", { exchange: id });
  const title = useTitle();
  return (
    <Loaded read={read}>
      {(x) => (
        <Page title={title(x)} crumbs={[{ name: t("Agents"), to: "/agents/all" }, { name: t("Between agents"), to: "/agents/between" }]}>
          {x.outcome ? <p><Reference subject={x.outcome.about} /></p> : <p>{t("Nothing came of this so far.")}</p>}
          {x.flags.map((f) => (
            <p key={f}>
              <StatusMark mark="warn" tone="bad">{t("A person should look at this:")}</StatusMark> <Reference subject={f} />
            </p>
          ))}
          <Retelling of={x} />
          <Section title={t("What they wrote")}>
            <ol className="between-lines">
              {x.lines.map((l, i) => (
                <Message key={l.id} of={l} n={i + 1} />
              ))}
            </ol>
            <p className="muted small">{fromServer(x.covers)}</p>
          </Section>
        </Page>
      )}
    </Loaded>
  );
}
