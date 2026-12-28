// One search over everything (NAV-5). What is looked for is in the address, so it can be sent to
// someone, who then sees what they can read of it.
import { CircleHelp, Hand, MessageCircleQuestion, Search as SearchIcon, X } from "lucide-react";
import { type ReactNode, useDeferredValue, useEffect, useRef, useState } from "react";
import { Link, Route, Routes, useSearchParams } from "react-router";
import { useRead } from "../../api/client";
import type { FoundThing, ThingStands } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Keys, Loaded, More, Notice, Nowhere, Page, Reference, RefusalText, Rows, Tag, Time, askOrigin, nameIn, useCommand, useKind, useMembers, useTeams, WithNames } from "../../ui";
import { CodeResults, InCode } from "../code/Search";
import { Answer, Before, useAsking } from "./Answer";
import { Suggestion, useTelling } from "./Suggestion";
import "./search.css";

/** What people call each kind there is to look for, in the order they are offered. */
const kinds = (): [string, string][] => [
  ["ticket", t("Tickets")],
  ["pull", t("Pull requests")],
  ["message", t("Messages")],
  ["decision", t("Decisions")],
  ["claim", t("Claims and evidence")],
  ["release", t("Releases")],
  ["deployment", t("Deployments")],
  ["project", t("Projects")],
  ["initiative", t("Goals")],
  ["document", t("Documents")],
  ["run", t("Runs")],
  ["workflow", t("Workflows")],
  ["code", t("Code")],
  ["repo", t("Repositories")],
  ["member", t("Members")],
  ["topic", t("Questions about code")],
  ["advisory", t("Advisories")],
  ["vulnerability", t("Private reports")],
  ["proposal", t("Proposed work")],
  ["direction", t("Changes of direction")],
  ["template", t("Templates")],
  ["schedule", t("Recurring tickets")],
  ["view", t("Views")],
  ["dashboard", t("Dashboards")],
  ["customer", t("Customers")],
  ["cycle", t("Cycles")],
  ["queue", t("Merge queues")],
  ["import", t("Imports")],
  ["outgoing_address", t("Outgoing requests")],
  ["memory", t("Saved facts")],
];
const DAY = 86_400_000;
const times = (): [string, string][] => [
  ["1", t("Since yesterday")],
  ["7", t("In the last week")],
  ["30", t("In the last month")],
  ["365", t("In the last year")],
];

function Where(p: { place: string }) {
  const teams = useTeams();
  if (p.place.startsWith("team:")) return <bdi>{teams.get(p.place.slice(5)) ?? p.place.slice(5)}</bdi>;
  if (p.place.startsWith("repo:")) return <Reference subject={p.place} plain />;
  return null;
}

/** How it ended. What is still open is not marked. */
const ended = (): Record<Exclude<ThingStands, "open">, string> => ({
  merged: t("Merged"),
  closed: t("Closed"),
  done: t("Done"),
  cancelled: t("Cancelled"),
  duplicate: t("Duplicate"),
  answered: t("Answered"),
  expired: t("Not answered in time"),
  withdrawn: t("Withdrawn"),
  refused: t("Refused"),
  succeeded: t("Succeeded"),
  failed: t("Failed"),
  live: t("Live"),
  replaced: t("Replaced"),
  rolled_back: t("Rolled back"),
  archived: t("Archived"),
  checked: t("Checked"),
});

/** What was found around the words, without the title once more in front of it. */
function beyondTitle(thing: FoundThing): FoundThing["extract"] {
  const whole = thing.extract.map((x) => x.text).join("");
  if (!whole.startsWith(thing.title)) return thing.extract;
  // Neither does it begin with the comma that came after the title.
  let left = whole.length - whole.slice(thing.title.length).replace(/^[\s,.;:]+/, "").length;
  const rest = thing.extract.map((x) => {
    const cut = Math.min(left, x.text.length);
    left -= cut;
    return { ...x, text: x.text.slice(cut) };
  });
  return rest.filter((x) => x.text !== "");
}

/** Things of one kind with the same title are one line, with the others behind it. */
function alike(items: FoundThing[]): FoundThing[][] {
  const groups = new Map<string, FoundThing[]>();
  for (const x of items) {
    const key = `${x.subject.slice(0, x.subject.indexOf(":"))} ${x.title}`;
    groups.set(key, [...(groups.get(key) ?? []), x]);
  }
  return [...groups.values()];
}
function FoundAlike(p: { things: FoundThing[] }) {
  const [all, setAll] = useState(false);
  const [first, ...others] = p.things;
  if (!first) return null;
  return (
    <>
      <Found thing={first}>
        {others.length > 0 && !all && (
          <button type="button" className="button quiet found-alike" onClick={() => setAll(true)}>
            {plural(others.length, { one: "{n} more of the same name", other: "{n} more of the same name" })}
          </button>
        )}
      </Found>
      {all && others.map((x) => <Found key={x.subject} thing={x} />)}
    </>
  );
}

