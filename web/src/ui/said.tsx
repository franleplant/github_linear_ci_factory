// Text people and agents wrote, wherever it appears: descriptions, comments, messages, notes.
import { type ReactNode, createContext, useContext, useMemo } from "react";
import Markdown, { type Components } from "react-markdown";
import { Link } from "react-router";
import remarkGfm from "remark-gfm";
import { org, useAll } from "../api/client";
import { t } from "../text";
import { CodeSnippet, Diagram } from "./code";
import { ExplainedWord, useExplained } from "./origin";
import { type Kind, Reference, useKinds } from "./things";
import { Who, WhoByName } from "./who";

type Node = { type: string; value?: string; url?: string; title?: string; children?: Node[] };

const NAMED = /\b([a-z]+):([A-Za-z0-9_./:-]*[A-Za-z0-9])/;
/** Leaves no doubt which of two people with the same name. */
const MEMBER = /(?<![\w@./])@member:([A-Za-z0-9]+)/;
const PICTURE = /:([a-z0-9][a-z0-9_-]*):/;
const PERSON = /(?<![\w@./])@([\p{L}\p{N}][\p{L}\p{N}_-]*)/u;

type Part = { text: string } | { subject: string } | { name: string } | { member: string } | { picture: string };

/** Splits text into plain parts and references, each with how long it is as written. */
export function references(text: string, kinds: Pick<Kind, "kind" | "written">[], pictures: ReadonlySet<string> = new Set()): (Part & { length: number })[] {
  const out: ReturnType<typeof references> = [];
  let rest = text;
  while (rest) {
    let best: { at: number; length: number; part: Part } | undefined;
    const offer = (m: RegExpExecArray | null, part: Part) => {
      if (m && (!best || m.index < best.at)) best = { at: m.index, length: m[0].length, part };
    };
    for (const k of kinds) {
      const named = new RegExp(NAMED.source.replace("[a-z]+", k.kind)).exec(rest);
      offer(named, { subject: `${k.kind}:${named?.[2]}` });
      const written = k.written?.exec(rest) ?? null;
      offer(written, { subject: `${k.kind}:${written?.[1]}` });
    }
    const member = MEMBER.exec(rest);
    offer(member, { member: member?.[1] ?? "" });
    const picture = PICTURE.exec(rest);
    if (pictures.has(picture?.[1] ?? "")) offer(picture, { picture: picture?.[1] ?? "" });
    const person = PERSON.exec(rest);
    offer(person, { name: person?.[1] ?? "" });
    if (!best) break;
    if (best.at) out.push({ text: rest.slice(0, best.at), length: best.at });
    out.push({ ...best.part, length: best.length });
    rest = rest.slice(best.at + best.length);
  }
  if (rest) out.push({ text: rest, length: rest.length });
  return out;
}

/** One of these words by itself, also as many of it. `undefined` without any. */
export function wordsIn(words: string[]): RegExp | undefined {
  const all = words.map((w) => w.replaceAll(/[.*+?^${}()|[\]\\]/g, "\\$&").replaceAll(/\s+/g, "\\s+"));
  // The longest first, so that "cold lane" is not cut to "cold".
  return all.length ? new RegExp(`(?<![\\p{L}\\p{N}])(${all.sort((a, b) => b.length - a.length).join("|")})s?(?![\\p{L}\\p{N}])`, "giu") : undefined;
}

