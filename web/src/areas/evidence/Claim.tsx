import { ChevronRight, FlaskConical, MessageSquareWarning, PenLine, Play, Scale, ShieldCheck, Signature, Trash2, Undo2 } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { Link, useLocation } from "react-router";
import type { Author, ChangeTest, ClaimSource, ClaimSupport, JudgedClaim, OtherEvidence } from "../../api/ops.gen";
import { plural, rich, t } from "../../text";
import { Act, Anchored, By, CheckField, Dialog, Form, Menu, Picker, Reference, SelectField, StatusMark, Tag, TextField, Time, type Choice, useMembers, usePrefs, Who } from "../../ui";
import { Bounds, Carried, Failure, ResultLine, Statement, checkNames } from "./Result";
import { Headline } from "./strength";
import { nearest, spoken } from "./Tests";
import { levels, named, strengths, whyNot } from "./words";

/** Who a claim comes from, which decides who can take it away (EV-3). */
export function From(p: { from: ClaimSource; by?: Author | null | undefined }) {
  const f = p.from;
  if ("ticket" in f)
    return (
      <span>
        {t("Asked for by")} <Reference subject={`ticket:${f.ticket.ticket}`} plain />
      </span>
    );
  const by = p.by && <By of={p.by} />;
  if ("repository" in f) return <span>{t("Always holds in this repository")}</span>;
  return <span className="from">{"author" in f ? rich("Claimed by {who}", { who: by || t("the author") }) : rich("Added in review by {who}", { who: by || t("a reviewer") })}</span>;
}

type About = { on: string; repo: string; /** Who is to show what is missing. */ author?: string | undefined; of: JudgedClaim; checks: Pick<OtherEvidence, "check">[] };

/** What the check says about the code from before the change, or the way to find out. */
function Before(p: { on: string; s: ClaimSupport; trying: boolean }) {
  const { without, counts, result: r } = p.s;
  if (without === "passes")
    return (
      <StatusMark mark="warn" tone="wait">
        {t("It passes without the change too, so it does not show that the change did anything")}
      </StatusMark>
    );
  if (without === "fails")
    return (
      <StatusMark mark="done" tone="good">
        {t("It fails without the change")}
      </StatusMark>
    );
  if (without) return <span className="muted">{t("It cannot run without the change")}</span>;
  if (!p.on.startsWith("pull:") || !counts || !r || !("run" in r.source) || !["test", "property_test", "model_based_test", "simulation"].includes(r.kind)) return null;
  if (p.trying)
    return (
      <StatusMark mark="half" tone="active">
        {t("Being tried without the change")}
      </StatusMark>
    );
  return <Act op="evidence.try_without" input={{ on: p.on }} icon={FlaskConical} />;
}

