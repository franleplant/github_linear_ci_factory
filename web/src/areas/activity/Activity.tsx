// Everything that happens, as it happens, with who did it and how (MCP-5).
import { type ReactNode, useRef, useState } from "react";
import { Link, Route, Routes, useLocation, useParams } from "react-router";
import { useRead } from "../../api/client";
import { type ActivityChange as Change, type Happened, type Ops } from "../../api/ops.gen";
import { t } from "../../text";
import { Loaded, More, Notice, Page, Reference, Section, Tabs, Tag, Through, Time, usePrefs } from "../../ui";
import { type Kind, useKind, useKinds } from "../../ui/things";
import { about, agentsIn, claimed, kinds, line } from "./lines";
import { OneWork, WorkList } from "./Work";
import "./activity.css";

const tabs = [
  { to: "/activity", name: t("Everything") },
  { to: "/activity/agents", name: t("Agents") },
  { to: "/activity/people", name: t("People") },
  { to: "/activity/work", name: t("Lengthy work") },
];

function Frame(p: { children: ReactNode }) {
  const at = useLocation().pathname.replace(/\/$/, "");
  return (
    <Page title={t("Activity")} tabs={<Tabs label={t("Which activity")} at={at} tabs={tabs} />}>
      {p.children}
    </Page>
  );
}

const asHappened = (c: Change): Happened => ({
  at: c.at,
  seq: c.seq,
  event: { kind: c.kind, subject: c.subject, scope: c.place, data: c.data },
  actor: { member: c.by, route: c.route, asked_by: c.asked_by ?? null, client: c.client ?? null },
});

/** What things without a page of their own are called. */
const nouns: Record<string, string> = {
  org: t("Organization"),
  invitation: t("Invitations"),
  machine: t("Machine"),
  provider: t("Model provider"),
  secret: t("Secret"),
  target: t("Deployment target"),
  connection: t("Connected service"),
  comparison: t("Comparison of versions"),
  budget: t("Budget"),
  account: t("Account"),
  group: t("Group"),
  emoji: t("Emoji"),
  token: t("Access token"),
  emergency: t("Emergency stop"),
};

/** What it happened to: a link where there is a page. */
function Thing(p: { subject: string }) {
  const { kind, id } = useKind(p.subject);
  // The line says what happened to it. How it stands is on its page.
  if (kind) return <Reference subject={p.subject} plain />;
  const [what = ""] = p.subject.split(":");
  return (
    <span>
      <strong>{nouns[what] ?? t("Settings")}</strong> {/^(target|connection)$/.test(what) && <span className="mono">{id.split("/").pop()}</span>}
    </span>
  );
}

/** Changes for which this is the same are said in one line, by the last of them. How far something got is one line too. */
const same = (c: Change): string => {
  if (/^(run\.(changed|finished)|deployment\.moved)$/.test(c.kind)) return "state";
  const d = c.data as Record<string, unknown>;
  return JSON.stringify([c.kind, c.by, c.client, c.route, ...["state", "branch", "step", "name", "tool", "member", "to", "verdict", "passed"].map((k) => d[k])]);
};

/** What there is to say about one thing: the last of each kind of change, in words. */
function tell(kind: Kind | undefined, subject: string, changes: Change[]) {
  const last = new Map<string, Change[]>();
  for (const c of changes) last.set(same(c), [...(last.get(same(c)) ?? []), c]);
  return [...last].flatMap(([key, [c, ...before]]) => {
    if (!c) return [];
    // An area says what happens to its own things. What is only connected to them is said here.
    const own = kind?.happened && c.subject === subject ? { sentence: kind.happened(asHappened(c)), named: true } : line(c);
    return own?.sentence === undefined ? [] : [{ c, key, ...own, times: key === "state" ? 1 : before.length + 1 }];
  });
}
function Told(p: { subject: string; changes: Change[] }) {
  const { kind } = useKind(p.subject);
  const [all, setAll] = useState(false);
  const { full } = usePrefs();
  const told = tell(kind, p.subject, p.changes);
  if (told.length === 0) return null;
  // Each thing on one line: the last that happened to it. With everything open, the last few.
  const some = all ? told : !full ? told.slice(0, 1) : told.length <= FEW + 1 ? told : told.slice(0, FEW);
  const left = told.length - some.length;
  const more = left > 0 && (
    <button type="button" className="link finger" onClick={() => setAll(true)}>
      {t("{n} more", { n: left })}
    </button>
  );
  return (
    <li>
      <div className="told-thing"><Thing subject={p.subject} /></div>
      <ol>
        {some.map(({ c, key, sentence, named, times }) => (
          <li key={key}>
            <span className="sentence">
              <span>{sentence}</span> {named && (full || all || c.suggested) && <Through route={c.route} askedBy={c.asked_by} suggested={c.suggested} />}{" "}
              {times > 1 && <span className="muted small">{t("{n} times", { n: times })}</span>} {c.untrusted && <Tag tone="wait">{t("Untrusted")}</Tag>} {!full && more}
            </span>
            <Time at={c.at} style="age" />
          </li>
        ))}
        {full && more && <li>{more}</li>}
      </ol>
    </li>
  );
}
/** As many lines about one thing as fit beside what else happened. */
const FEW = 3;