/** Turns references in text into links that carry the reference, outside code and other links. A word that somebody explained becomes one where it is first used. */
function linkReferences(kinds: Kind[], pictures: ReadonlySet<string>, explained: string[]) {
  const words = wordsIn(explained);
  let met = new Set<string>();
  const mark = (text: string): Node[] => {
    const out: Node[] = [];
    let from = 0;
    for (const m of words ? text.matchAll(words) : []) {
      const word = (m[1] ?? "").toLowerCase().replaceAll(/\s+/g, " ");
      if (met.has(word)) continue;
      met.add(word);
      out.push({ type: "text", value: text.slice(from, m.index) }, { type: "link", url: `/word/${encodeURIComponent(word)}`, children: [{ type: "text", value: m[0] }] });
      from = m.index + m[0].length;
    }
    return [...out, { type: "text", value: text.slice(from) }].filter((n) => n.type !== "text" || n.value);
  };
  const walk = (n: Node): void => {
    if (!n.children || n.type === "link" || n.type === "linkReference") return;
    n.children = n.children.flatMap((c): Node[] => {
      if (c.type !== "text") {
        walk(c);
        return [c];
      }
      let before = "";
      return references(c.value ?? "", kinds, pictures).flatMap((r) => {
        if ("text" in r) {
          before = r.text;
          return mark(r.text);
        }
        const [url, value] =
          "subject" in r
            ? [`/at/${r.subject}`, r.subject]
            : "name" in r
              ? [`/who/${encodeURIComponent(r.name)}`, `@${r.name}`]
              : "member" in r
                ? [`/member/${r.member}`, `@member:${r.member}`]
                : [`/emoji/${r.picture}`, `:${r.picture}:`];
        // What stands before a reference may say its title already.
        const title = "subject" in r && before ? { title: before } : {};
        before = "";
        return [{ type: "link", url, ...title, children: [{ type: "text", value }] }];
      });
    });
  };
  return () => (tree: unknown) => {
    met = new Set();
    walk(tree as Node);
  };
}

