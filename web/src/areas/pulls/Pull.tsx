// The page of one pull request. What shows that it is right comes first, and its code later.
import { CircleDashed, CircleX, MessageSquare, Pencil, RefreshCw } from "lucide-react";
import { type ReactNode, useRef } from "react";
import { Link, Navigate, useLocation, useParams } from "react-router";
import { plainly, useRead } from "../../api/client";
import type { OpName, Ops, PullRequest } from "../../api/ops.gen";
import { list, plural, rich, t } from "../../text";
import { CorrectionsAbout } from "../agents/Corrections";
import { SpotCheck } from "../agents/SpotChecks";
import { By, Act, Facts, FormButton, Loaded, Notice, ObjectPage, Reference, RewordedTicket, Section, Side, StatusMark, Tabs, Tag, TextField, Time, Who, holdsUp, useAreas, usePrefs } from "../../ui";
import { FailingTests } from "../evidence/Failing";
import { BeforeApproving } from "../evidence/View";
import { Moderate, Order } from "../moderation/parts";
import { Changes, rangeOf } from "./Changes";
import { Overlapping } from "../tickets/Overlaps";
import { Conversation, Intent, Rest, usePeople } from "./Conversation";
import { History } from "./History";
import { LeftOver } from "./LeftOver";
import { HandOver } from "./Requests";
import { AskReview, Reviewers } from "./Reviewers";
import { FailedUnasked, Runs, WhyFailed } from "./Runs";
import { BuiltOn, FailsSince, Revert, StaysWithout } from "./Since";
import { NotSent, useKeptComments } from "./Unsent";
import { SayUnsure, Settle } from "./Unsure";
import { WhyMerged } from "./WhyMerged";
import { Careful, hasSeenCode } from "./Sitting";
import { NextReview, OwnReview, judged } from "./Yours";
import { PullMark, Verdictline, home, isFinished, isMember, needMark, tabOf, useBriefs, waitsOn } from "./state";
import type { Detail } from "./types";

export const crumbs = [{ name: t("Pull requests"), to: "/pulls" }];

const writes = (d: Detail): boolean => d.access === "write" || d.access === "manage";

/** The rule that asks for something, if a person set one (FAC-28). */
function behindOf(d: Detail, n: Detail["needed"][number]) {
  const id = n.what === "flagged" ? "flag_policy:org" : `branch_rule:${n.rule ?? ""}`;
  return d.behind.find((b) => b.rule === id);
}

function Why(p: { of: Detail["behind"][number] | undefined }) {
  if (!p.of) return null;
  return (
    <p className="muted">
      {p.of.reason && <>{rich("Why: {reason}", { reason: <bdi>{p.of.reason}</bdi> })} </>}
      <Link to={`/agents/rule/${encodeURIComponent(p.of.rule)}`}>{t("Open the rule")}</Link>
    </p>
  );
}

/** What something that is needed is about: another object, a part of this page, or a file or check. */
function About(p: { it: string; pull: number }) {
  if (/^(pull|ticket):/.test(p.it)) return <Reference subject={p.it} />;
  if (p.it.startsWith("review-")) return <Link to={tabOf(p.pull, "conversation", `#${p.it}`)}>{t("What they wrote")}</Link>;
  if (p.it.startsWith("assumption-")) return <Link to={`${home(p.pull)}#${p.it}`}>{t("Read the correction")}</Link>;
  return <span className="mono">{p.it}</span>;
}

