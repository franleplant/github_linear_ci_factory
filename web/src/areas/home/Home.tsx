// What needs someone now (NAV-2). The server decides the order: what may be going
// wrong, then what people wait for, then agents, then other work, then the rest, each by how long. The one that is open
// is beside the list, with everything it takes to settle it.
import { ChevronLeft, ChevronRight, CircleHelp, MessageSquare } from "lucide-react";
import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { Link, Navigate, Route, Routes, useSearchParams } from "react-router";
import { org, useAll, useRead, useStart } from "../../api/client";
import type { AgentNow, LandedThing, LandedWhy, Need, NeedAction, OpName, Ops, SameQuestion } from "../../api/ops.gen";
import { fromServer, number, plural, rich, t } from "../../text";
import { Act, AskedFor, By, Day, InShort, Keys, Loaded, Notice, Page, Preview, Reference, Rows, Said, Section, Shows, StatusMark, Tag, Time, Who, WishMark, Written, useBeside, useBrief, useCommand, useGlance, useKind, useMembers, useNames, useOpenBeside, usePrefs } from "../../ui";
import { FreeToTake } from "../tickets/FreeToTake";
import { NewTicket } from "../tickets/NewTicket";
import { Welcome } from "./Welcome";
import { Reply } from "../chat/Reply";
import { useSitting } from "../pulls/Sitting";
import { Badge as InboxBadge } from "../inbox/Badge";
import { Away, CaughtUp } from "./Away";
import { Each } from "./Each";
import { Line } from "./Line";
import { type Item, gather, unlike } from "./alike";
import "./home.css";

const headings = () => ({
  alarm: t("Look at this first"),
  people: t("People wait for you"),
  agents: t("Agents wait for you"),
  work: t("Other work waits for this"),
  nobody: t("Yours, and holding nobody up"),
});
type Screen = Ops["home.show"]["output"];
/** As many reviews as are listed here. */
const REVIEWS = 5;
type Held = keyof ReturnType<typeof headings>;

const keyOf = (n: Item): string => (n.each ? `alike-${n.alike?.key}` : `${n.kind}-${n.about}`);
const wide = () => matchMedia("(min-width: 1001px)").matches;

/** Read up to a message, and not one message by itself: that is so where everything is said to them. */
const isDirect = (n: Need): boolean => n.kind === "conversation" && n.about.startsWith("channel:") && n.actions.some((a) => a.op === "chat.mark_read" && (a.input as Ops["chat.mark_read"]["input"]).upto != null);

/** One thing that needs someone. It opens beside the list, or on a phone in place of it. */
function NeedRow(p: { need: Item; here: boolean; twin: boolean; onAgain: () => void }) {
  const { need } = p;
  const { kind, id } = useKind(need.about);
  const open = useOpenBeside("need");
  const name = useNames();
  const { full } = usePrefs();
  // In one line, without anything in it to press.
  const said = need.said?.replace(/@member:([\w-]+)/g, (_, m: string) => name(m)).replace(/^- /gm, "· ").replace(/\s+/g, " ");
  // Where something was said is not yet what was said, so that is there as well, with who said it.
  const by = need.said_by ? name(need.said_by.member) : "";
  const mine = `@member:${useRead("access.me", {}).data?.id}`;
  const words = need.kind === "conversation" ? (need.said?.startsWith(mine) ? said?.slice(name(mine.slice(8)).length).replace(/^[\s,:]+/, "") : said) : undefined;
  // Two that read alike are told apart by what they are about, or by where they were asked.
  const of = p.twin && !need.same ? (need.for?.ticket ?? need.for?.case ?? "") : "";
  const about = useGlance(of).data?.title;
  const place = useGlance(p.twin && !of ? need.place : "").data?.title;
  const to = `?need=${encodeURIComponent(keyOf(need))}`;
  const direct = isDirect(need);
  const Icon = direct ? MessageSquare : (kind?.icon ?? CircleHelp);
  return (
    <li className="row home-row">
      <Icon aria-label={direct ? t("Direct message") : kind?.name} className="home-kind" />
      <Link
        className="row-main"
        to={to}
        aria-current={p.here || undefined}
        // Going down the list with the keyboard opens each one, where there is room beside it.
        onFocus={() => wide() && !p.here && open(keyOf(need))}
        onClick={(e) => {
          if (!wide() || !p.here || e.metaKey || e.ctrlKey) return;
          e.preventDefault();
          if (e.detail === 0) p.onAgain();
        }}
      >
        <span className="name" dir="auto">
          {need.each ? <Asking of={need} each={need.each} /> : (need.title ?? id)}
        </span>
      </Link>
      <span className="meta home-age">
        <Time at={need.since} style="age" />
      </span>
      <span className="home-what">
        {need.urgent && (
          <StatusMark mark="warn" tone="bad">
            {t("Urgent")}
          </StatusMark>
        )}
        {need.each && <OfThem of={need} each={need.each} />}
        {need.each || (!full && !need.same) ? null : need.same ? <span>{plural(need.same.length, { one: "{n} asks this", other: "{n} ask the same" })}</span> : <span dir="auto">{fromServer(need.what)}</span>}
        {about && <bdi>{about}</bdi>}
        {p.twin && place && <span>{rich("in {place}", { place: <bdi key="place">{place}</bdi> })}</span>}
        {full && !need.each && need.kind !== "request" && <WishMark subject={need.about} />}
      </span>
      {words && (
        <span className="home-brief muted">
          {by && by !== need.title ? rich("{who}: {words}", { who: <bdi key="w">{by}</bdi>, words: <bdi key="s">{words}</bdi> }) : <bdi>{words}</bdi>}
        </span>
      )}
      {full && said && !words && !need.each && (
        <span className="home-brief" dir="auto">
          {said}
        </span>
      )}
    </li>
  );
}