/** One check that is linked to the claim: what it states, how it reads in plain words, and its result. */
function Supporting(p: About & { s: ClaimSupport }) {
  const { s } = p;
  const { claim } = p.of;
  const { tool, name } = named(s.link.check);
  const r = s.result;
  const agreed = s.state === "accepted";
  return (
    <div className="support" data-counts={s.counts}>
      <div className="support-head">
        {r ? (
          <Link className="mono support-name" to={`/evidence/e/${r.id}`}>
            {name}
          </Link>
        ) : (
          <span className="mono support-name">{name}</span>
        )}
        {r ? (
          <ResultLine of={r} strength={r.ended === "passed" && r.strength !== p.of.standing.strength} />
        ) : (
          <div className="result-line">
            <StatusMark mark="empty">{t("No result yet")}</StatusMark>
            <span>{tool}</span>
          </div>
        )}
      </div>
      <Before on={p.on} s={s} trying={Boolean(p.of.trying)} />
      {s.why_not && s.why_not !== "failed" && <p className="why-not">{whyNot[s.why_not]}</p>}
      {r && r.ended === "undecided" && r.why && <p className="why-not mono">{r.why}</p>}
      <div className="said-and-meant">
        <div className="reading">
          <span className="small muted">{t("In plain words")}</span>
          <p dir="auto">{s.link.reading}</p>
          <div className="evidence-match small">
            {agreed && s.link.accepted ? (
              <>
                <StatusMark mark="done" tone="good">
                  {s.carried ? t("Fit confirmed in an earlier change") : t("Fit confirmed")}
                </StatusMark>
                <By of={s.link.accepted.by} />
                <Act op="evidence.take_back_match" compact icon={Undo2} input={{ repo: p.repo, claim: claim.id, check: s.link.check }} />
              </>
            ) : (
              <>
                {s.state === "reset" && (
                  <StatusMark mark="warn" tone="wait">
                    {t("Changed since the fit was confirmed")}
                  </StatusMark>
                )}
                {/* The line above already names whoever made the claim. */}
                {!("author" in claim.from && claim.by?.member === s.link.by.member) && <span className="from">{rich("Linked by {who}", { who: <By of={s.link.by} /> })}</span>}
                {/* A comparison does not say who made it, so nobody can be known to be independent of it. */}
                {r && !p.on.startsWith("compare:") && (
                  <Act
                    op="evidence.accept_match"
                    icon={Signature}
                    input={{ on: p.on, claim: claim.id, check: s.link.check, ...(r.says?.text ? { statement: r.says.text } : {}) }}
                    undo={() => ({ op: "evidence.take_back_match", input: { repo: p.repo, claim: claim.id, check: s.link.check } })}
                  />
                )}
              </>
            )}
          </div>
        </div>
        {r && <Statement of={r} />}
      </div>
      {s.model && (
        <p className="small">
          <Tag>{t("About a model")}</Tag> {s.tied ? t("Tied to the code by {checks}, which ran both.", { checks: checkNames(s.link.tied_by ?? []) }) : t("Nothing that ran ties this model to the code.")}
        </p>
      )}
      {r?.recording && p.on && (
        <a className="button watch" href={`#play:${encodeURIComponent(r.recording.scene)}@0`}>
          <Play aria-hidden="true" />
          {t("Watch it")}
        </a>
      )}
      {r && <Bounds of={r} />}
      {r && r.ended !== "undecided" && <Failure of={r} claim={claim.text} />}
      {r && r.ended === "failed" && "reported" in r.source && r.current && !s.against && (
        <Act op="evidence.accept_report" input={{ repo: p.repo, claim: claim.id, evidence: r.id }} label={t("Take this report as true")} icon={MessageSquareWarning} done={t("The claim now shows as failing")} />
      )}
    </div>
  );
}

const worth = (s: ClaimSupport): number => {
  const failed = s.result?.ended === "failed" && s.result.current;
  return (failed ? 100 : 0) + (s.counts ? 50 : 0) + (s.result ? 10 : 0) + (s.result ? levels.indexOf(s.result.strength) : 0);
};

type Asking = "link" | "ask" | "review" | "dispute" | "withdraw" | "edit";

