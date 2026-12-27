// Many reviews in one sitting: which of them need a careful look, and which are small enough to be
// read one below the other (PR-1, PR-5).
import type { EvidenceBrief, Listed } from "../../api/ops.gen";
import { org, useRead } from "../../api/client";
import { useRef } from "react";
import { rich, t } from "../../text";
import { StatusMark, holdsUp } from "../../ui";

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
  if (x.weight?.risk === "high" || x.pull.content.untrusted || troubled(brief)) return "careful";
  const little = x.size != null && x.size.files <= FILES && x.size.added + x.size.removed <= LINES;
  const shown = x.weight?.risk === "low" || (x.weight?.risk === "medium" && brief !== undefined && holdsUp(brief));
  return little && shown ? "small" : "usual";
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

/** All that waits for the reader's own review, asked of them or of a team they are in, from what waited longest. The first page has all of it. */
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

/** Why it needs a careful look, if that is because of what it changes or where it comes from. */
export function Careful(p: { of: Pick<Listed, "weight" | "pull"> }) {
  const { weight, pull } = p.of;
  const why = weight?.because[0];
  if (!why && !pull.content.untrusted) return null;
  return (
    <StatusMark mark="warn" tone="wait">
      {!why ? t("Comes from outside") : why.reason ? rich("Critical: {why}", { why: <bdi key="why">{why.reason}</bdi> }) : rich("Changes how things are judged: {path}", { path: <bdi key="path">{why.path}</bdi> })}
    </StatusMark>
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