/** What several questions of one kind ask. Where the words differ, who asks says it for all of them. */
function Asking(p: { of: Item; each: Need[] }) {
  const { of, each } = p;
  const name = useNames();
  const workflow = useGlance(of.alike?.workflow ?? "").data?.title;
  if (each.every((n) => n.title === of.title)) return of.title;
  const who = workflow ?? (of.holds_up[0] ? name(of.holds_up[0]) : undefined);
  return who ? plural(each.length, { one: "{n} question from {who}", other: "{n} questions from {who}" }, { who }) : of.title;
}
/** How many there are, and how many of them need a look of their own. */
function OfThem(p: { of: Item; each: Need[] }) {
  const workflow = useGlance(p.of.alike?.workflow ?? "").data?.title;
  const odd = unlike(p.each).size;
  return (
    <>
      {/* Where the words differ, the line above says how many. */}
      {p.each.every((n) => n.title === p.of.title) && <span>{workflow ? rich("{n} from {who}", { n: p.each.length, who: <bdi key="w">{workflow}</bdi> }) : plural(p.each.length, { one: "{n} question", other: "{n} questions" })}</span>}
      {odd > 0 && (
        <StatusMark mark="warn" tone="wait">
          {plural(odd, { one: "{n} is unlike the others", other: "{n} are unlike the others" })}
        </StatusMark>
      )}
    </>
  );
}