/** Everything that is still needed, whose move it is, and what settles it (PR-4). Each is one line, and opens to say why. */
export function Needs(p: { detail: Detail; me: string | undefined }) {
  const { needed, pull, needs_queue } = p.detail;
  if (isFinished(pull) || needed.length === 0) return null;
  return (
    <section className="needed-first">
      <h2>{t("Before it can merge")}</h2>
      <ul className="needs" id="needed">
        {needed.map((n, i) => (
          <Need key={`${n.what}:${i}`} detail={p.detail} need={n} me={p.me} />
        ))}
      </ul>
      {needs_queue && needed.some((n) => n.what !== "left_queue") && <p className="muted small">{t("Then it goes through the merge queue.")}</p>}
    </section>
  );
}
function Need(p: { detail: Detail; need: Detail["needed"][number]; me: string | undefined }) {
  const { need: n } = p;
  const { pull } = p.detail;
  const { full } = usePrefs();
  return (
    <li>
      <details open={full}>
        <summary>
          <StatusMark {...needMark(n)}>{plainly(n.text)}</StatusMark>
        </summary>
        {n.what === "check_failed" && n.about && <WhyFailed pull={pull.id} checks={n.about} />}
        {n.what !== "check_failed" && n.about && n.about.length > 0 && (
          <ul className="about">
            {n.about.slice(0, 5).map((x) => (
              <li key={x}><About it={x} pull={pull.id} /></li>
            ))}
            {n.about.length > 5 && <li className="muted">{t("and {n} more", { n: n.about.length - 5 })}</li>}
          </ul>
        )}
        <Why of={behindOf(p.detail, n)} />
        {n.what === "check_failed" && <FailingTests on={`pull:${pull.id}`} repo={pull.repo} />}
        <p className="muted">
          {n.who && n.who.length > 0
            ? rich("Waits on {who}", { who: n.who.slice(0, 3).map((w, k) => ("member" in w ? <Who key={k} id={w.member} /> : <Reference key={k} subject={`team:${w.team}`} />)) })
            : waitsOn[n.waits]}
        </p>
        <div className="actions">
          {n.what === "conflicts" && <HandOver pull={pull.id} about="conflicts" />}
          {n.what === "check_failed" && n.about?.map((check) => <HandOver key={check} pull={pull.id} about={{ check }} />)}
          {n.what === "evidence" && n.rule && <HandOver pull={pull.id} about={{ evidence: n.rule }} />}
        </div>
      </details>
      <div className="actions">
        {n.what === "conflicts" && <Link className="button" to={tabOf(pull.id, "conflicts")}>{t("Settle conflicts")}</Link>}
        {/* What a reviewer does is at the top of the page. While nobody was asked, that is the next step. */}
        {n.what === "approvals" && pull.reviewers.length === 0 && (writes(p.detail) || pull.author.member === p.me) && <AskReview detail={p.detail} me={p.me} />}
        {/* Nobody accepts it without having seen it: the button is beside the check itself. */}
        {n.resolve?.op === "evidence.accept_warning" && <Link to={`${home(pull.id)}#weaker`}>{t("See what was weakened")}</Link>}
        {n.resolve && n.resolve.op !== "evidence.accept_warning" && !["pulls.approve", "pulls.ask_review"].includes(n.resolve.op) && <Act op={n.resolve.op as OpName} input={n.resolve.input as Ops[OpName]["input"]} />}
      </div>
    </li>
  );
}

/** What someone who opens it does next, if anything: only that is a button at the top. `reading` is on its code. */
function leads(d: Detail, me: string | undefined, reading: boolean): "review" | "merge" | undefined {
  if (d.pull.state !== "open") return undefined;
  // Nobody judges their own.
  const judges = me !== undefined && d.pull.author.member !== me;
  const said = judged(d, me);
  // Whoever was asked for a review came for that, also where no rule asks for one.
  const asked = d.pull.reviewers.some((r) => isMember(r.who) && r.who.member === me);
  if (d.needed.length === 0 && writes(d) && !((reading || asked) && judges && !said)) return "merge";
  // Whoever judged it as it is now has nothing left to do here. To say something else is under More.
  return judges && !said ? "review" : undefined;
}

/** Said to whoever is about to approve a change whose code they did not open. Only documents and tests need no such word. */
function CodeUnread(p: { pull: PullRequest }) {
  const { pull } = p;
  const last = useRead("pulls.versions", { pull: pull.id }).data?.versions.find((v) => v.number === pull.versions);
  if (hasSeenCode(pull.id, pull.head) || !last?.weight || last.weight.risk === "low") return null;
  return (
    <div className="code-unread">
      <StatusMark mark="warn" tone="wait">
        {t("You have not opened its code.")}
      </StatusMark>
      <Careful of={{ pull, weight: last.weight }} />
      <Link className="small" to={tabOf(pull.id, "code")}>
        {last.size ? plural(last.size.files, { one: "Read its {n} file", other: "Read its {n} files" }) : t("Read the code")}
      </Link>
    </div>
  );
}