function Forms(p: About & { asking: Asking | undefined; close: () => void }) {
  const { claim } = p.of;
  const members = [...useMembers().values()].filter((m) => m.active);
  const [check, setCheck] = useState<string>();
  const done = { onDone: p.close, onCancel: p.close };
  const base = { repo: p.repo, claim: claim.id };
  // The next better kind of evidence, unless what is there says nothing at all.
  const { strength } = p.of.standing;
  const at = levels.indexOf(strength);
  const next = p.of.idle || at < levels.indexOf("tested") ? "tested" : (levels[at + 1] ?? strength);
  const missing = p.of.idle ? t("The test passes without the change too. Show this with one that fails without it.") : "";
  const text = (f: FormData, name: string) => String(f.get(name) ?? "").trim();
  const forms: Record<Asking, [string, () => ReactNode]> = {
    link: [
      t("Link check to claim"),
      () => (
        <Form op="evidence.link" {...done} input={(f) => ({ ...base, check: check ?? "", reading: text(f, "reading"), model: f.get("model") === "on" })}>
          <Picker label={t("Check")} name="check" required options={p.checks.map((c) => ({ value: c.check, name: named(c.check).name, note: named(c.check).tool }))} onPick={setCheck} placeholder={t("Type part of its name")} />
          {check && <p className="mono">{check}</p>}
          <TextField name="reading" label={t("What it states, in plain words")} hint={t("Someone who cannot read the check compares this with the claim.")} rows={3} required />
          <CheckField name="model" label={t("It is about a model and not about the code itself")} />
        </Form>
      ),
    ],
    ask: [
      t("Ask for stronger evidence"),
      () => (
        <Form op="evidence.ask" {...done} input={(f) => ({ ...base, on: p.on, at_least: text(f, "level") as (typeof levels)[number], why: text(f, "why"), ...(f.get("who") ? { assignee: text(f, "who") } : {}) })}>
          <SelectField name="level" label={t("At least")} defaultValue={next} options={levels.map((l) => ({ value: l, name: strengths[l] }))} />
          <SelectField name="who" label={t("Who should supply it")} defaultValue={p.author ?? ""} options={[{ value: "", name: t("Nobody in particular") }, ...members.map((m) => ({ value: m.id, name: m.name }))]} />
          <TextField name="why" label={t("What is missing")} rows={3} required autoFocus defaultValue={missing} />
        </Form>
      ),
    ],
    review: [
      t("Review claim"),
      () => (
        <Form op="evidence.review_claim" {...done} input={(f) => ({ on: p.on, claim: claim.id, holds: f.get("holds") === "yes", why: text(f, "why") })}>
          <SelectField
            name="holds"
            label={t("Having looked at this version")}
            options={[
              { value: "yes", name: t("The claim holds") },
              { value: "no", name: t("The claim does not hold") },
            ]}
          />
          <TextField name="why" label={t("What you looked at")} rows={3} required />
        </Form>
      ),
    ],
    dispute: [
      t("Dispute claim"),
      () => (
        <Form op="evidence.dispute_claim" {...done} input={(f) => ({ ...base, why: text(f, "why") })}>
          <TextField name="why" label={t("What is not right about it")} hint={t("The claim still counts until whoever it came from withdraws it.")} rows={3} required />
        </Form>
      ),
    ],
    withdraw: [
      t("Withdraw claim"),
      () => (
        <Form op="evidence.withdraw_claim" {...done} input={(f) => ({ ...base, why: text(f, "why") })}>
          <TextField name="why" label={t("Why it no longer counts")} tell={t("This stays on record.")} rows={3} required />
        </Form>
      ),
    ],
    edit: [
      t("Edit claim"),
      () => (
        <Form op="evidence.edit_claim" editing={`claim:${claim.id}`} {...done} input={(f) => ({ ...base, text: text(f, "text") })}>
          <TextField name="text" label={t("Claim")} tell={t("Matches that were accepted for the old words have to be accepted again.")} rows={3} defaultValue={claim.text} required />
        </Form>
      ),
    ],
  };
  const now = p.asking && forms[p.asking];
  return (
    <Dialog open={Boolean(now)} label={now?.[0] ?? ""} onClose={p.close}>
      {now?.[1]()}
    </Dialog>
  );
}

/** What shows a claim, and how far that goes. */
function Within(p: { name: string | undefined; limits: string[] }) {
  if (!p.name && p.limits.length === 0) return null;
  return (
    <span className="within">
      {p.name && (
        <span dir="auto" title={p.name}>
          {rich("Shown by “{name}”", { name: p.name })}
        </span>
      )}
      {p.limits.length > 0 && <span dir="auto">{rich("Within: {limits}", { limits: p.limits.join(", ") })}</span>}
    </span>
  );
}