/** They gave this answer themselves before. What someone else said is shown, and not chosen for them. */
const own = (a: NeedAction): boolean => a.before !== undefined && a.before !== null && !a.before.by;
/** The options of a decision, each with what happens then. An answer is final, so one is chosen first and then given. */
function Options(p: { need: Need }) {
  const { actions } = p.need;
  const [at, setAt] = useState(() => Math.max(0, actions.findIndex(own), actions.some(own) ? 0 : actions.findIndex((a) => a.recommended)));
  const [apart, setApart] = useState<string[]>([]);
  const same = p.need.same ?? [];
  const box = useRef<HTMLDivElement>(null);
  const [words, setWords] = useState("");
  // None of the options may fit, so the last choice is what someone writes.
  const other = p.need.own_words && actions[0] ? { ...actions[0], label: words.trim(), then: null, input: { ...(actions[0].input as object), option: actions.length, own_words: words.trim() } } : undefined;
  const writes = other !== undefined && at === actions.length;
  const chosen = writes ? other : actions[at];
  if (!chosen) return null;
  // Where an answer means something else for each of them, that is read before it is given.
  const differs = !chosen.then && same.some((s) => s.then[at]);
  const askers = same.length > 0 && <Askers same={same} option={at} says={differs} apart={apart} onApart={setApart} />;
  const choose = (i: number) => {
    setAt(i);
    // What to write in has the focus once it is there.
    if (i < actions.length) box.current?.querySelectorAll("input")[i]?.focus();
  };
  return (
    <div
      ref={box}
      onKeyDown={(e) => {
        if (e.key !== "Enter" || e.nativeEvent.isComposing || !(e.target instanceof HTMLInputElement) || e.target.type === "checkbox") return;
        e.preventDefault();
        box.current?.querySelector<HTMLElement>(".home-do .button")?.click();
      }}
    >
      <ul className="home-options" role="radiogroup" aria-labelledby="home-open-title">
        {actions.map((a: NeedAction, i) => (
          <Option key={JSON.stringify(a.input)} action={a} n={i + 1} chosen={i === at} onChoose={() => choose(i)} />
        ))}
        {other && <Own n={actions.length + 1} chosen={writes} words={words} onWords={setWords} onChoose={() => choose(actions.length)} />}
      </ul>
      {differs && askers}
      <div className="home-do">
        {writes && !words.trim() ? (
          <button type="button" className="button primary" aria-disabled>
            {t("Answer")}
          </button>
        ) : (
          (same.length === 0 || apart.length < same.length) && <Act op={chosen.op as OpName} input={without(chosen.input, apart) as Ops[OpName]["input"]} of={chosen.label ?? ""} done={t("Answered: {option}", { option: chosen.label ?? "" })} leads={(one) => (one && "id" in one ? { to: `/chat/d/${one.id}`, label: t("Change") } : undefined)} primary />
        )}
        <Open about={p.need.about} />
      </div>
      {!differs && askers}
    </div>
  );
}
/** The input of an answer to several, without those that are to be answered separately. */
function without(input: unknown, apart: string[]): unknown {
  const all = input as { decisions?: string[] };
  return all.decisions ? { ...all, decisions: all.decisions.filter((d) => !apart.includes(`decision:${d}`)) } : input;
}
/** What tells one of them from the others: the ticket it is for, or else the run that asks. */
function about(s: SameQuestion): string[] {
  const run = s.by.run ? [`run:${s.by.run}`] : [];
  const rest = s.affects.filter((a) => a !== run[0]);
  return rest.length > 0 ? rest : run;
}
/** Everyone who asks the same, with what each will do where that differs. Any of them can be left out, and then stays open by itself. */
function Askers(p: { same: SameQuestion[]; option: number; says: boolean; apart: string[]; onApart: (apart: string[]) => void }) {
  const names = useNames();
  const { full } = usePrefs();
  return (
    <details className="folded" open={full || p.says}>
      <summary>
        <h3>{t("Who asks this")}</h3>
        <span className="muted small">{number(p.same.length)}</span>
      </summary>
    <fieldset className="home-askers" aria-label={t("Who asks this")}>
      <ul>
        {p.same.map((s) => (
          <li key={s.about}>
            <input
              type="checkbox"
              aria-label={t("Answer {who} with this", { who: names(s.by.member) })}
              checked={!p.apart.includes(s.about)}
              onChange={(e) => p.onApart(e.currentTarget.checked ? p.apart.filter((a) => a !== s.about) : [...p.apart, s.about])}
            />
            <span>
              <By of={{ ...s.by, run: null }} />{" "}
              {about(s).map((a) => (
                <Reference key={a} subject={a} plain />
              ))}
              {p.says && s.then[p.option] && (
                <span className="muted" dir="auto">
                  {s.then[p.option]}
                </span>
              )}
            </span>
          </li>
        ))}
      </ul>
      <p className="muted small">{t("Leave one out to answer it separately.")}</p>
    </fieldset>
    </details>
  );
}
function Option(p: { action: NeedAction; n: number; chosen: boolean; onChoose: () => void }) {
  const { action, n } = p;
  const name = action.label ?? "";
  const keys = n < 10 ? String(n) : undefined;
  const id = useId();
  useCommand({ id: `choose:${n}`, name: t("Choose: {option}", { option: name }), ...(keys ? { keys } : {}), run: p.onChoose });
  return (
    <li role="none">
      <label>
        <input type="radio" name="option" checked={p.chosen} onChange={p.onChoose} aria-describedby={id} />
        <bdi className="name">{name}</bdi>
        {keys && <Keys keys={keys} />}
      </label>
      <p id={id} className="muted">
        {action.recommended && <>{t("Recommended")}. </>}
        <bdi>{action.then}</bdi>
        {action.before?.by && (
          <>
            {" "}
            {rich("{who} gave this answer to the same question, {time}.", { who: <Who key="w" id={action.before.by.member} client={action.before.by.client} />, time: <Time key="t" at={action.before.at} /> })}
          </>
        )}
        {action.before && !action.before.by && (
          <>
            {" "}
            {action.before.place
              ? rich("You answered this for {place}, {time}.", { place: <bdi key="p">{action.before.place}</bdi>, time: <Time key="t" at={action.before.at} /> })
              : rich("You answered this before, {time}.", { time: <Time key="t" at={action.before.at} /> })}
          </>
        )}
      </p>
    </li>
  );
}

