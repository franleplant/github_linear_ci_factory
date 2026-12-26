// Finding code in every repository, and going from a name to where it is defined and used.
import { useInfiniteQuery } from "@tanstack/react-query";
import { Search as SearchIcon, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Link, useNavigate, useSearchParams } from "react-router";
import { Refused, call, useRead } from "../../api/client";
import type { Defines, Match, MatchedLine, Ops, RepoView } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Loaded, More, Notice, Page, Section, useCommand } from "../../ui";
import "./code.css";
import * as links from "./links";

type Found = Ops["code.search"]["output"];

const kinds: Record<Defines, string> = {
  function: t("Function"),
  method: t("Method"),
  type: t("Type"),
  interface: t("Interface"),
  alias: t("Alias"),
  module: t("Module"),
  constant: t("Constant"),
  variable: t("Variable"),
  field: t("Field"),
  macro: t("Macro"),
  theorem: t("Theorem"),
};

/** A line with what matched marked in it. */
function Marked(p: { line: MatchedLine }) {
  const { text, at } = p.line;
  let from = 0;
  const parts = at.flatMap(({ from: a, to: b }) => {
    const before = text.slice(from, a);
    from = b;
    return [before, <mark key={a}>{text.slice(a, b)}</mark>];
  });
  return (
    <code>
      {parts}
      {text.slice(from)}
    </code>
  );
}

/** One file with the lines that match. `near` leaves out the repository, where it is clear. */
function OneMatch(p: { match: Match; near?: boolean }) {
  const { match: m } = p;
  // The version it was found in, so that the lines are those that matched.
  const file = links.files(m.repo_name, m.path);
  const at = links.files(m.repo_name, m.path, m.commit);
  const s = m.symbol;
  return (
    <li className="match">
      <Link className="match-file" to={s ? `${at}#L${s.line}` : file}>
        {s && (
          <span>
            <span className="muted">{kinds[s.kind]}</span> <strong className="mono" dir="ltr">{s.inside ? `${s.inside}.${s.name}` : s.name}</strong>
          </span>
        )}
        <span className="mono" dir="ltr">
          {!p.near && <span className="muted">{m.repo_name}/</span>}
          {m.path}
          {s && <span className="muted">:{s.line}</span>}
        </span>
      </Link>
      {m.lines.length > 0 && (
        <ul className="match-lines" dir="ltr">
          {m.lines.map((l) => (
            <li key={l.line}>
              <Link to={`${at}#L${l.line}`}>
                <span className="code-number">{l.line}</span>
                <Marked line={l} />
              </Link>
            </li>
          ))}
        </ul>
      )}
      {m.more > 0 && (
        <Link className="small" to={file}>
          {plural(m.more, { one: "{n} more line in this file", other: "{n} more lines in this file" })}
        </Link>
      )}
    </li>
  );
}

const examples: [string, string][] = [
  ["retry timeout", t("both words, anywhere in a file")],
  ['"return None"', t("exactly this text")],
  ["/fn \\w+_all/", t("a regular expression")],
  ["symbol:Wallet.pay", t("where something is defined")],
  ["path:deploy", t("files by their path")],
  ["pay repo:shop lang:rust -path:tests", t("only in some repositories, languages or folders")],
];

/** The first files with these words, beside what else was found (NAV-5). Nothing if there are none. */
export function InCode(p: { query: string }) {
  const { data } = useRead("code.search", { query: p.query });
  // One word can also be what a file is called, and that is looked for apart.
  const name = /^[\w@./-]{3,}$/.test(p.query);
  const named = useRead("code.search", { query: `path:${p.query}` }, name).data?.items ?? [];
  const within = data?.items ?? [];
  const items = [...named, ...within.filter((m) => !named.some((n) => n.repo === m.repo && n.path === m.path))];
  if (items.length === 0) return null;
  const all = within.length > 0 ? p.query : `path:${p.query}`;
  return (
    <Section title={t("In code")}>
      <ul className="matches" aria-label={t("Found in code")}>
        {items.slice(0, 5).map((m, i) => (
          <OneMatch key={i} match={m} />
        ))}
      </ul>
      {(items.length > 5 || data?.next) && <Link to={links.search(all)}>{t("Everything found in code")}</Link>}
    </Section>
  );
}

export function CodeResults(p: { query: string }) {
  const pages = useInfiniteQuery<Found, Refused, Found, unknown[], string | null>({
    queryKey: ["code.search", { query: p.query }, "all"],
    queryFn: ({ pageParam }) => call("code.search", { query: p.query, after: pageParam }),
    initialPageParam: null,
    getNextPageParam: (last) => last.next ?? undefined,
    select: (d) => ({ items: d.pages.flatMap((x) => x.items), next: null, waiting: d.pages.flatMap((x) => x.waiting) }),
    retry: false,
  });
  return (
    <Loaded read={pages as never as Parameters<typeof Loaded<Found>>[0]["read"]}>
      {(r) => (
        <>
          {r.items.length > 0 ? (
            <ul className="matches" aria-label={t("What was found")}>
              {r.items.map((m, i) => (
                <OneMatch key={i} match={m} />
              ))}
            </ul>
          ) : (
            <Notice title={pages.hasNextPage ? t("Nothing found so far") : t("Nothing found")}>
              <p>{pages.hasNextPage ? t("There is more code to look through.") : t("Only default branches are searched, in the repositories you can read.")}</p>
            </Notice>
          )}
          <More next={pages.hasNextPage ? "more" : null} busy={pages.isFetchingNextPage} onMore={() => void pages.fetchNextPage()} />
          {r.waiting.length > 0 && <p className="muted small">{t("Not searched yet, because they are still being prepared: {names}", { names: r.waiting.join(", ") })}</p>}
        </>
      )}
    </Loaded>
  );
}

