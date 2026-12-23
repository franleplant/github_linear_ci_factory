// The documentation and the parity page (QUAL-13, MCP-2). Anyone can read it, signed in or not.
import { useEffect, useState } from "react";
import { Link, NavLink, useLocation } from "react-router";
import { lastOrg, useRead } from "../api/client";
import type { DocPage } from "../api/ops.gen";
import { plural, t } from "../text";
import { Loaded, Notice } from "../ui";
import { Markdown } from "./Markdown";
import "./help.css";

const START = "guide/start";
const PARITY = "reference/parity";

/** `../guide/tickets.md#finish` on the page `reference/tickets` is `/guide/tickets#finish`, under `/help`. */
function inside(page: string, href: string): string | undefined {
  if (/^[a-z]+:|^#|^\//.test(href)) return undefined;
  const to = new URL(href, `http://x/${page}`);
  return to.pathname.replace(/\.md$/, "") + to.hash;
}

function Found(p: { words: string }) {
  const read = useRead("docs.search", { words: p.words });
  return (
    <Loaded read={read}>
      {({ hits, more }) =>
        hits.length === 0 ? (
          <Notice title={t("Nothing found")}>
            <p>{t("Try fewer or other words.")}</p>
          </Notice>
        ) : (
          <ul className="hits">
            {hits.map((h) => (
              <li key={`${h.page} ${h.section}`}>
                <Link to={`/${h.page}`}>
                  {h.title}
                  {h.section !== h.title && `, ${h.section}`}
                </Link>
                <span className="muted small">{h.line.replace(/[`*#|]/g, "")}</span>
              </li>
            ))}
            {more > 0 && <li className="muted small">{plural(more, { one: "{n} more. Use more words to see fewer.", other: "{n} more. Use more words to see fewer." })}</li>}
          </ul>
        )
      }
    </Loaded>
  );
}

function Text(p: { page: string }) {
  const read = useRead("docs.read", { page: p.page });
  const title = read.data?.title;
  useEffect(() => {
    if (title) document.title = `${title} · Plumbline`;
    scrollTo(0, 0);
  }, [title]);
  return <Loaded read={read}>{(d) => <Markdown text={d.text} to={(href) => inside(p.page, href)} />}</Loaded>;
}

function Pages(p: { name: string; pages: DocPage[] }) {
  return (
    <section>
      <h2 className="muted small">{p.name}</h2>
      {p.pages.map((d) => (
        <NavLink key={d.page} to={`/${d.page}`}>
          {d.title.replace("Reference: ", "")}
        </NavLink>
      ))}
    </section>
  );
}

export function Help() {
  const page = useLocation().pathname.slice(1) || START;
  const [words, setWords] = useState("");
  const list = useRead("docs.list", {});
  useEffect(() => setWords(""), [page]);
  const all = list.data?.pages ?? [];
  const under = (part: string) => all.filter((d) => d.page.startsWith(part) && d.page !== PARITY);
  return (
    <div className="help">
      <aside>
        <header>
          <a href="/">{lastOrg() ? t("Back to {name}", { name: lastOrg() }) : t("Plumbline")}</a>
        </header>
        <input type="search" aria-label={t("Search help")} placeholder={t("Search help")} value={words} onChange={(e) => setWords(e.target.value)} />
        <nav aria-label={t("Help")}>
          <NavLink to={`/${PARITY}`}>{t("What agents can do")}</NavLink>
          <Pages name={t("Guides")} pages={under("guide/")} />
          <Pages name={t("Reference")} pages={under("reference/")} />
        </nav>
      </aside>
      <main>{words.trim() ? <Found words={words.trim()} /> : <Text page={page} />}</main>
    </div>
  );
}
