// Everything that happens, as it happens, with who did it and how (MCP-5).
import { type ReactNode, useRef, useState } from "react";
import { Route, Routes, useLocation } from "react-router";
import { useRead } from "../../api/client";
import { type ActivityChange as Change, type Happened, type Ops, events } from "../../api/ops.gen";
import { t } from "../../text";
import { Loaded, More, Notice, Page, Reference, Tabs, Tag, Through, Time, Who } from "../../ui";
import { useKind } from "../../ui/things";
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

/** One object, and what just happened to it. */
function Told(p: { subject: string; changes: Change[] }) {
  const { kind } = useKind(p.subject);
  const said = p.changes.flatMap((c, i) => {
    const own = kind?.happened;
    const sentence = own ? own(asHappened(c)) : t(events[c.kind] ?? c.kind);
    return sentence === undefined ? [] : [{ c, i, sentence, named: own !== undefined }];
  });
  if (said.length === 0) return null;
  // Bookkeeping that nobody did, on something without a page, leads nowhere and says nothing.
  if (!kind && p.changes.every((c) => c.route === "system")) return null;
  return (
    <li>
      {kind && <Reference subject={p.subject} />}
      <ol>
        {said.map(({ c, i, sentence, named }) => (
          <li key={`${c.seq}:${i}`}>
            {!named && c.route !== "system" && <Who id={c.by} client={c.client} />}
            <span className="sentence">{sentence}</span>
            {c.untrusted && <Tag tone="wait">{t("Untrusted")}</Tag>}
            <Through route={c.route} askedBy={c.asked_by} suggested={c.suggested} />
            <Time at={c.at} style="age" />
          </li>
        ))}
      </ol>
    </li>
  );
}

type Asked = Ops["activity.list"]["input"];

/** Changes before a position, and then those before them. What is shown stays while it is read again. */
function Stretch(p: { asked: Asked; before?: number; deep: number; onMore: () => void }) {
  const read = useRead("activity.list", { ...p.asked, ...(p.before === undefined ? {} : { before: p.before }) });
  const last = useRef(read.data);
  if (read.data) last.current = read.data;
  const page = last.current;
  if (!page) return null;
  const groups: { subject: string; changes: Change[] }[] = [];
  for (const c of page.changes) {
    const now = groups.at(-1);
    if (now?.subject === c.subject) now.changes.push(c);
    else groups.push({ subject: c.subject, changes: [c] });
  }
  return (
    <>
      {groups.map((g) => (
        <Told key={`${g.changes.at(-1)?.seq}:${g.subject}`} {...g} />
      ))}
      {page.earlier &&
        (p.deep > 0 ? (
          <Stretch asked={p.asked} before={page.earlier} deep={p.deep - 1} onMore={p.onMore} />
        ) : (
          <li>
            <More next={String(page.earlier)} busy={read.isFetching} onMore={p.onMore} />
          </li>
        ))}
    </>
  );
}

function Changes(p: { whose?: "agents" | "people" }) {
  const [deep, setDeep] = useState(0);
  const asked: Asked = p.whose ? { whose: p.whose } : {};
  const first = useRead("activity.list", asked);
  return (
    <Loaded
      read={first}
      empty={(r) =>
        r.changes.length === 0 &&
        !r.earlier && (
          <Notice title={t("Nothing here")}>
            <p>
              {p.whose === "agents"
                ? t("No agent has done anything yet. Add one under Members, and what it does appears here at once.")
                : t("Nothing has happened yet. What people and agents do appears here at once.")}
            </p>
          </Notice>
        )
      }
    >
      {() => (
        <ol className="told" aria-label={t("Activity")}>
          <Stretch asked={asked} deep={deep} onMore={() => setDeep(deep + 1)} />
        </ol>
      )}
    </Loaded>
  );
}

export function Activity() {
  return (
    <Routes>
      <Route path="work/:id" element={<OneWork />} />
      <Route path="work" element={<Frame><WorkList /></Frame>} />
      <Route path="agents" element={<Frame><Changes key="agents" whose="agents" /></Frame>} />
      <Route path="people" element={<Frame><Changes key="people" whose="people" /></Frame>} />
      <Route path="*" element={<Frame><Changes key="all" /></Frame>} />
    </Routes>
  );
}