/** A claim: what it says, how it stands, and what shows it (EV-3 to EV-7, EV-26). */
export function Claim(p: About & { here: string; /** On a page of its own, which already has the claim as its title. */ alone?: boolean; /** What can be said about it as long as nothing shows it. */ settle?: ReactNode; /** It is the only one of those, so that is open from the start. */ few?: boolean; /** The tests that the change brings along. */ tests?: ChangeTest[] }) {
  const { claim, standing, state, reviews } = p.of;
  const [asking, setAsking] = useState<Asking>();
  const [first, ...rest] = [...p.of.support].sort((a, b) => worth(b) - worth(a));
  const icon = (I: typeof PenLine) => <I aria-hidden="true" />;
  const mine = !("ticket" in claim.from);
  const choices: Choice[] = [
    { name: t("Link a check"), icon: icon(ShieldCheck), run: () => setAsking("link") },
    { name: t("Ask for stronger evidence"), icon: icon(Scale), run: () => setAsking("ask") },
    { name: t("Say that you reviewed it"), icon: icon(Signature), run: () => setAsking("review") },
    { name: t("Dispute"), icon: icon(MessageSquareWarning), run: () => setAsking("dispute") },
    ...(mine
      ? [
          { name: t("Edit"), icon: icon(PenLine), run: () => setAsking("edit") },
          { name: t("Withdraw"), icon: icon(Trash2), run: () => setAsking("withdraw") },
        ]
      : []),
  ];
  // Its strength is on its line, and that is all most people need of it. What is settled is one line in any case. What someone may have to look at is open: a claim that does not hold
  // or is only said, one that something speaks against, and one whose match with its check nobody has accepted yet (EV-26).
  const against = standing.failing || p.of.support.some((s) => s.result?.ended === "failed" && s.result.current);
  const settled = standing.supported && standing.matched && !against && !state.disputed && !state.wanted;
  const asked = decodeURIComponent(useLocation().hash.slice(1)) === `claim:${claim.id}`;
  const { full } = usePrefs();
  const [open, setOpen] = useState(Boolean(p.alone) || Boolean(p.settle && p.few) || (full ? !settled : against || Boolean(state.disputed)));
  useEffect(() => {
    if (asked || against) setOpen(true);
  }, [asked, against]);
  // As long as nobody agreed that it fits, what shows it, so that a film of something else is seen as that. Then only how far it goes.
  const best = standing.supported ? first?.result : undefined;
  const how = best && (
    <Within name={standing.matched ? undefined : (best.recording?.scene ?? named(best.check).name)} limits={best.limits ?? []} />
  );
  // More than a few are found by name, with "Link a check".
  const near = p.on.startsWith("pull:") ? nearest(p.tests ?? [], claim).slice(0, 3) : [];
  const stands = standing.failing ? "failing" : standing.supported ? "supported" : "open";
  return (
    <li className="claim" data-how={stands}>
      <Anchored subject={p.here} part={`claim:${claim.id}`} label={claim.text}>
        <details className="claim-fold" open={open} onToggle={(e) => e.target === e.currentTarget && setOpen(e.currentTarget.open)}>
          <summary className="claim-head">
            {p.alone ? (
              how
            ) : (
              <div>
                <h3 dir="auto">{claim.text}</h3>
                {how}
              </div>
            )}
            <Headline standing={standing} idle={p.of.idle} trying={p.of.trying} />
            <ChevronRight aria-hidden="true" className="flip" />
          </summary>
          {/* A ticket that asks for it is linked above already, as what the change is for. */}
          {(full || p.alone || !("ticket" in claim.from) || !p.on.startsWith("pull:")) && (
            <p className="claim-from">
              <From from={claim.from} by={claim.by} />
            </p>
          )}
          {state.disputed && (
            <div className="aside" data-tone="wait">
              <StatusMark mark="warn" tone="wait">
                {t("Disputed")}
              </StatusMark>
              <By of={state.disputed.by} />
              <span dir="auto">{state.disputed.why}</span>
              <Act op="evidence.dispute_claim" input={{ repo: p.repo, claim: claim.id, undo: true, why: "" }} label={t("Take back the dispute")} icon={Undo2} />
            </div>
          )}
          {p.of.not_shown && !standing.supported && (
            <div className="aside" data-tone="wait">
              <StatusMark mark="half" tone="wait">
                {t("Not shown")}
              </StatusMark>
              <By of={p.of.not_shown.by} />
              <span dir="auto">{p.of.not_shown.why}</span>
            </div>
          )}
          {state.wanted && (
            <div className="aside">
              <span>{rich("{who} asks for this to be at least {level}", { who: <By of={state.wanted.by} />, level: strengths[state.wanted.at_least].toLowerCase() })}</span>
              {state.wanted.assignee && <span className="from">{rich("from {who}", { who: <Who id={state.wanted.assignee} /> })}</span>}
              <span dir="auto">{state.wanted.why}</span>
              {state.wanted.run && <Reference subject={`run:${state.wanted.run}`} />}
              {state.wanted.not_started && (
                <StatusMark mark="warn" tone="wait">
                  <span dir="auto">{state.wanted.not_started}</span>
                </StatusMark>
              )}
              <Act op="evidence.stop_asking" input={{ repo: p.repo, claim: claim.id }} label={t("Stop asking")} icon={Undo2} />
            </div>
          )}
          {first ? (
            <Supporting {...p} s={first} />
          ) : (
            reviews.length === 0 && (
              <div className="bare-claim">
                {/* That nothing shows it yet is on its line. */}
                {near.length > 0 && <p className="muted">{near.length > 1 ? t("Does one of these tests show it?") : t("Does this test show it?")}</p>}
                {near.length > 0 && (
                  <ul className="near" aria-label={t("Tests of this change")}>
                    {near.map((x) => (
                      <li key={x.check} dir="auto">
                        <Act
                          op="evidence.link"
                          input={{ repo: p.repo, claim: claim.id, check: x.check, reading: spoken(x) }}
                          label={x.name ?? x.path}
                          icon={ShieldCheck}
                          done={t("Linked. Someone who did not make the change confirms that it fits")}
                          undo={() => ({ op: "evidence.unlink", input: { repo: p.repo, claim: claim.id, check: x.check } })}
                        />
                      </li>
                    ))}
                  </ul>
                )}
                {p.settle ?? (
                  <>
                    <button type="button" className="button" onClick={() => setAsking("link")}>
                      {t("Link a check")}
                    </button>
                    <button type="button" className="button" onClick={() => setAsking("ask")}>
                      {t("Ask for evidence")}
                    </button>
                  </>
                )}
              </div>
            )
          )}
          {first && !settled && !state.wanted && (
            <div className="actions">
              <button type="button" className="button" onClick={() => setAsking("ask")}>
                <Scale aria-hidden="true" />
                {t("Ask for better evidence")}
              </button>
            </div>
          )}
          {rest.length > 0 && (
            <details className="fold">
              <summary>{plural(rest.length, { one: "{n} more check", other: "{n} more checks" })}</summary>
              {rest.map((s) => (
                <Supporting key={s.link.check} {...p} s={s} />
              ))}
            </details>
          )}
          {reviews.map((r) => (
            <div key={r.id} className="aside" data-tone={r.holds ? undefined : "bad"}>
              <StatusMark mark={r.holds ? "done" : "failed"} {...(r.holds ? {} : { tone: "bad" as const })}>
                {r.holds ? t("Reviewed, and it holds") : t("Reviewed, and it does not hold")}
              </StatusMark>
              <By of={r.said.by} />
              <Time at={r.said.at} />
              <span dir="auto">{r.said.why}</span>
              {r.carried && <Carried commit={r.commit} />}
              {r.why_not && <span className="muted">{whyNot[r.why_not]}</span>}
            </div>
          ))}
        </details>
        <Menu label={t("More for this claim")} choices={choices} />
      </Anchored>
      <Forms {...p} asking={asking} close={() => setAsking(undefined)} />
    </li>
  );
}
