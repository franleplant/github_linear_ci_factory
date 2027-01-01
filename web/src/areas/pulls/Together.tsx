// The small and routine reviews one below the other, each with its lines, to decide about them there.
// Nothing is approved or merged with the others that was not on screen to its end.
import { type ReactNode, useEffect, useRef, useState } from "react";
import { Link, useSearchParams } from "react-router";
import { type Refused, useRead, useStart } from "../../api/client";
import type { Changed, EvidenceBrief, Listed, Merges } from "../../api/ops.gen";
import { plural, rich, t } from "../../text";
import { Act, ChangedLines, Counts, Dialog, FormButton, Keys, Loaded, Notice, Page, Repeated, Said, SeenEnd, Shows, type Mark, StatusMark, type Tone, Tag, TextField, Who, toast, useCommand, useInView } from "../../ui";
import { AskedBefore } from "../agents/Corrections";
import { YouAsked } from "./CameBack";
import { BesideOther, piles, sawCode, useSitting } from "./Sitting";
import { NextReview } from "./Yours";
import { home, verdicts } from "./state";

/** As many as someone reads in one go. The next ones come after them. */
const MOST = 20;
/** What someone decided: to let it go, by an approval or by merging it where nothing else is missing, or not. */
type Decided = "approve" | "request_changes" | Merges;
/** How each is let go. */
const goes = (of: Listed): Exclude<Decided, "request_changes"> => of.merges ?? "approve";
const settled: Record<Decided, { mark: Mark; tone?: Tone; name: string }> = {
  approve: verdicts.approve,
  request_changes: verdicts.request_changes,
  at_once: { mark: "done", tone: "good", name: t("Merged") },
  through_queue: { mark: "done", tone: "good", name: t("In the merge queue") },
};
const ops = { approve: "pulls.approve", at_once: "pulls.merge", through_queue: "queue.add" } as const;
function OneFile(p: { pull: number; file: Changed; onShown: () => void }) {
  const { file } = p;
  const read = useRead("pulls.diff", { pull: p.pull, path: file.path });
  const whole = read.data?.parts != null && !read.data.cut;
  const shown = useRef(p.onShown);
  shown.current = p.onShown;
  useEffect(() => {
    if (whole) shown.current();
  }, [whole]);
  return (
    <div className="together-file">
      <p className="small">
        <span className="mono" dir="ltr">
          {file.moved_from && <span className="muted">{file.moved_from} → </span>}
          {file.path}
        </span>{" "}
        {!file.before && <Tag tone="good">{t("New")}</Tag>} {!file.after && <Tag tone="bad">{t("Deleted")}</Tag>}
      </p>
      <Loaded read={read}>
        {(d) => (
          <>
            {!d.parts ? (
              <p className="nothing">{t("Not text, or too large to compare here.")}</p>
            ) : d.parts.length === 0 ? (
              <p className="nothing">{t("No lines differ. It was moved, or whether it can be run changed.")}</p>
            ) : (
              <ChangedLines parts={d.parts} path={file.path} pull={p.pull} />
            )}
            {d.cut && <p className="nothing">{t("There are more changed lines than can be shown here.")}</p>}
          </>
        )}
      </Loaded>
    </div>
  );
}

/** What it changes. `onSeen` gets the commit whose lines were on screen. */
function Lines(p: { pull: number; onSeen: (head: string) => void; children: (head: string) => ReactNode }) {
  const read = useRead("pulls.changes", { pull: p.pull });
  const [shown, setShown] = useState<string[]>([]);
  return (
    <Loaded read={read}>
      {(out) => {
        const whole = out.total === out.files.length && out.files.every((f) => shown.includes(`${out.head}/${f.path}`));
        return (
          <>
            {out.files.map((f) => (
              <OneFile key={`${out.head}/${f.path}`} pull={p.pull} file={f} onShown={() => setShown((now) => [...now, `${out.head}/${f.path}`])} />
            ))}
            {whole && <SeenEnd key={out.head} onSeen={() => p.onSeen(out.head)} />}
            {p.children(out.head)}
          </>
        );
      }}
    </Loaded>
  );
}