/** An answer that whoever asked did not think of, or a question back. */
function Own(p: { n: number; chosen: boolean; words: string; onWords: (words: string) => void; onChoose: () => void }) {
  const keys = p.n < 10 ? String(p.n) : undefined;
  useCommand({ id: `choose:${p.n}`, name: t("Something else"), ...(keys ? { keys } : {}), run: p.onChoose });
  return (
    <li role="none">
      <label>
        <input type="radio" name="option" checked={p.chosen} onChange={p.onChoose} />
        <span className="name">{t("Something else")}</span>
        {keys && <Keys keys={keys} />}
      </label>
      {p.chosen && <input type="text" className="home-own" autoFocus aria-label={t("Your answer")} placeholder={t("Your answer, or a question back")} dir="auto" maxLength={200} required value={p.words} onChange={(e) => p.onWords(e.currentTarget.value)} />}
    </li>
  );
}

/** The page of what it is about. */
function Open(p: { about: string; primary?: boolean; label?: string }) {
  const { kind, id } = useKind(p.about);
  if (!kind) return null;
  return (
    <Link className={p.primary ? "button primary" : "button"} to={kind.to(id)}>
      {p.label ?? t("Open")}
    </Link>
  );
}

/** What the evidence of a change comes to, so that whoever reviews it knows how much there is to look at. */
function Evidence(p: { of: string }) {
  const [brief] = useBrief([p.of]);
  if (!brief) return null;
  return (
    <p className="home-evidence">
      <Shows brief={brief} />
    </p>
  );
}

/** What someone said to them is answered here. That settles it, and only it: what else is new in the channel stays so. */
function Answering(p: { need: Need }) {
  const { need } = p;
  const start = useStart();
  const inputOf = <O extends OpName>(op: O) => need.actions.find((a) => a.op === op)?.input as Ops[O]["input"];
  const read = inputOf("chat.mark_read");
  return (
    <Reply conversation={inputOf("chat.post").conversation} className="home-answer" actions="home-do" onSent={() => void start("chat.mark_read", read).catch(() => undefined)}>
      <Act op="chat.mark_read" input={read} />
      <Open about={need.about} />
    </Reply>
  );
}