function Review(p: { detail: Detail; me: string | undefined }) {
  const { pull } = p.detail;
  const ready = p.detail.needed.length === 0;
  const kept = useKeptComments(pull.id).length;
  const along = kept > 0 && <p>{plural(kept, { one: "Your {n} comment on lines goes with it.", other: "Your {n} comments on lines go with it." })}</p>;
  const input = (form: FormData) => ({ pull: pull.id, head: pull.head, text: String(form.get("text")), with_kept: true });
  const seen = plural(pull.versions, { one: "This is about version {n}, the only one so far.", other: "This is about version {n}, the latest one." });
  return (
    <>
      <FormButton op="pulls.request_changes" input={input}>
        <p className="muted">{seen}</p>
        {along}
        <TextField name="text" label={t("What has to change")} required={kept === 0} autoFocus rows={5} />
      </FormButton>
      <FormButton op="pulls.approve" primary={!ready} input={input}>
        <BeforeApproving subject={`pull:${pull.id}`} />
        <CodeUnread pull={pull} />
        <p className="muted">{seen}</p>
        {along}
        {p.detail.access === "read" && <p>{t("It does not count toward the rules, because you cannot write in this repository. Others see it all the same.")}</p>}
        <TextField name="text" label={t("Anything to say with it")} autoFocus rows={3} />
      </FormButton>
    </>
  );
}

function MergeNow(p: { detail: Detail }) {
  const { detail: d } = p;
  const x = d.pull;
  const [brief] = useBriefs([x]);
  const { failing } = d;
  const primary = brief !== undefined && holdsUp(brief) && failing.length === 0;
  const after = t("Its commits go into the branch at once, and the tickets it finishes are done. To take it back later, press Revert on this pull request.");
  return d.needs_queue ? (
    <Act op="queue.add" input={{ pull: x.id, head: x.head }} primary={primary} />
  ) : (
    <Act
      op="pulls.merge"
      input={{ pull: x.id, head: x.head }}
      ahead={failing.length > 0 ? `${plural(failing.length, { one: "The check {checks} failed. No rule asks for it, so nothing stops this.", other: "These checks failed: {checks}. No rule asks for them, so nothing stops this." }, { checks: list(failing) })} ${after}` : after}
      primary={primary}
    />
  );
}

function Actions(p: { detail: Detail; me: string | undefined; reading: boolean }) {
  const { detail: d, me } = p;
  const x = d.pull;
  const mine = x.author.member === me || writes(d);
  // Whoever was here while it still waited goes on to the next once it merged.
  const here = useRef(false);
  if (!isFinished(x)) here.current = true;
  if (x.state === "merged")
    return (
      <>
        {here.current && <NextReview after={x.id} primary />}
        {writes(d) && d.reverted_by.length === 0 && <Revert pull={x.id} />}
      </>
    );
  if (x.state === "closed") return mine ? <Act op="pulls.reopen" input={{ pull: x.id }} /> : null;
  if (x.state === "draft") return mine ? <Act op="pulls.ready" input={{ pull: x.id }} primary /> : null;
  const next = leads(d, me, p.reading);
  if (next === "review") return <Review detail={d} me={me} />;
  return (
    <>
      {me && judged(d, me) && <NextReview after={x.id} primary={next === undefined} />}
      {next === "merge" && <MergeNow detail={d} />}
    </>
  );
}

