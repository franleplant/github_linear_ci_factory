// Many reviews in one sitting: which of them need a careful look, and which are small enough to be
// read one below the other (PR-1, PR-5).
import type { Beside, Doubtful, EvidenceBrief, Listed } from "../../api/ops.gen";
import { org, useRead } from "../../api/client";
import { useRef } from "react";
import { fromServer, rich, t } from "../../text";
import { StatusMark, Tag, holdsUp } from "../../ui";
import { CameBackWith, isDoubtful } from "./CameBack";

/** The most lines and files that are read in one go. */
const LINES = 60;
const FILES = 5;
/** The most that the server tells about at a time. */
const TOLD = 50;

export type Pile = "careful" | "usual" | "small";
export const piles: Record<Pile, string> = { careful: t("Look closely"), usual: t("As usual"), small: t("Small and routine") };

/** Something went wrong with what should show that it works. */
const troubled = (b: EvidenceBrief | undefined): boolean => b !== undefined && (b.failing > 0 || b.weakened > 0 || b.disputed > 0);

function pileOf(x: Listed, brief: EvidenceBrief | undefined): Pile {
  if (x.weight?.risk === "high" || x.pull.content.untrusted || x.doubtful || x.left_over || (x.beside && x.beside.how !== "somewhat_alike") || x.beside_unseen || isDoubtful(x.asked_before) || troubled(brief)) return "careful";
  const little = x.size != null && x.size.files <= FILES && x.size.added + x.size.removed <= LINES;
  const shown = x.weight?.risk === "low" || (x.weight?.risk === "medium" && brief !== undefined && holdsUp(brief));
  // Until its agent is done, it may still say that something is left.
  return little && shown && !x.at_work ? "small" : "usual";
}

/** Such as "Bring axios up to date" and "Bring zod up to date". */
function alike(a: Listed, b: Listed): boolean {
  const [x, y] = [a.pull.title.split(/\s+/), b.pull.title.split(/\s+/)];
  return a.pull.author.member === b.pull.author.member && x.length > 2 && x.length === y.length && x.filter((w, i) => w !== y[i]).length <= 1;
}
/** In the order they came, but each beside the first that is like it. */
function together(items: Listed[]): Listed[] {
  const rows: Listed[][] = [];
  for (const x of items) {
    const row = rows.find(([first]) => first && alike(first, x));
    if (row) row.push(x);
    else rows.push([x]);
  }
  return rows.flat();
}

/** All that waits for the reader's own look: asked of them or of a team they are in, or from agents they answer for with nobody asked. From what waited longest. The first page has all of it. */
const useWaiting = (repo?: string | null, enabled = true) => useRead("pulls.list", { waiting: true, ...(repo ? { repo } : {}) }, enabled);

/** The same, by how careful a look each needs. `known`: once it is certain. */
export function useSitting(repo?: string | null, enabled = true) {
  const read = useWaiting(repo, enabled);
  const items = read.data?.items ?? [];
  const asked = items.slice(0, TOLD).map((x) => `pull:${x.pull.id}`);
  const told = useRead("evidence.brief", { on: asked }, asked.length > 0);
  // Each decision makes it another question, so what was told before stands until the answer is there.
  const last = useRef(new Map<string, EvidenceBrief>());
  for (const b of told.data?.items ?? []) last.current.set(b.on, b);
  const by: Record<Pile, Listed[]> = { careful: [], usual: [], small: [] };
  for (const x of items) by[pileOf(x, last.current.get(`pull:${x.pull.id}`))].push(x);
  for (const pile of Object.keys(by) as Pile[]) by[pile] = together(by[pile]);
  const known = read.data !== undefined && (asked.length === 0 || !told.isPending);
  return { read, known, by, all: [...by.careful, ...by.usual, ...by.small], brief: (id: number) => last.current.get(`pull:${id}`) };
}

/** What speaks against letting it go unread, apart from what it changes. */
const doubts: Record<Doubtful, string> = {
  failed: t("A check failed"),
  left: t("Something is left"),
  hidden: t("Its agent said more than you can see"),
  guessed: t("It rests on a guess"),
  unshown: t("Nothing shows what was asked for"),
  reworded: t("What was asked for was changed"),
};

/** Another change to know of first, by its number. */
const besides: Record<Beside["how"], (other: string) => string> = {
  sent_back: (other) => t("Builds on {other}, which was sent back", { other }),
  same_lines: (other) => t("Changes the same lines as {other}", { other }),
  same_wish: (other) => t("Seems to do the same as {other}", { other }),
  somewhat_alike: (other) => t("Much like {other}", { other }),
};

/** What to know of another change. That two titles are a little alike is only a hint. */
export function BesideOther(p: { of: Pick<Listed, "beside" | "beside_unseen"> }) {
  const { beside, beside_unseen } = p.of;
  // One reason is enough to stop, and the one that can be looked up helps more.
  if (beside_unseen && (!beside || beside.how === "somewhat_alike")) {
    return (
      <StatusMark mark="warn" tone="wait">
        {t("Overlaps with work that you cannot see")}
      </StatusMark>
    );
  }
  if (!beside) return null;
  const said = besides[beside.how](`#${beside.pull}`);
  return beside.how === "somewhat_alike" ? (
    <Tag>{said}</Tag>
  ) : (
    <StatusMark mark="warn" tone="wait">
      {said}
    </StatusMark>
  );
}

/** Why it needs a careful look, if that is because of what it changes, where it comes from, what its agent said, what came of the reader's own words, or another change. */
export function Careful(p: { of: Pick<Listed, "weight" | "pull" | "doubtful" | "left_over" | "at_work" | "beside" | "beside_unseen" | "asked_before"> }) {
  const { weight, pull, doubtful, left_over, at_work, asked_before } = p.of;
  const why = weight?.because[0];
  return (
    <>
      {left_over && (
        <StatusMark mark="warn" tone="wait">
          {fromServer(left_over.what)}
        </StatusMark>
      )}
      {(why || pull.content.untrusted) && (
        <StatusMark mark="warn" tone="wait">
          {!why ? t("Comes from outside") : why.reason ? rich("Critical: {why}", { why: <bdi key="why">{why.reason}</bdi> }) : rich("Changes how things are judged: {path}", { path: <bdi key="path">{why.path}</bdi> })}
        </StatusMark>
      )}
      {doubtful && (
        <StatusMark mark={doubtful === "failed" ? "failed" : "warn"} tone={doubtful === "failed" ? "bad" : "wait"}>
          {doubts[doubtful]}
        </StatusMark>
      )}
      {at_work && !doubtful && (
        <StatusMark mark="half" tone="active">
          {t("Its agent is not done yet")}
        </StatusMark>
      )}
      {asked_before && <CameBackWith of={asked_before} />}
      <BesideOther of={p.of} />
    </>
  );
}

const at = (pull: number): string => `read.${org()}.${pull}`;
/** Remembers in this tab that the code was on screen as it is at this commit. */
export function sawCode(pull: number, head: string): void {
  try {
    sessionStorage.setItem(at(pull), head);
  } catch {
    // Without a place to keep it, they are only reminded once too often.
  }
}
export function hasSeenCode(pull: number, head: string): boolean {
  try {
    return sessionStorage.getItem(at(pull)) === head;
  } catch {
    return false;
  }
}