/** What it says of itself: the first words, and the rest on demand. */
function Says(p: { text: string }) {
  const [first = "", ...rest] = p.text.trim().split(/\n\s*\n/);
  if (!first) return null;
  return (
    <div className="together-says">
      <Said text={first} />
      {rest.length > 0 && (
        <details>
          <summary className="muted small">{t("Read all of it")}</summary>
          <Said text={rest.join("\n\n")} />
        </details>
      )}
    </div>
  );
}

function One(p: { of: Listed; /** Said where there are several. */ repo: boolean; brief: EvidenceBrief | undefined; seen: boolean; problem: string | undefined; onSeen: (head: string) => void; onDecided: (v: Decided) => void }) {
  const { pull, size, repo_name } = p.of;
  const box = useRef<HTMLElement>(null);
  const near = useInView(box, 800);
  const [begun, setBegun] = useState(false);
  useEffect(() => {
    if (near) setBegun(true);
  }, [near]);
  return (
    <article ref={box} className="together-one" tabIndex={-1} aria-labelledby={`together-${pull.id}`} data-pull={pull.id} data-seen={p.seen}>
      <header>
        <h2 id={`together-${pull.id}`}>
          <Link to={home(pull.id)} dir="auto">
            {pull.title}
          </Link>
        </h2>
        <p className="muted small together-facts names-only">
          <span className="mono">#{pull.id}</span>
          {p.repo && <bdi className="mono">{repo_name}</bdi>}
          <Who id={pull.author.member} />
          {size && <Counts added={size.added} removed={size.removed} />}
          {p.brief && p.brief.claims > 0 && <Shows brief={p.brief} />}
          {pull.auto && <Tag tone="active">{t("Merges when ready")}</Tag>}
          <BesideOther of={p.of} />
        </p>
      </header>
      {p.of.asked_before && <YouAsked of={p.of.asked_before} />}
      <Says text={pull.description} />
      {begun && (
        <Lines pull={pull.id} onSeen={p.onSeen}>
          {(head) => (
            <Repeated value={true}>
              <div className="actions">
                {goes(p.of) === "approve" ? (
                  <Act op="pulls.approve" input={{ pull: pull.id, head, text: "" }} of={pull.title} onDone={() => p.onDecided("approve")} />
                ) : (
                  <Act op={goes(p.of) === "at_once" ? "pulls.merge" : "queue.add"} input={{ pull: pull.id, head }} of={pull.title} onDone={() => p.onDecided(goes(p.of))} />
                )}
                <FormButton op="pulls.request_changes" input={(form) => ({ pull: pull.id, head, text: String(form.get("text")) })} onDone={() => p.onDecided("request_changes")}>
                  <TextField name="text" label={t("What has to change")} required autoFocus rows={4} />
                </FormButton>
                {p.seen && <span className="muted small">{t("Seen")}</span>}
              </div>
            </Repeated>
          )}
        </Lines>
      )}
      {p.problem && (
        <p role="alert">
          <StatusMark mark="failed" tone="bad">
            {p.problem}
          </StatusMark>
        </p>
      )}
    </article>
  );
}

/** One that needs nothing more on this page. */
function Settled(p: { of: Listed; how: Decided | undefined; waits: boolean }) {
  const { pull } = p.of;
  const how = p.how && settled[p.how];
  return (
    <>
      <p className="together-settled">
        <StatusMark mark={how?.mark ?? (p.waits ? "warn" : "empty")} {...(how?.tone ? { tone: how.tone } : p.waits ? { tone: "wait" as const } : {})}>
          {how?.name ?? (p.waits ? t("It needs a closer look now") : t("No longer waits for you"))}
        </StatusMark>
        <Link to={home(pull.id)} dir="auto">
          {pull.title}
        </Link>
      </p>
      {p.how === "request_changes" && <AskedBefore about={`pull:${pull.id}`} />}
    </>
  );
}