type Group = [subject: string, changes: Change[]];
/** Things in a row to which the same person or agent did the same, such as answering one question that many asked. */
function alike(groups: Group[]): Group[][] {
  const out: Group[][] = [];
  let before = "";
  for (const g of groups) {
    const [last] = g[1];
    const now = last && last.route !== "system" ? `${g[0].split(":")[0]} ${last.kind} ${last.by}` : "";
    if (now && now === before) out.at(-1)?.push(g);
    else out.push([g]);
    before = now;
  }
  return out;
}
/** The first of them, and the others once someone asks. Two are no more than the button would be. */
function Alike(p: { things: Group[] }) {
  const { full } = usePrefs();
  const [open, setOpen] = useState(false);
  const all = full || open || p.things.length < 3;
  return (
    <>
      {(all ? p.things : p.things.slice(0, 1)).map(([subject, changes]) => (
        <Told key={subject} subject={subject} changes={changes} />
      ))}
      {!all && (
        <li className="alike">
          <button type="button" className="link finger" onClick={() => setOpen(true)}>
            {t("The same with {n} others", { n: p.things.length - 1 })}
          </button>
        </li>
      )}
    </>
  );
}

type Asked = Ops["activity.list"]["input"];

/** Changes before a position, and then those before them. What is shown stays while it is read again. */
function Stretch(p: { asked: Asked; before?: number; deep?: number; /** Without it, the first page is all there is. */ onMore?: () => void }) {
  const read = useRead("activity.list", { ...p.asked, ...(p.before === undefined ? {} : { before: p.before }) });
  const last = useRef(read.data);
  if (read.data) last.current = read.data;
  const page = last.current;
  const kindOf = useKinds();
  if (!page) return null;
  // Each thing once, where something last happened to it.
  const claims = claimed(page.changes);
  const agents = agentsIn(page.changes);
  const groups = new Map<string, Change[]>();
  for (const c of page.changes) {
    const it = about(c, claims, agents);
    groups.set(it, [...(groups.get(it) ?? []), c]);
  }
  return (
    <>
      {alike([...groups].filter(([of, changes]) => tell(kindOf.find((k) => k.kind === of.split(":")[0]), of, changes).length > 0)).map((some) => (
        <Alike key={some[0]?.[0]} things={some} />
      ))}
      {page.earlier &&
        p.onMore &&
        (p.deep ? (
          <Stretch asked={p.asked} before={page.earlier} deep={p.deep - 1} onMore={p.onMore} />
        ) : (
          <li>
            <More next={String(page.earlier)} busy={read.isFetching} onMore={p.onMore} />
          </li>
        ))}
    </>
  );
}

function Changes(p: { whose?: "agents" | "people"; by?: string }) {
  const [deep, setDeep] = useState(0);
  const { full } = usePrefs();
  // About a screen of things, and the rest once someone asks.
  const asked: Asked = { kinds, limit: full ? 200 : 40, ...(p.whose && { whose: p.whose }), ...(p.by && { by: p.by }) };
  const first = useRead("activity.list", asked);
  return (
    <Loaded
      read={first}
      empty={(r) =>
        r.changes.length === 0 &&
        !r.earlier && (
          <Notice title={t("Nothing here")}>
            <p>
              {p.by
                ? t("Nothing they did that you can see is on record.")
                : p.whose === "agents"
                ? t("No agent has done anything yet. Add one under Members, and what it does appears here at once.")
                : t("Nothing has happened yet. What people and agents do appears here at once.")}
            </p>
          </Notice>
        )
      }
    >
      {() => (
        <ol className={p.by ? "told names-only by-one" : "told names-only"} aria-label={t("Activity")}>
          <Stretch asked={asked} deep={deep} onMore={() => setDeep(deep + 1)} />
        </ol>
      )}
    </Loaded>
  );
}

/** The last things that one of them did, on their own page, and the way to all of it. */
export function DidLately(p: { member: string }) {
  const asked: Asked = { kinds, limit: 12, by: p.member };
  const read = useRead("activity.list", asked);
  if (!read.data || (read.data.changes.length === 0 && !read.data.earlier)) return null;
  return (
    <Section title={t("What it did")} actions={<Link to={`/activity/by/${p.member}`}>{t("All of it")}</Link>}>
      <ol className="told names-only by-one" aria-label={t("What it did")}>
        <Stretch asked={asked} />
      </ol>
    </Section>
  );
}
/** Everything that one person or agent did, for whoever has to know what they touched. */
function By() {
  const { member = "" } = useParams();
  const name = useRead("access.member", { member }).data?.member.name;
  return (
    <Page title={name ? t("What {name} did", { name }) : t("Activity")} crumbs={[{ name: t("Activity"), to: "/activity" }]}>
      <Changes key={member} by={member} />
    </Page>
  );
}

export function Activity() {
  return (
    <Routes>
      <Route path="work/:id" element={<OneWork />} />
      <Route path="work" element={<Frame><WorkList /></Frame>} />
      <Route path="by/:member" element={<By />} />
      <Route path="agents" element={<Frame><Changes key="agents" whose="agents" /></Frame>} />
      <Route path="people" element={<Frame><Changes key="people" whose="people" /></Frame>} />
      <Route path="*" element={<Frame><Changes key="all" /></Frame>} />
    </Routes>
  );
}