/** What a text refers to, by name. Its address would say nothing to a reader. */
const named = (text: string) => text.split(/(\b(?:document|ticket|project):\w+)/).map((part, i) => (i % 2 === 0 ? part : <WithNames key={i} text={part} />));

function Found(p: { thing: FoundThing; children?: ReactNode }) {
  const { thing } = p;
  const extract = beyondTitle(thing);
  const { kind, id } = useKind(thing.subject);
  const Icon = kind?.icon ?? CircleHelp;
  const title = (
    <span className="name" dir="auto">
      {thing.title}
    </span>
  );
  return (
    <li className="row found">
      <Icon aria-label={kind?.name} className="found-kind" />
      <div className="found-main">
        {kind ? (
          <Link className="row-main" to={kind.to(id)}>
            {title}
          </Link>
        ) : (
          <span className="row-main">{title}</span>
        )}
        {extract.length > 0 && (
          <p className="found-text" dir="auto">
            {extract.map((x, i) => (x.found ? <mark key={i}>{x.text}</mark> : <span key={i}>{named(x.text)}</span>))}
          </p>
        )}
        {p.children}
      </div>
      <span className="row-end">
        {thing.stands && thing.stands !== "open" && <Tag>{ended()[thing.stands]}</Tag>}
        <span className="meta found-where">
          {!thing.subject.startsWith("repo:") && <Where place={thing.place} />}
          {thing.at > 0 && <Time at={thing.at} style="age" />}
        </span>
      </span>
    </li>
  );
}

type Asked = { text: string; kind: string; open: string; who: string; days: string };
function PageOf(p: { asked: Asked; after: string | null; first: boolean; last: boolean; onMore: (next: string) => void }) {
  const { text, kind, open, who, days } = p.asked;
  // To the day, so that asking again a moment later is the same question.
  const since = days ? Math.floor(Date.now() / DAY - Number(days)) * DAY : null;
  const read = useRead("search.find", { text, kinds: kind ? [kind] : [], open: open ? open === "yes" : null, who: who || null, since, after: p.after });
  return (
    <Loaded read={read}>
      {(page) => (
        <>
          {page.items.length > 0 && (
            <Rows label={t("Found")}>
              {alike(page.items).map((same) => (
                <FoundAlike key={same[0]?.subject} things={same} />
              ))}
            </Rows>
          )}
          {p.first && page.items.length === 0 && !page.next && (
            <Notice title={t("Nothing found")}>
              <p>{t("Every word has to be there. Try fewer words, only the beginning of one, or fewer filters. What was written less than a minute ago may still be missing.")}</p>
            </Notice>
          )}
          {p.last && <More next={page.next} busy={read.isFetching} onMore={() => page.next && p.onMore(page.next)} />}
        </>
      )}
    </Loaded>
  );
}
function Results(p: { asked: Asked }) {
  const [pages, setPages] = useState<(string | null)[]>([null]);
  return (
    <div className="found-pages">
      {pages.map((after, i) => (
        <PageOf key={after ?? ""} asked={p.asked} after={after} first={i === 0} last={i === pages.length - 1} onMore={(next) => setPages([...pages, next])} />
      ))}
    </div>
  );
}

function Choose(p: { label: string; all: string; value: string; options: [string, string][]; onChange: (value: string) => void }) {
  return (
    <select className="inline-select" aria-label={p.label} value={p.value} onChange={(e) => p.onChange(e.target.value)}>
      <option value="">{p.all}</option>
      {p.options.map(([value, name]) => (
        <option key={value} value={value}>
          {name}
        </option>
      ))}
    </select>
  );
}

/** Offered when there is a model. Without one, search is all there is, and nothing is missing. */
function AskThis(p: { question: string; onAsk: () => void }) {
  const { data } = useRead("search.questions", {});
  const asking = useAsking();
  const telling = useTelling();
  const words = p.question.trim();
  // One word is something to look for, and not a question.
  const ask = () => {
    p.onAsk();
    asking.ask(words);
  };
  const tell = () => {
    p.onAsk();
    telling.tell(words);
  };
  const canAsk = data?.ready === true && words.includes(" ");
  useCommand(canAsk ? { id: "search:ask", name: t("Ask this as a question"), icon: <MessageCircleQuestion aria-hidden="true" />, run: ask } : null);
  useCommand(canAsk ? { id: "search:suggest", name: t("Suggest an action"), icon: <Hand aria-hidden="true" />, run: tell } : null);
  if (!canAsk) return null;
  return (
    <div className="search-ask">
      <button type="button" className="button" aria-busy={asking.busy} onClick={ask}>
        <MessageCircleQuestion aria-hidden="true" />
        {t("Ask this as a question")}
      </button>
      <button type="button" className="button" aria-busy={telling.busy} onClick={tell}>
        <Hand aria-hidden="true" />
        {t("Suggest an action")}
      </button>
      <span className="muted small">{t("A model answers from what you can read, with its sources, or finds the action you mean. Nothing is done until you agree.")}</span>
      <RefusalText error={asking.error ?? telling.error} />
    </div>
  );
}