/** The way to search one repository, with the key that is for searching. */
export function SearchHere(p: { repo: string }) {
  const go = useNavigate();
  const to = links.search(`repo:${p.repo} `);
  useCommand({ id: "search-code", name: t("Search this repository"), keys: "/", icon: <SearchIcon aria-hidden="true" />, run: () => void go(to) });
  return (
    <Link className="button" to={to}>
      <SearchIcon aria-hidden="true" />
      {t("Search this repository")}
    </Link>
  );
}

export function SearchBox(p: { query?: string; repo?: string; autoFocus?: boolean }) {
  const go = useNavigate();
  const label = p.repo ? t("Search this repository") : t("Search code");
  const box = useRef<HTMLInputElement>(null);
  useCommand({ id: "search-code", name: label, keys: "/", icon: <SearchIcon aria-hidden="true" />, run: () => box.current?.focus() });
  return (
    <form
      role="search"
      className="search-code"
      onSubmit={(e) => {
        e.preventDefault();
        const q = String(new FormData(e.currentTarget).get("q")).trim();
        if (q) void go(links.search(p.repo ? `${q} repo:${p.repo}` : q));
      }}
    >
      <div className="field">
        <input ref={box} key={p.query} type="search" name="q" className="mono" dir="auto" aria-label={label} aria-keyshortcuts="/" placeholder={label} defaultValue={p.query} autoFocus={p.autoFocus} autoCapitalize="off" autoComplete="off" spellCheck={false} />
      </div>
      <button type="submit" className="button">
        <SearchIcon aria-hidden="true" />
        {t("Search")}
      </button>
    </form>
  );
}

export function SearchPage() {
  const query = useSearchParams()[0].get("q") ?? "";
  return (
    <Page title={t("Search code")} crumbs={[{ name: t("Code"), to: "/code" }]} wide>
      <SearchBox query={query} autoFocus={!query} />
      {query ? (
        <CodeResults key={query} query={query} />
      ) : (
        <dl className="examples">
          {examples.map(([q, what]) => (
            <div key={q}>
              <dt>
                <Link className="mono" dir="ltr" to={links.search(q)}>
                  {q}
                </Link>
              </dt>
              <dd className="muted">{what}</dd>
            </div>
          ))}
        </dl>
      )}
    </Page>
  );
}

/** Files whose names can be looked up. */
export const hasNames = (path: string): boolean => /\.(rs|[mc]?ts|tsx|[mc]?js|jsx|pyi?|go|java|lean)$/.test(path);

/** Beside a file: where a name in it is defined and used. */
export function Names(p: { repo: RepoView; path: string; name: string; onName: (name: string) => void; onClose: () => void }) {
  const box = useRef<HTMLInputElement>(null);
  const [typed, setTyped] = useState(p.name);
  useEffect(() => {
    setTyped(p.name);
    if (!p.name) box.current?.focus();
  }, [p.name]);
  const read = useRead("code.look_up", { repo: p.repo.id, name: p.name, path: p.path }, p.name !== "");
  return (
    <aside
      className="names"
      aria-label={t("Where a name is defined and used")}
      onKeyDown={(e) => {
        if (e.key !== "Escape") return;
        e.stopPropagation();
        p.onClose();
      }}
    >
      <form
        onSubmit={(e) => {
          e.preventDefault();
          p.onName(typed.trim());
        }}
      >
        <div className="field">
          <input ref={box} type="text" className="mono" dir="ltr" aria-label={t("Name to look up")} placeholder={t("Name to look up")} value={typed} onChange={(e) => setTyped(e.target.value)} autoCapitalize="off" autoComplete="off" spellCheck={false} />
        </div>
        <button type="button" className="icon-button" aria-label={t("Close")} onClick={p.onClose}>
          <X aria-hidden="true" />
        </button>
      </form>
      {p.name && (
        <Loaded read={read}>
          {(r) => (
            <>
              <section>
                <h3>{t("Defined")}</h3>
                {r.defined.length > 0 ? (
                  <ul className="matches">
                    {r.defined.map((m, i) => (
                      <OneMatch key={i} match={m} near={m.repo === p.repo.id} />
                    ))}
                  </ul>
                ) : (
                  <p className="muted small">{t("Not in any repository you can read.")}</p>
                )}
              </section>
              <section>
                <h3>{t("Used in this repository")}</h3>
                {r.used.length > 0 ? (
                  <ul className="matches">
                    {r.used.map((m) => (
                      <OneMatch key={m.path} match={m} near />
                    ))}
                  </ul>
                ) : (
                  <p className="muted small">{t("Nowhere else on the default branch.")}</p>
                )}
                {r.more && (
                  <Link className="small" to={links.search(`"${p.name}" repo:${p.repo.name} case:yes`)}>
                    {t("Search for all of them")}
                  </Link>
                )}
              </section>
              <p className="muted small">{t("Found by name, so others with the same name are listed too.")}</p>
            </>
          )}
        </Loaded>
      )}
    </aside>
  );
}