/** What a press does with these, and with how many. */
function lets(them: { of: Listed }[]): string {
  const merge = them.filter((x) => x.of.merges).length;
  const approve = them.length - merge;
  if (merge === 0) return plural(approve, { one: "Approve this {n}", other: "Approve these {n}" });
  if (approve === 0) return plural(merge, { one: "Merge this {n}", other: "Merge these {n}" });
  return t("Approve {approve} and merge {merge}", { approve, merge });
}

/** Lets those go that were seen, one after another, once their names were read. */
function LetGo(p: { seen: { of: Listed; head: string }[]; onDecided: (pull: number, how: Decided) => void; onProblem: (pull: number, why: string) => void }) {
  const { seen } = p;
  const start = useStart();
  const [asking, setAsking] = useState<typeof seen>();
  const [busy, setBusy] = useState(false);
  const now = asking ?? [];
  const [approve, merge] = [now.filter((x) => !x.of.merges), now.filter((x) => x.of.merges)];
  const merging = asking?.filter((x) => x.of.pull.auto).length ?? 0;
  const go = async () => {
    if (!asking || busy) return;
    setBusy(true);
    let failed = 0;
    for (const { of, head } of asking) {
      try {
        const how = goes(of);
        if (how === "approve") await start(ops[how], { pull: of.pull.id, head, text: "" });
        else await start(ops[how], { pull: of.pull.id, head });
        p.onDecided(of.pull.id, how);
      } catch (e) {
        failed++;
        p.onProblem(of.pull.id, (e as Refused).refusal.message);
      }
    }
    setBusy(false);
    setAsking(undefined);
    if (failed > 0) toast({ text: plural(failed, { one: "{n} did not go. Beside it stands why.", other: "{n} did not go. Beside each stands why." }), problem: true });
  };
  return (
    <>
      <button type="button" className="button primary" aria-disabled={seen.length === 0} aria-haspopup="dialog" onClick={() => seen.length > 0 && setAsking(seen)}>
        {seen.length === 0 ? t("Approve those you have seen") : lets(seen)}
      </button>
      <Dialog open={asking !== undefined} label={plural(now.length, { one: "Let {n} pull request go?", other: "Let {n} pull requests go?" })} onClose={() => !busy && setAsking(undefined)} alert>
        <div className="dialog-body">
          {[approve, merge].map(
            (them, i) =>
              them.length > 0 && (
                <section key={i}>
                  {/* One kind is named on the button. */}
                  {approve.length > 0 && merge.length > 0 && <h3>{i === 0 ? t("Approve") : t("Merge")}</h3>}
                  <ul className="together-names">
                    {them.map(({ of }) => (
                      <li key={of.pull.id}>
                        <span className="mono muted">#{of.pull.id}</span> <bdi>{of.pull.title}</bdi>
                      </li>
                    ))}
                  </ul>
                </section>
              ),
          )}
          {merge.length > 0 && <p>{t("Nobody else has to look at those that merge. Each can be taken back later with Revert.")}</p>}
          {merging > 0 && <p>{plural(merging, { one: "{n} of them merges by itself as soon as nothing else is missing.", other: "{n} of them merge by themselves as soon as nothing else is missing." })}</p>}
        </div>
        <footer className="end">
          <button type="button" className="button" aria-disabled={busy} onClick={() => !busy && setAsking(undefined)}>
            {t("Cancel")}
          </button>
          <button type="button" className="button primary" autoFocus aria-disabled={busy} aria-busy={busy} onClick={() => void go()}>
            {lets(now)}
          </button>
        </footer>
      </Dialog>
    </>
  );
}