/** What needs someone, with all it takes to settle it. */
function NeedOpen(p: { need: Item; at: number; all: Item[] }) {
  const { need, at, all } = p;
  const next = all[(at + 1) % all.length];
  const { kind, id } = useKind(need.about);
  return (
    <article className="home-open" aria-labelledby="home-open-title">
      <p className="home-line">
        <Link className="icon-button home-back" to="." aria-label={t("Back to the list")}>
          <ChevronLeft aria-hidden="true" />
        </Link>
        {kind && <span>{isDirect(need) ? t("Direct message") : kind.name}</span>}
        <Time at={need.since} />
        {need.urgent && (
          <StatusMark mark="warn" tone="bad">
            {t("Urgent")}
          </StatusMark>
        )}
        {need.due && (
          <Tag>
            <span>
              {t("Due")} <Day day={need.due} />
            </span>
          </Tag>
        )}
        {/* On a phone the list is not beside it. */}
        {next && next !== need && (
          <Link className="button quiet home-next" to={`?need=${encodeURIComponent(keyOf(next))}`} replace aria-label={t("Next. This is {n} of {all}.", { n: at + 1, all: all.length })}>
            {t("{n} of {all}", { n: at + 1, all: all.length })}
            <ChevronRight aria-hidden="true" />
          </Link>
        )}
      </p>
      <h2 id="home-open-title" dir="auto" tabIndex={-1}>
        {need.each ? <Asking of={need} each={need.each} /> : (need.title ?? id)}
      </h2>
      {need.each ? (
        <>
          <p>
            {need.alike?.workflow
              ? rich("{who} asks this for {n} different cases. Each gets an answer of its own.", { who: <Reference key="w" subject={need.alike.workflow} plain />, n: need.each.length })
              : t("Each gets an answer of its own.")}
          </p>
          <Each item={{ ...need, each: need.each }} />
        </>
      ) : (
        <NeedBody need={need} />
      )}
    </article>
  );
}
function NeedBody(p: { need: Need }) {
  const { need } = p;
  const { full } = usePrefs();
  const { kind, id } = useKind(need.about);
  const chooses = need.kind === "decision" && need.actions.length > 0;
  // A change is looked at before it is approved.
  const review = need.kind === "review";
  // Each of several is a link of its own above.
  const several = need.others !== undefined || need.actions.some((a) => ((a.input as { more?: string[] }).more ?? []).length > 0);
  return (
    <>
      <p>{fromServer(need.what)}</p>
      {!need.for && need.part_of && need.part_of.length > 0 && (
        <p className="home-of">
          {need.part_of.map((s) => (
            <Reference key={s} subject={s} plain />
          ))}
        </p>
      )}
      {review && <Evidence of={need.about} />}
      {need.others && (
        <ul className="plain">
          {[need.about, ...need.others].map((s) => (
            <li key={s}>
              <Reference subject={s} />
            </li>
          ))}
        </ul>
      )}
      {need.kind === "look" && <Preview subject={need.about} />}
      {/* Those who ask the same are listed below, each with what it is about. */}
      {need.for && <AskedFor of={need.same?.length ? { ...need.for, waits: [] } : need.for} />}
      {need.said && (
        <blockquote className="home-said">
          {need.said_by && <By of={{ ...need.said_by, run: null }} />}
          <Said text={need.said} />
        </blockquote>
      )}
      {/* What is agreed to is read before it is agreed to. */}
      {chooses && <InShort subject={need.about} />}
      {chooses ? (
        <Options need={need} />
      ) : need.kind === "conversation" && need.actions.some((a) => a.op === "chat.post") ? (
        <Answering need={need} />
      ) : (
        <div className="home-do">
          {/* The server says which operation it is, and has checked that it takes this. */}
          {!review &&
            need.actions.map((a: NeedAction, i) => (
              <Act key={`${a.op} ${a.label ?? ""}`} op={a.op as OpName} input={a.input as Ops[OpName]["input"]} primary={i === 0} {...(a.label ? { label: fromServer(a.label) } : {})} {...(a.then ? { asks: fromServer(a.then) } : {})} done={a.op === "pulls.revert" ? t("A new pull request takes it back, once it is merged.") : need.kind === "look" ? t("Settled. Whoever works on it is told.") : t("Done: {what}", { what: need.title ?? id })} leads={(out) => (a.op === "pulls.revert" ? { to: `/at/pull:${(out as Ops["pulls.revert"]["output"]).pull.id}` } : undefined)} />
            ))}
          {/* What has all it takes on this page needs no other. */}
          {(kind?.preview && !full) || several ? null : <Open about={need.about} {...(review ? { label: t("Review") } : kind?.preview ? { label: t("See each step") } : {})} primary={review || need.actions.length === 0} />}
        </div>
      )}
      {/* It is found a moment later, so it comes below what is pressed and moves none of it. */}
      {need.about.startsWith("decision:") && <Written question={need.about} />}
      <NeedMore need={need} brief={!chooses} />
    </>
  );
}