function MoreActions(p: { detail: Detail; me: string | undefined; reading: boolean }) {
  const { detail: d } = p;
  const x = d.pull;
  const mine = x.author.member === p.me || writes(d);
  const open = !isFinished(x);
  const waivable = d.needed.some((n) => n.what === "approvals" || n.what === "evidence");
  const next = leads(d, p.me, p.reading);
  const auto = (on: boolean) => ({ op: "pulls.auto_merge" as const, input: { pull: x.id, on } });
  return (
    <>
      {x.state === "open" && x.author.member !== p.me && next !== "review" && <Review detail={d} me={p.me} />}
      {next === "review" && d.needed.length === 0 && writes(d) && <MergeNow detail={d} />}
      {x.state === "open" && writes(d) && (x.auto ? <Act {...auto(false)} label={t("Do not merge by itself")} /> : d.needed.length > 0 && <Act {...auto(true)} done={t("It merges once nothing is missing")} undo={() => auto(false)} />)}
      {mine && <EditPull detail={d} />}
      {open && (
        <FormButton op="pulls.remark" icon={<MessageSquare aria-hidden="true" />} input={(form) => ({ pull: x.id, head: x.head, text: String(form.get("text")), with_kept: true })}>
          <TextField name="text" label={t("What you think of it")} required autoFocus rows={5} />
        </FormButton>
      )}
      {mine && open && <SayUnsure pull={x.id} />}
      {open && <HandOver pull={x.id} about="everything" />}
      {mine && open && <Act op="pulls.catch_up" icon={RefreshCw} input={{ pull: x.id }} />}
      {mine && x.state !== "draft" && open && <Act op="pulls.unready" icon={CircleDashed} input={{ pull: x.id }} />}
      {writes(d) && x.state === "open" && waivable && !d.needs_queue && (
        <FormButton op="pulls.merge" label={t("Merge without waiting")} input={(form) => ({ pull: x.id, head: x.head, bypass: String(form.get("reason")) })}>
          <p className="muted">{t("Only those whom the rules of the branch name can do this. Checks cannot be skipped. Your name and the reason stay on the pull request.")}</p>
          <TextField name="reason" label={t("Why it cannot wait")} required autoFocus rows={3} />
        </FormButton>
      )}
      {mine && open && <Act op="pulls.close" icon={CircleX} input={{ pull: x.id }} done={t("Closed")} undo={() => ({ op: "pulls.reopen", input: { pull: x.id } })} />}
      <Moderate on={`pull:${x.id}`} by={x.author.member} mine={x.author.member === p.me} hidden={x.hidden} />
    </>
  );
}