/** For how many frames the focus is brought back to where someone goes on. */
const FRAMES = 30;
/** What ends above this is left behind. */
const TOP = 40;
/** Goes from one to the next, and decides about the one someone is at. */
function useKeys() {
  const box = useRef<HTMLDivElement>(null);
  const all = () => [...(box.current?.querySelectorAll<HTMLElement>(".together-one") ?? [])];
  const at = (them: HTMLElement[]): number => {
    const focus = them.findIndex((x) => x.contains(document.activeElement));
    return focus >= 0 ? focus : them.findIndex((x) => x.getBoundingClientRect().bottom > TOP);
  };
  const go = (to: HTMLElement | undefined) => {
    if (!to) return;
    to.focus({ preventScroll: true });
    to.scrollIntoView({ block: "start" });
  };
  const move = (by: number) => {
    const them = all();
    const inside = them.findIndex((x) => x.contains(document.activeElement));
    if (inside >= 0) return go(them[Math.max(0, inside + by)]);
    // Whoever only scrolled means the first that begins on this screen, or the one before it.
    const here = them.findIndex((x) => x.getBoundingClientRect().top >= 0);
    const next = here < 0 ? them.length - 1 : here;
    go(them[Math.max(0, by > 0 ? next : next - 1)]);
  };
  const press = (what: string) => {
    const them = all();
    them[at(them)]?.querySelector<HTMLElement>(what)?.click();
  };
  useCommand({ id: "together-next", name: t("Next change"), keys: "j", run: () => move(1) });
  useCommand({ id: "together-before", name: t("Previous change"), keys: "k", run: () => move(-1) });
  useCommand({ id: "together-approve", name: t("Approve or merge this one"), keys: "p", run: () => press(".act .button") });
  useCommand({ id: "together-changes", name: t("Request changes on this one"), keys: "r", run: () => press('.actions > [aria-haspopup="dialog"]') });
  /** Where to go on once this one is folded away. */
  const after = (pull: number) => {
    const them = all();
    const i = them.findIndex((x) => x.dataset.pull === String(pull));
    const next = them[i + 1] ?? them[i - 1];
    if (!next) return;
    // The dialog in which someone said why holds the focus until it is gone, and then drops it. Whoever
    // went elsewhere meanwhile stays there.
    const step = (left: number) => {
      const here = document.activeElement;
      const lost = !here || here === document.body || them[i]?.contains(here) || here.closest('[role="dialog"]');
      if (!next.isConnected || left === 0 || !(lost || here === next)) return;
      if (lost) next.focus({ preventScroll: true });
      requestAnimationFrame(() => step(left - 1));
    };
    requestAnimationFrame(() => {
      const { top } = next.getBoundingClientRect();
      if (top < TOP || top > innerHeight / 2) next.scrollIntoView({ block: "start" });
      step(FRAMES);
    });
  };
  return { box, after };
}