/** Who and what waits for it, and what it is about. Most answers need neither. */
function NeedMore(p: { need: Need; brief: boolean }) {
  const { need } = p;
  const { kind } = useKind(need.about);
  const { full } = usePrefs();
  const brief = p.brief && kind?.brief !== undefined;
  const [open, setOpen] = useState(full);
  const waits = (need.holds_up.length > 0 && !need.same) || need.work > 0;
  if (!waits && !brief && !kind?.preview) return null;
  return (
    <details className="folded" open={full} onToggle={(e) => setOpen(e.currentTarget.open)}>
      <summary>
        <h3>{t("More about this")}</h3>
      </summary>
      <div className="home-more">
        {kind?.preview && <div><Open about={need.about} label={t("See each step")} /></div>}
        {waits && (
          <dl className="home-holds">
            <dt>{t("Waiting for you")}</dt>
            <dd>
              {/* Those who ask the same are listed above. */}
              {!need.same && need.holds_up.map((m) => <Who key={m} id={m} />)}
              {need.work > 0 && <span>{(need.alike?.workflow ? plural(need.work, { one: "{n} piece of work waits for it", other: "{n} pieces of work wait for it" }) : plural(need.work, { one: "{n} ticket waits for it", other: "{n} tickets wait for it" }))}</span>}
            </dd>
          </dl>
        )}
        {brief && open && <InShort subject={need.about} />}
      </div>
    </details>
  );
}

type Group = { held: Held; needs: Item[] };
function useGroups(needs: Item[]): Group[] {
  const members = useMembers();
  const held = (n: Need): Held => {
    if (n.kind === "look" || n.kind === "failure") return "alarm";
    if (n.holds_up.some((m) => members.get(m)?.kind !== "agent")) return "people";
    // The customer waits to hear of it, although no member does.
    if (n.about.startsWith("customer:")) return "people";
    if (n.holds_up.length) return "agents";
    return n.work > 0 ? "work" : "nobody";
  };
  return (Object.keys(headings()) as Held[]).map((h) => ({ held: h, needs: needs.filter((n) => held(n) === h) })).filter((g) => g.needs.length > 0);
}

/**
 * The one that is open. It stays while others come and go above it, so nobody answers something
 * else than what they were reading. Once it is settled, the one that took its place opens.
 */
function useOpen(needs: Item[]): { need: Item | undefined; at: number; asked: boolean } {
  const [, setQuery] = useSearchParams();
  const asked = useBeside("need");
  const last = useRef<{ key: string; index: number; asked: string | null } | null>(null);
  const key = last.current?.asked === asked ? last.current.key : asked;
  let index = needs.findIndex((n) => keyOf(n) === key);
  if (index < 0) index = Math.min(last.current?.index ?? 0, needs.length - 1);
  const need = needs[index];
  if (need) last.current = { key: keyOf(need), index, asked };
  const there = asked !== null && needs.some((n) => keyOf(n) === asked);
  // A phone shows only what its address names, so that has to go on to the next one too.
  const settled = useRef(false);
  const next = settled.current && asked !== null && !there && need && !wide() ? keyOf(need) : undefined;
  settled.current = there || next !== undefined;
  useEffect(() => {
    if (next) setQuery({ need: next }, { replace: true });
  }, [next]);
  return { need, at: index, asked: there || next !== undefined };
}

function Needs(p: { groups: Group[]; more: number; open: Item | undefined }) {
  const all = headings();
  const box = useRef<HTMLDivElement>(null);
  const key = p.open && keyOf(p.open);
  const before = useRef(key);
  // What was settled took the focus with it. The next one gets it, so the keyboard goes on from there.
  useEffect(() => {
    if (before.current !== key && document.activeElement === document.body && wide()) box.current?.querySelector<HTMLElement>("[aria-current]")?.focus();
    before.current = key;
  }, [key]);
  const enter = () => document.querySelector<HTMLElement>(".home-open :is(input:checked, .each-one input, textarea, .home-do .button)")?.focus();
  return (
    <div ref={box} className="home-needs">
      {p.groups.map((g) => (
        <Section key={g.held} title={all[g.held]} {...(g.held === "nobody" && p.groups.length > 1 ? { folded: true, note: number(g.needs.length) } : {})}>
          <Rows label={all[g.held]}>
            {g.needs.map((n) => (
              <NeedRow key={keyOf(n)} need={n} twin={g.needs.some((o) => o !== n && o.title === n.title)} here={keyOf(n) === key} onAgain={enter} />
            ))}
          </Rows>
        </Section>
      ))}
      {p.more > 0 && <p className="muted">{plural(p.more, { one: "{n} more needs you after these.", other: "{n} more need you after these." })}</p>}
    </div>
  );
}