export function Search() {
  return (
    <Routes>
      <Route index element={<Finding />} />
      <Route path="ask/:id" element={<Answer />} />
      <Route path="do/:id" element={<Suggestion />} />
      <Route path="*" element={<Nowhere />} />
    </Routes>
  );
}

function Finding() {
  const [query, setQuery] = useSearchParams();
  const get = (name: string) => query.get(name) ?? "";
  const [text, setText] = useState(get("q"));
  const input = useRef<HTMLInputElement>(null);
  const members = useMembers();
  const set = (name: string, value: string) => {
    // From the address itself. What is drawn can be older, and a second change right away would undo the first.
    const next = new URLSearchParams(location.search);
    if (value) next.set(name, value);
    else next.delete(name);
    setQuery(next, { replace: true });
  };
  // What is typed is in the address once whoever types it pauses.
  const typed = useDeferredValue(text);
  const pause = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => {
    if (typed === get("q")) return;
    pause.current = setTimeout(() => set("q", typed), 180);
    return () => clearTimeout(pause.current);
  }, [typed]);
  // Someone went back, or came here again from the command menu.
  const inAddress = get("q");
  useEffect(() => setText(inAddress), [inAddress]);
  const focus = () => {
    input.current?.focus();
    input.current?.select();
  };
  useCommand({ id: "search:focus", name: t("Change what you look for"), keys: "/", icon: <SearchIcon aria-hidden="true" />, run: focus });
  const asked: Asked = { text: get("q"), kind: get("kind"), open: get("open"), who: get("who"), days: get("days") };
  const words = asked.text.trim();
  const name = nameIn(words);
  const code = asked.kind === "" && words !== "" && !asked.open && !asked.who && !asked.days && <InCode key={words} query={words} />;
  // What looks like a file is most likely meant as one.
  const file = /^\S*[./]\S*$/.test(words);
  const asks = asked.text.trim() !== "" || asked.kind !== "" || asked.who !== "";
  const down = (e: React.KeyboardEvent) => {
    if (e.key !== "ArrowDown") return;
    e.preventDefault();
    document.querySelector<HTMLElement>(".found a.row-main")?.focus();
  };
  return (
    <Page title={t("Search")}>
      <search className="search">
        <div className="search-box">
          <SearchIcon aria-hidden="true" />
          <input
            ref={input}
            type="text"
            autoFocus
            dir="auto"
            value={text}
            aria-label={t("Search everything")}
            placeholder={t("Words, or \"exactly this\"")}
            onChange={(e) => setText(e.target.value)}
            onKeyDown={down}
          />
          {text ? (
            <button
              type="button"
              className="icon-button"
              aria-label={t("Clear what you typed")}
              onClick={() => {
                setText("");
                input.current?.focus();
              }}
            >
              <X aria-hidden="true" />
            </button>
          ) : (
            <Keys keys="/" />
          )}
        </div>
        <div className="search-filters">
          <Choose label={t("Kind")} all={t("Everything")} value={asked.kind} options={kinds()} onChange={(v) => set("kind", v)} />
          <Choose
            label={t("State")}
            all={t("Open and closed")}
            value={asked.open}
            options={[
              ["yes", t("Only open")],
              ["no", t("Only closed")],
            ]}
            onChange={(v) => set("open", v)}
          />
          <Choose label={t("Who")} all={t("By anyone")} value={asked.who} options={[...members.values()].map((m) => [m.id, m.name])} onChange={(v) => set("who", v)} />
          <Choose label={t("When it changed")} all={t("Any time")} value={asked.days} options={times()} onChange={(v) => set("days", v)} />
          {name && (
            <button type="button" className="button quiet" onClick={() => askOrigin(name)}>
              {t("Who wrote it first?")}
            </button>
          )}
        </div>
        {/* The address has it at once. Later, that would lead back here from the answer. */}
        <AskThis
          question={text}
          onAsk={() => {
            clearTimeout(pause.current);
            if (text !== get("q")) set("q", text);
          }}
        />
      </search>
      {asks ? (
        <>
          {file && code}
          {asked.kind !== "code" && <Results key={JSON.stringify(asked)} asked={asked} />}
          {/* Code has nobody who wrote it, is not open or closed, and is searched as it is now. */}
          {asked.kind === "code" && words !== "" && <CodeResults key={words} query={words} />}
          {!file && code}
        </>
      ) : (
        <>
        <Notice title={t("Look through everything you can read")}>
          <p>{t("Code, tickets, pull requests, messages, decisions, claims, releases, projects, runs, workflows, repositories and people, by any words in them.")}</p>
        </Notice>
        <Before />
        </>
      )}
    </Page>
  );
}