type Sitting = ReturnType<typeof useSitting>;
function Going(p: { sitting: Sitting; back: string; onMore: () => void }) {
  const { by, all, brief } = p.sitting;
  // They stay where they are, whatever comes and goes meanwhile.
  const [first] = useState(() => by.small.slice(0, MOST));
  const [decided, setDecided] = useState<Record<number, Decided>>({});
  const [seen, setSeen] = useState<Record<number, string>>({});
  const [problems, setProblems] = useState<Record<number, string>>({});
  const { box, after } = useKeys();
  const now = first.map((x) => ({ of: all.find((y) => y.pull.id === x.pull.id) ?? x, waits: all.some((y) => y.pull.id === x.pull.id), small: by.small.some((y) => y.pull.id === x.pull.id) }));
  const left = now.filter((x) => x.small && !decided[x.of.pull.id]);
  const read = left.flatMap(({ of }) => (seen[of.pull.id] === of.pull.head ? [{ of, head: of.pull.head }] : []));
  const more = by.small.filter((x) => !first.some((y) => y.pull.id === x.pull.id)).length;
  const count = (v: Decided) => Object.values(decided).filter((x) => x === v).length;
  const merged = count("at_once") + count("through_queue");
  const decide = (id: number, v: Decided) => setDecided((d) => ({ ...d, [id]: v }));
  return (
    <div className="together" ref={box}>
      {left.length > 0 && (
        <p className="muted small together-about">
          {t("Little changes, only in documents and tests or with evidence that holds up. None touches critical code.")}{" "}
          <span className="together-keys">{rich("{next} and {before} go from one to another, {approve} lets one go, {changes} asks for changes.", { next: <Keys key="j" keys="j" seen />, before: <Keys key="k" keys="k" seen />, approve: <Keys key="p" keys="p" seen />, changes: <Keys key="r" keys="r" seen /> })}</span>
        </p>
      )}
      {now.map(({ of, waits }) => {
        const { id } = of.pull;
        return left.some((x) => x.of === of) ? (
          <One
            key={id}
            of={of}
            repo={new Set(first.map((x) => x.pull.repo)).size > 1}
            brief={brief(id)}
            seen={seen[id] === of.pull.head}
            problem={problems[id]}
            onSeen={(head) => {
              sawCode(id, head);
              setSeen((s) => ({ ...s, [id]: head }));
            }}
            onDecided={(v) => {
              after(id);
              decide(id, v);
            }}
          />
        ) : (
          <Settled key={id} of={of} how={decided[id]} waits={waits} />
        );
      })}
      {left.length > 0 ? (
        <div role="region" className="bulk" aria-label={t("All of these")}>
          <strong role="status">{t("{n} of {all} seen", { n: read.length, all: left.length })}</strong>
          <LetGo seen={read} onDecided={decide} onProblem={(id, why) => setProblems((x) => ({ ...x, [id]: why }))} />
        </div>
      ) : (
        <Notice title={now.some((x) => x.waits && !decided[x.of.pull.id]) ? t("No small ones are left here") : t("You decided about all of these")}>
          <p role="status">
            {(count("approve") > 0 || merged === 0) && plural(count("approve"), { one: "You approved {n}.", other: "You approved {n}." })} {merged > 0 && plural(merged, { one: "You let {n} merge.", other: "You let {n} merge." })} {count("request_changes") > 0 && plural(count("request_changes"), { one: "You asked for changes on {n}.", other: "You asked for changes on {n}." })}{" "}
            {p.sitting.all.length === 0 && t("Nothing else waits for your review.")}
          </p>
          <div className="actions">
            {more > 0 && (
              <button type="button" className="button" onClick={p.onMore}>
                {plural(more, { one: "Go through {n} more", other: "Go through {n} more" })}
              </button>
            )}
            <NextReview after={0} primary />
            <Link className="button" to={p.back}>
              {t("Back to the list")}
            </Link>
          </div>
        </Notice>
      )}
    </div>
  );
}

export function Together() {
  const repo = useSearchParams()[0].get("repo");
  const back = `/pulls/review${repo ? `?repo=${encodeURIComponent(repo)}` : ""}`;
  const sitting = useSitting(repo);
  const [round, setRound] = useState(0);
  // Whoever is at it stays at it, also while the last one is on its way out of the list.
  const begun = useRef(false);
  if (sitting.known && sitting.by.small.length > 0) begun.current = true;
  return (
    <Page title={piles.small} crumbs={[{ name: t("Pull requests"), to: "/pulls" }, { name: t("For you to review"), to: back }]}>
      <Loaded read={sitting.read}>
        {() =>
          begun.current ? (
            <Going key={round} sitting={sitting} back={back} onMore={() => setRound(round + 1)} />
          ) : (
            sitting.known && (
              <Notice title={t("Nothing small waits for you")}>
                <Link className="button" to={back}>
                  {t("Back to the list")}
                </Link>
              </Notice>
            )
          )
        }
      </Loaded>
    </Page>
  );
}