/** Leads to all reviews once there are more than a few, and says how many need a careful look. */
function MoreReviews() {
  const { by, all, known } = useSitting();
  if (!known) return null;
  return (
    <p className="home-reviews">
      <Link className="button" to="/pulls/review">
        {plural(all.length, { one: "Go through all {n} reviews", other: "Go through all {n} reviews" })}
      </Link>
      {by.careful.length > 0 && (
        <StatusMark mark="warn" tone="wait">
          {plural(by.careful.length, { one: "{n} needs a careful look", other: "{n} need a careful look" })}
        </StatusMark>
      )}
    </p>
  );
}

function Agent(p: { now: AgentNow }) {
  return (
    <li className="home-agent">
      <h3>
        <Who id={p.now.agent} />
      </h3>
      <Rows label={t("What it is doing")}>
        {p.now.work.map((w) => (
          <Line
            key={w.about}
            about={w.about}
            title={w.title}
            what={w.what}
            since={w.since}
            end={
              w.stuck && (
                <StatusMark mark="paused" tone="wait">
                  {t("Stuck")}
                </StatusMark>
              )
            }
            more={
              <>
                <WishMark subject={w.about} />
                {(w.waits_for ?? []).map((m) => (
                  <Who key={m} id={m} />
                ))}
              </>
            }
          />
        ))}
      </Rows>
    </li>
  );
}

/** Those at work, each with what it does. Of the others only how many there are, because nobody has to act on them. */
function Agents(p: { home: Screen }) {
  const working = p.home.agents.filter((a) => a.work.length > 0);
  // What waits for the reader is above already.
  const above = new Set(p.home.needs.flatMap((n) => [n.about, ...(n.same ?? []).map((s) => s.about)]));
  const shown = working.map((a) => ({ ...a, work: a.work.filter((w) => !above.has(w.about) && !(w.asked && above.has(w.asked))) })).filter((a) => a.work.length > 0);
  if (shown.length === 0 && p.home.agents.length + p.home.more_agents === working.length) return null;
  const stuck = shown.filter((a) => a.work.some((w) => w.stuck)).length;
  const others = p.home.agents.length - working.length + p.home.more_agents;
  // They come with those at work first, so what is not shown is idle unless all that is shown works.
  const idle = working.length < p.home.agents.length || p.home.more_agents === 0;
  return (
    <Section title={t("Your agents")} folded note={stuck > 0 ? plural(stuck, { one: "{n} is stuck", other: "{n} are stuck" }) : plural(working.length, { one: "{n} at work", other: "{n} at work" })}>
      {shown.length > 0 && (
        <ul className="home-agents">
          {shown.map((a) => (
            <Agent key={a.agent} now={a} />
          ))}
        </ul>
      )}
      {others > 0 && (
        <p className="muted">
          {idle ? plural(others, { one: "{n} agent has no open work on record.", other: "{n} agents have no open work on record." }) : plural(others, { one: "There is {n} more.", other: "There are {n} more." })}{" "}
          <Link to="/agents/all">{t("See all agents")}</Link>
        </p>
      )}
    </Section>
  );
}

const whys = (): Record<LandedWhy, string> => ({ yours: t("Your work"), your_agent: t("Your agent's work"), followed: t("You follow it") });
function Landed(p: { home: Screen }) {
  const why = whys();
  return (
    <Section title={t("Merged since your last visit")} folded note={p.home.more_landed ? t("more than {n}", { n: p.home.landed.length }) : number(p.home.landed.length)}>
      <Rows label={t("Merged since your last visit")}>
        {p.home.landed.map((l: LandedThing) => (
          <Line key={l.about} about={l.about} title={l.title} what={why[l.why]} since={l.at} more={l.why !== "yours" && <Who id={l.by} />} />
        ))}
      </Rows>
      {p.home.more_landed && (
        <p className="muted">
          {t("There may be more.")} <Link to="/activity">{t("See everything that happened")}</Link>
        </p>
      )}
    </Section>
  );
}