function EditPull(p: { detail: Detail }) {
  const { pull: x } = p.detail;
  const words = (form: FormData, name: string) => String(form.get(name)).split(/[\s,#]+/).filter(Boolean);
  return (
    <FormButton
      op="pulls.edit"
      icon={<Pencil aria-hidden="true" />}
      submit={t("Save")}
      editing={`pull:${x.id}`}
      input={(form) => ({
        pull: x.id,
        title: String(form.get("title")),
        description: String(form.get("description")),
        ...(isFinished(x) ? {} : { into: String(form.get("into")), closes: words(form, "closes"), after: words(form, "after").map(Number) }),
      })}
    >
      <TextField name="title" label={t("Title")} required autoFocus defaultValue={x.title} maxLength={300} />
      <TextField name="description" label={t("What was asked, and what this changes")} rows={8} defaultValue={x.description} />
      {!isFinished(x) && (
        <>
          <TextField name="into" label={t("Goes into")} required mono defaultValue={x.into} />
          <TextField name="closes" label={t("Tickets it finishes")} mono defaultValue={x.closes.join(" ")} />
          <TextField name="after" label={t("Pull requests that have to merge first")} hint={t("Their numbers.")} mono defaultValue={x.after.join(" ")} />
        </>
      )}
    </FormButton>
  );
}

/** Pull requests that build on each other, in the order in which they have to merge (PR-12). */
export function Stack(p: { pull: PullRequest }) {
  const layers = useRead("pulls.stack", { pull: p.pull.id }).data?.layers ?? [];
  if (layers.length < 2) return null;
  return (
    <Side title={t("Stack")}>
      <p className="muted">{t("They build on each other. The lowest merges first, and each shows only its own change.")}</p>
      <ol className="stack" reversed>
        {[...layers].reverse().map((l) => (
          <li key={l.pull} aria-current={l.pull === p.pull.id ? "true" : undefined}>
            <Link to={home(l.pull)} dir="auto">
              {l.title}
            </Link>
            <PullMark pull={l} />
            {l.conflicts.length > 0 ? (
              <StatusMark mark="failed" tone="bad">
                {t("Does not go together with what is below")}
              </StatusMark>
            ) : (
              l.behind && (
                <StatusMark mark="paused" tone="wait">
                  {t("Lacks something new from below")}
                </StatusMark>
              )
            )}
          </li>
        ))}
      </ol>
      <p className="mono muted small">{layers[0]?.into}</p>
    </Side>
  );
}

function Details(p: { detail: Detail }) {
  const { pull: x, method, hidden_links, reverted_by } = p.detail;
  const how = { merge: t("With a merge commit"), squash: t("As one commit"), rebase: t("Commit by commit") };
  return (
    <Side title={t("Details")}>
      <Facts
        facts={[
          [t("Goes into"), <span key="into" className="mono">{x.into}</span>],
          [t("From"), <span key="from" className="mono">{x.from.branch}</span>],
          ...(isFinished(x) ? [] : [[t("Merges"), how[method]] as [string, ReactNode]]),
          ...(x.asked_by ? [[t("Asked for by"), <Who key="asked" id={x.asked_by} />] as [string, ReactNode]] : []),
          ...x.closes.map((c): [string, ReactNode] => [t("Closes"), <Reference key={c} subject={`ticket:${c}`} />]),
          ...x.after.map((a): [string, ReactNode] => [t("Merges after"), <Reference key={a} subject={`pull:${a}`} />]),
          ...(x.reverts ? [[t("Takes back"), <Reference key="reverts" subject={`pull:${x.reverts}`} />] as [string, ReactNode]] : []),
          ...reverted_by.map((r): [string, ReactNode] => [p.detail.taken_back ? t("Taken back by") : t("To be taken back by"), <Reference key={r} subject={`pull:${r}`} />]),
          [t("Opened"), <Time key="at" at={x.created_at} />],
        ]}
      />
      {hidden_links > 0 && <p className="muted">{plural(hidden_links, { one: "It is linked to one more thing that you cannot see.", other: "It is linked to {n} more things that you cannot see." })}</p>}
    </Side>
  );
}

/** What is not as usual and has to be seen before anything else. */
function Warnings(p: { detail: Detail }) {
  const { pull: x, untrusted } = p.detail;
  const back = x.state === "merged" && p.detail.reverted_by.length > 0;
  return (
    <>
      {untrusted && !isFinished(x) && (
        <Notice title={t("These commits come from outside")}>
          <p>
            {x.content.untrusted === "run"
              ? t("A run that had read something from outside made them. Checks run without secrets until a person has read exactly these commits and accepts them.")
              : t("Someone who cannot write here made them. Checks run without secrets until a person has read exactly these commits and accepts them.")}
          </p>
          {writes(p.detail) && <Act op="pulls.accept_content" input={{ pull: x.id, head: x.head }} />}
        </Notice>
      )}
      {back && (
        <Notice title={p.detail.taken_back ? t("This was taken back") : t("This is about to be taken back")}>
          <p>
            {p.detail.reverted_by.map((r) => (
              <Reference key={r} subject={`pull:${r}`} />
            ))}
          </p>
        </Notice>
      )}
    </>
  );
}

/** Without anything recorded, the page says so and does not look as if all were well (EV-1). */
function NoEvidence(p: { intent: ReactNode; people: ReactNode; rest: ReactNode }) {
  return (
    <>
      <Section title={t("What it is for")}>{p.intent}</Section>
      <Section title={t("Evidence")}>
        <Notice title={t("Nothing shows yet that this works")}>
          <p>{t("Nobody has recorded what this change claims, or what supports it. Ask its author, or read the code.")}</p>
        </Notice>
      </Section>
      {p.people && <Section title={t("From people")}>{p.people}</Section>}
      {p.rest}
    </>
  );
}
function First(p: { detail: Detail }) {
  const Shown = useAreas().find((a) => a.change)?.change ?? NoEvidence;
  const people = usePeople(p.detail);
  const ended = useRead("pulls.checks", { pull: p.detail.pull.id }).data?.checks.filter((c) => c.state !== "waiting").length ?? 0;
  const open = isFinished(p.detail.pull) || p.detail.access === "read" ? [] : p.detail.unaddressed;
  return (
    <Shown
      author={p.detail.pull.author.member}
      open={new Map(open.flatMap((u) => (u.claim ? [[u.claim, <Settle key="settle" detail={p.detail} what={{ about: { ticket: u.ticket, criterion: u.criterion } }} text={u.text} />] as const] : [])))}
      subject={`pull:${p.detail.pull.id}`}
      intent={<Intent detail={p.detail} />}
      people={people}
      ended={ended}
      {...(p.detail.pull.reverts == null ? {} : { without: t("This takes an earlier change back, line for line, and makes no other claims.") })}
      rest={
        <>
          <Overlapping about={`pull:${p.detail.pull.id}`} only="settled" />
          <Rest detail={p.detail} />
        </>
      }
    />
  );
}

export function OnePull() {
  const params = useParams();
  const id = Number(params.view);
  const tab = params.tab ?? "evidence";
  const read = useRead("pulls.get", { pull: id }, Number.isInteger(id));
  const me = useRead("access.me", {}).data?.id;
  const { full: everything } = usePrefs();
  const { hash } = useLocation();
  const part = decodeURIComponent(hash.slice(1));
  // The permanent address of a part names the pull request, and not the tab that shows it.
  if (!params.tab && rangeOf(part)) return <Navigate to={tabOf(id, "code", hash)} replace />;
  if (!params.tab && /^(review|comment)-/.test(part)) return <Navigate to={tabOf(id, "conversation", hash)} replace />;
  if (!Number.isInteger(id)) return <Notice title={t("Not here")}>{t("Pull requests have numbers, such as 12.")}</Notice>;
  return (
    <Loaded read={read}>
      {(d) => {
        const x = d.pull;
        const tabs = [
          { key: "evidence", to: home(id), name: t("Evidence") },
          { key: "conversation", to: tabOf(id, "conversation"), name: t("Conversation") },
          { key: "code", to: tabOf(id, "code"), name: t("Code") },
          { key: "runs", to: tabOf(id, "runs"), name: t("Runs"), rare: true },
          { key: "history", to: tabOf(id, "history"), name: t("History"), rare: true },
        ];
        const body = () => {
          switch (tab) {
            case "code":
              return <Changes detail={d} me={me} />;
            case "conversation":
              return <Conversation detail={d} />;
            case "runs":
              return <Runs detail={d} />;
            case "history":
              return <History detail={d} />;
            default:
              return <First detail={d} />;
          }
        };
        return (
          <ObjectPage
            subject={`pull:${id}`}
            title={x.title}
            crumbs={crumbs}
            sticky
            quiet
            id={`#${id}`}
            wide={tab === "code"}
            {...(d.left_over ? { wished: false } : {})}
            status={<PullMark pull={x} />}
            facts={
              <>
                <By of={x.author} />
                {x.auto && !isFinished(x) && <Tag tone="active">{t("Merges when ready")}</Tag>}
                {isFinished(x) ? (
                  x.closed_at && <Time at={x.closed_at} />
                ) : (
                  // What is missing stands in full on the first tab, so there it is only said again once that is out of view.
                  <span className={tab === "evidence" && d.needed.length + d.failing.length > 0 ? "once-gone" : undefined}>
                    <Verdictline detail={d} />
                  </span>
                )}
              </>
            }
            actions={<Actions detail={d} me={me} reading={tab === "code"} />}
            more={<MoreActions detail={d} me={me} reading={tab === "code"} />}
            needs={
              (tab === "evidence" || (everything && tab !== "code")) && (
                <>
                  <LeftOver detail={d} />
                  {d.reworded?.tickets.map((x) => <RewordedTicket key={x} ticket={x} />)}
                  {d.reworded?.unseen && (
                    <StatusMark mark="warn" tone="wait">
                      {t("An agent changed what a person had asked for in a ticket that you cannot see")}
                    </StatusMark>
                  )}
                  <Needs detail={d} me={me} />
                  <FailedUnasked detail={d} />
                  <FailsSince detail={d} />
                </>
              )
            }
            tabs={<Tabs label={t("Parts of the pull request")} at={tabs.find((k) => k.key === tab)?.to ?? ""} tabs={tabs} />}
            side={
              <>
                <Reviewers detail={d} me={me} />
                <Stack pull={x} />
                <Details detail={d} />
                <CorrectionsAbout about={`pull:${id}`} agent={x.author.member} />
              </>
            }
          >
            <Order on={`pull:${d.pull.id}`} by={d.pull.author.member} mine={d.pull.author.member === me} hidden={d.pull.hidden} />
            <OwnReview detail={d} me={me} />
            <NotSent pull={x} />
            {tab !== "code" && <Warnings detail={d} />}
            {tab === "evidence" && !isFinished(x) && <Overlapping about={`pull:${id}`} only="open" />}
            {x.state === "merged" && tab === "evidence" && <SpotCheck subject={`pull:${id}`} />}
            {(tab === "evidence" || tab === "conversation") && <WhyMerged detail={d} />}
            {tab === "evidence" && x.state === "merged" && <BuiltOn pull={id} />}
            {tab === "evidence" && x.reverts != null && <StaysWithout reverts={x.reverts} />}
            {body()}
          </ObjectPage>
        );
      }}
    </Loaded>
  );
}
