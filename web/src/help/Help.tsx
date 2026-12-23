// The documentation and the parity page (QUAL-13, MCP-2). Anyone can read it, signed in or not.
import { useEffect, useState } from "react";
import { Link, NavLink, useParams } from "react-router";
import { org, useRead } from "../api/client";
import type { DocPage } from "../api/ops.gen";
import { Loaded, Notice } from "../ui";
import { Markdown } from "../ui/Markdown";
import "./help.css";

const START = "guide/start";
const PARITY = "reference/parity";

/** `../guide/tickets.md#finish` on the page `reference/tickets` is `/help/guide/tickets#finish`. */
function inside(page: string, href: string): string | undefined {
  if (/^[a-z]+:|^#|^\//.test(href)) return undefined;
  const to = new URL(href, `http://x/help/${page}`);
  return to.pathname.replace(/\.md$/, "") + to.hash;
}

function Found(p: { words: string }) {
  const read = useRead("docs.search", { words: p.words });
  return (
    <Loaded read={read}>
      {({ hits, more }) =>
        hits.length === 0 ? (
          <Notice title="Nothing found">Try fewer or other words.</Notice>
        ) : (
          <ul className="hits">
            {hits.map((h) => (
              <li key={`${h.page} ${h.section}`}>
                <Link to={`/help/${h.page}`}>
                  {h.title}
                  {h.section !== h.title && `, ${h.section}`}
                </Link>
                <span className="muted small">{h.line.replace(/[`*#|]/g, "")}</span>
              </li>
            ))}
            {more > 0 && <li className="muted small">{more} more. Use more words to see fewer.</li>}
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
    if (title) document.title = `${title}, Plumbline help`;
    scrollTo(0, 0);
  }, [title]);
  return <Loaded read={read}>{(d) => <Markdown text={d.text} to={(href) => inside(p.page, href)} />}</Loaded>;
}

function Pages(p: { name: string; pages: DocPage[] }) {
  return (
    <section>
      <h2 className="muted small">{p.name}</h2>
      {p.pages.map((d) => (
        <NavLink key={d.page} to={`/help/${d.page}`}>
          {d.title.replace("Reference: ", "")}
        </NavLink>
      ))}
    </section>
  );
}

export function Help() {
  const page = useParams()["*"] || START;
  const [words, setWords] = useState("");
  const list = useRead("docs.list", {});
  useEffect(() => setWords(""), [page]);
  const all = list.data?.pages ?? [];
  const under = (part: string) => all.filter((d) => d.page.startsWith(part) && d.page !== PARITY);
  return (
    <div className="help">
      <aside>
        <header>
          <Link to="/">{org() ? "Back to Plumbline" : "Plumbline"}</Link>
        </header>
        <input type="search" aria-label="Search help" placeholder="Search help" value={words} onChange={(e) => setWords(e.target.value)} />
        <nav aria-label="Help">
          <NavLink to={`/help/${PARITY}`}>What agents can do</NavLink>
          <Pages name="Guides" pages={under("guide/")} />
          <Pages name="Reference" pages={under("reference/")} />
        </nav>
      </aside>
      <main>{words.trim() ? <Found words={words.trim()} /> : <Text page={page} />}</main>
    </div>
  );
}