/** Says that someone is looking, for as long as they do. What landed is counted from the last time. */
function useVisit() {
  const start = useStart();
  useEffect(() => {
    // Without this it only takes longer until something is not new any more.
    const look = () => document.visibilityState === "visible" && void start("home.look", {}).catch(() => undefined);
    look();
    const timer = setInterval(look, 10 * 60_000);
    document.addEventListener("visibilitychange", look);
    return () => {
      clearInterval(timer);
      document.removeEventListener("visibilitychange", look);
    };
    // Once for each time this is opened.
  }, []);
}

export function Home() {
  return (
    <Routes>
      <Route index element={<Now />} />
      <Route path="away" element={<Away />} />
    </Routes>
  );
}

function Now() {
  const read = useRead("home.show", {});
  useVisit();
  const teams = useAll("access.teams", {});
  // Nothing was set up yet.
  // Not if someone has gone elsewhere meanwhile, and this is only still shown until that page is here.
  if (teams.data?.items.length === 0 && location.pathname.endsWith("/home")) return <Navigate to="/start" replace />;
  return (
    <Page
      title={t("Now")}
      wide
      more={
        <>
          <Link className="button quiet" to="away">
            {t("Since you were away")}
          </Link>
          <Link className="button quiet" to="/inbox">
            {t("Inbox")}
            <InboxBadge />
          </Link>
        </>
      }
    >
      <Loaded read={read}>{(home) => <Shown home={home} />}</Loaded>
    </Page>
  );
}

function Shown(p: { home: Screen }) {
  const { home } = p;
  const name = useRead("access.organization", {}).data?.name;
  const wanted = useBeside("need");
  // Many reviews have a page of their own, which says how careful a look each needs.
  const beyond = home.needs.filter((n) => n.kind === "review").slice(REVIEWS);
  const groups = useGroups(gather(beyond.length > 1 ? home.needs.filter((n) => keyOf(n) === wanted || !beyond.includes(n)) : home.needs));
  const all = groups.flatMap((g) => g.needs);
  // Theirs, for as long as they are new.
  const first = home.first_visit ? home.teams[0] : undefined;
  const { need, at, asked } = useOpen(all);
  const shown = asked && need ? keyOf(need) : undefined;
  const list = useRef(0);
  // On a phone one takes the place of the other. Each question starts at its top, and the list is where it was.
  const before = useRef(shown);
  useLayoutEffect(() => {
    if (before.current === shown || wide()) return;
    before.current = shown;
    scrollTo(0, shown ? 0 : list.current);
    if (shown) document.getElementById("home-open-title")?.focus({ preventScroll: true });
  }, [shown]);
  return (
    <div className="home" data-open={asked} data-calm={!need}>
      <div className="home-list" onClickCapture={() => (list.current = scrollY)}>
        {!home.first_visit && <CaughtUp since={home.last_visit} />}
        <Needs groups={groups} more={home.more} open={need} />
        {beyond.length > 1 && <MoreReviews />}
        {home.landed.length > 0 && <Landed home={home} />}
        {home.agents.length > 0 && <Agents home={home} />}
      </div>
      {need ? (
        <NeedOpen key={keyOf(need)} need={need} at={at} all={all} />
      ) : (
        <div className="home-nothing">
          <Notice title={home.first_visit ? t("Welcome to {name}", { name: name ?? org() }) : t("Nobody waits for you")}>
            {home.first_visit && home.teams.length === 0 && <p>{t("You are in no team yet. Whoever invited you can put you in one.")}</p>}
            {home.first_visit && home.teams.slice(0, 2).map((x) => <Welcome key={x} team={x} />)}
            <p>{t("Decisions, reviews and tickets that need you appear here, whoever is held up first.")}</p>
            {first && <p>{t("To get something done, write it down as a ticket, and give it to a person or an agent.")}</p>}
            <div className="actions">
              {first && <NewTicket team={first} asks primary />}
              <Link className="button" to={first ? `/members/t/${first}` : "/agents"}>
                {t("See what agents do")}
              </Link>
              <Link className="button" to="/plans">
                {t("See the goals")}
              </Link>
              {!first && (
                <Link className="button" to="/tickets">
                  {t("Find a ticket")}
                </Link>
              )}
            </div>
          </Notice>
          {home.teams.slice(0, 2).map((x) => (
            <FreeToTake key={x} team={x} named />
          ))}
        </div>
      )}
    </div>
  );
}
