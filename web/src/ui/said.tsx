// Text people and agents wrote, wherever it appears: descriptions, comments, messages, notes.
import { type ReactNode, createContext, useContext, useMemo } from "react";
import Markdown, { type Components } from "react-markdown";
import { Link } from "react-router";
import remarkGfm from "remark-gfm";
import { org } from "../api/client";
import { t } from "../text";
import { CodeSnippet, Diagram } from "./code";
import { type Kind, Reference, useKinds } from "./things";
import { WhoByName } from "./who";

type Node = { type: string; value?: string; url?: string; children?: Node[] };

const NAMED = /\b([a-z]+):([A-Za-z0-9_./-]*[A-Za-z0-9])/;
const PERSON = /(?<![\w@./])@([\p{L}\p{N}][\p{L}\p{N}_-]*)/u;

/** Splits text into plain parts and references, each with how long it is as written. */
export function references(text: string, kinds: Pick<Kind, "kind" | "written">[]): (({ text: string } | { subject: string } | { name: string }) & { length: number })[] {
  const out: ReturnType<typeof references> = [];
  let rest = text;
  while (rest) {
    let best: { at: number; length: number; part: { subject: string } | { name: string } } | undefined;
    const offer = (m: RegExpExecArray | null, part: { subject: string } | { name: string }) => {
      if (m && (!best || m.index < best.at)) best = { at: m.index, length: m[0].length, part };
    };
    for (const k of kinds) {
      const named = new RegExp(NAMED.source.replace("[a-z]+", k.kind)).exec(rest);
      offer(named, { subject: `${k.kind}:${named?.[2]}` });
      const written = k.written?.exec(rest) ?? null;
      offer(written, { subject: `${k.kind}:${written?.[1]}` });
    }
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

/** Turns references in text into links that carry the reference, outside code and other links. */
function linkReferences(kinds: Kind[]) {
  const walk = (n: Node): void => {
    if (!n.children || n.type === "link" || n.type === "linkReference") return;
    n.children = n.children.flatMap((c): Node[] => {
      if (c.type !== "text") {
        walk(c);
        return [c];
      }
      return references(c.value ?? "", kinds).map((r) => {
        if ("text" in r) return { type: "text", value: r.text };
        const [url, value] = "subject" in r ? [`/at/${r.subject}`, r.subject] : [`/who/${encodeURIComponent(r.name)}`, `@${r.name}`];
        return { type: "link", url, children: [{ type: "text", value }] };
      });
    });
  };
  return () => (tree: unknown) => walk(tree as Node);
}

/** The object behind an address in this organization, pasted whole. */
function pasted(href: string, kinds: Kind[]): string | undefined {
  const start = `${location.origin}/${org()}`;
  const path = href.startsWith(`${start}/`) ? href.slice(start.length) : href;
  if (path.startsWith("/at/")) return decodeURIComponent(path.slice(4));
  if (path === href) return undefined;
  for (const k of kinds) {
    const [before = "", after = ""] = k.to("\0").split("\0");
    if (path.startsWith(before) && path.endsWith(after) && !path.includes("#")) {
      const id = path.slice(before.length, path.length - after.length);
      if (id && !id.includes("/")) return `${k.kind}:${id}`;
    }
  }
  return undefined;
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
const Around = createContext<{ kinds: Kind[]; resolve?: Resolve }>({ kinds: [] });

function Address(p: { written: string; children: ReactNode }) {
  const { kinds, resolve } = useContext(Around);
  const href = resolve?.(p.written, "link") ?? p.written;
  const subject = pasted(href, kinds);
  if (subject) return <Reference subject={subject} />;
  if (href.startsWith("/who/")) return <WhoByName name={decodeURIComponent(href.slice(5))} />;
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
  a: ({ href, children }) => <Address written={href ?? ""}>{children}</Address>,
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
}) {
  const kinds = useKinds();
  const plugins = useMemo(() => [remarkGfm, headings, linkReferences(kinds)], [kinds.map((k) => k.kind).join()]);
  return (
    <Around value={p.resolve ? { kinds, resolve: p.resolve } : { kinds }}>
      <div className="said">
        <Markdown remarkPlugins={plugins} components={components}>
          {p.text}
        </Markdown>
      </div>
    </Around>
  );
}