/** The object behind an address in this organization, pasted whole, and the part of it that the address leads to, such as a comment. */
export function pasted(href: string, kinds: Kind[]): { subject: string; part?: string } | undefined {
  const start = `${location.origin}/${org()}`;
  const whole = href.startsWith(`${start}/`) ? href.slice(start.length) : href;
  // One that also says how the page is to be shown, such as with a filter, stays an address.
  const [path = "", part] = whole.split(/#(.*)/s);
  if (path.includes("?")) return undefined;
  const of = (subject: string) => (part ? { subject, part } : { subject });
  if (path.startsWith("/at/")) return of(decoded(path.slice(4)));
  if (whole === href) return undefined;
  for (const k of kinds) {
    const [before = "", after = ""] = k.to("\0").split("\0");
    if (path.startsWith(before) && path.endsWith(after)) {
      const id = path.slice(before.length, path.length - after.length);
      if (id && !id.includes("/")) return of(`${k.kind}:${id}`);
    }
  }
  return undefined;
}

/** The organization's own emoji, by name (CHAT-2). */
export function useEmoji(): Map<string, string> {
  const mine = useAll("chat.emoji", {});
  return new Map(mine.data?.items.map((e) => [e.name, e.image]));
}
/** An emoji as it is kept: a character, or `:shipit:` for one of the organization's own. */
export function Emoji(p: { of: string }) {
  const image = useEmoji().get(p.of.replaceAll(":", ""));
  return image ? <img className="emoji" src={image} alt={p.of} title={p.of} /> : <span className="emoji">{p.of}</span>;
}
type Written = { type: string; depth?: number; children?: Written[] };
/** Headings go down one level at a time, also where whoever wrote them started at the second or skipped one. Many find their way by them. */
const headings = () => (tree: Written): void => {
  let last = 0;
  const walk = (n: Written): void => {
    if (n.type === "heading") n.depth = last = Math.min(n.depth ?? 1, last + 1);
    n.children?.forEach(walk);
  };
  walk(tree);
};

type Resolve = (href: string, kind: "link" | "image") => string;
/** What the parts below need. It is not passed to them through functions made on every draw. */
const Around = createContext<{ kinds: Kind[]; resolve?: Resolve; plain?: boolean }>({ kinds: [] });

/** Anyone can write such an address by hand, also one that cannot be read. */
function decoded(part: string): string {
  try {
    return decodeURIComponent(part);
  } catch {
    return part;
  }
}

function Address(p: { written: string; said?: string | undefined; children: ReactNode }) {
  const { kinds, resolve, plain = false } = useContext(Around);
  const href = resolve?.(p.written, "link") ?? p.written;
  const object = pasted(href, kinds);
  if (object) return <Reference {...object} plain={plain} {...(p.said ? { said: p.said } : {})} />;
  if (href.startsWith("/member/")) return <Who id={href.slice(8)} />;
  if (href.startsWith("/word/")) return <ExplainedWord word={decoded(href.slice(6))}>{p.children}</ExplainedWord>;
  if (href.startsWith("/emoji/")) return <Emoji of={`:${href.slice(7)}:`} />;
  if (href.startsWith("/who/")) return <WhoByName name={decoded(href.slice(5))} />;
  if (href.startsWith("/")) return <Link to={href}>{p.children}</Link>;
  return (
    <a href={href} rel="noreferrer nofollow ugc" target="_blank">
      {p.children}
    </a>
  );
}
function Picture(p: { src: string | undefined; alt: string }) {
  const { resolve } = useContext(Around);
  return <img src={p.src && (resolve?.(p.src, "image") ?? p.src)} alt={p.alt} loading="lazy" />;
}

/**
 * Made once. React takes a part that is made again for another part, and would build every paragraph
 * anew whenever something near it changes, which loses what a person has selected.
 */
const components: Components = {
  a: ({ href, title, children }) => <Address written={href ?? ""} said={title}>{children}</Address>,
  input: ({ checked }) => <input type="checkbox" checked={checked === true} disabled aria-label={t("Done")} />,
  p: ({ children }) => <p dir="auto">{children}</p>,
  li: ({ children }) => <li dir="auto">{children}</li>,
  blockquote: ({ children }) => <blockquote dir="auto">{children}</blockquote>,
  td: ({ children }) => <td dir="auto">{children}</td>,
  th: ({ children }) => <th dir="auto">{children}</th>,
  img: ({ src, alt }) => <Picture src={typeof src === "string" ? src : undefined} alt={alt ?? ""} />,
  pre: ({ node }) => {
    const code = node?.children[0];
    if (code?.type !== "element") return null;
    const text = code.children.map((c) => (c.type === "text" ? c.value : "")).join("");
    const names = code.properties.className;
    const language = (Array.isArray(names) ? String(names[0] ?? "") : "").replace("language-", "");
    return language === "mermaid" ? <Diagram text={text} /> : <CodeSnippet text={text} language={language} />;
  },
  // The page has its own headings, so written ones start below them.
  h1: ({ children }) => <h3 dir="auto">{children}</h3>,
  h2: ({ children }) => <h4 dir="auto">{children}</h4>,
  h3: ({ children }) => <h5 dir="auto">{children}</h5>,
  h4: ({ children }) => <h6 dir="auto">{children}</h6>,
  h5: ({ children }) => <h6 dir="auto">{children}</h6>,
  h6: ({ children }) => <h6 dir="auto">{children}</h6>,
};

/**
 * Shows Markdown, with colored code and Mermaid diagrams. References such as `ticket:k3f9`, `#k3f9`, `@ada` and pasted addresses become
 * links with the object's title (NAV-9). Raw HTML is shown as text. Each paragraph takes its
 * direction from its own first letter (QUAL-9).
 */
export function Said(p: {
  text: string;
  /** Where addresses in it lead, for text that is a file next to other files. */
  resolve?: Resolve;
  /** Each line stays a line, for messages and comments: people write them as they should look. */
  lines?: boolean;
  /** References without their state, where it is the same for all of them. */
  plain?: boolean;
}) {
  const kinds = useKinds();
  const pictures = [...useEmoji().keys()];
  const explained = [...useExplained().keys()];
  const plugins = useMemo(() => [remarkGfm, headings, linkReferences(kinds, new Set(pictures), explained)], [kinds.map((k) => k.kind).join(), pictures.join(), explained.join("\n")]);
  return (
    <Around value={{ kinds, plain: p.plain ?? false, ...(p.resolve ? { resolve: p.resolve } : {}) }}>
      <div className="said" data-lines={p.lines}>
        <Markdown remarkPlugins={plugins} components={components}>
          {p.text}
        </Markdown>
      </div>
    </Around>
  );
}

/** The first paragraph of what someone reported. The rest opens below it. */
export function InBrief(p: { text: string }) {
  const [first = "", ...rest] = p.text.trim().split(/\n\s*\n/);
  return (
    <>
      <Said text={first} />
      {rest.length > 0 && (
        <details>
          <summary className="muted small">{t("Read all of it")}</summary>
          <Said text={rest.join("\n\n")} />
        </details>
      )}
    </>
  );
}
