import { Eye, EyeOff, Plus } from "lucide-react";
import { type ReactNode, useRef } from "react";
import { plainly, useAll, useRead, useStart } from "../../api/client";
import type { CheckWarning, CriticalPiece, EvidenceAsked, JudgedClaim, Ops } from "../../api/ops.gen";
import { fromServer, list, number, plural, t } from "../../text";
import { Act, Anchored, By, FormButton, Loaded, Picker, Reference, Rest as More, Row, Rows, Section, StatusMark, Tag, TextField, Time, usePrefs } from "../../ui";
import { Claim } from "./Claim";
import { compare } from "./compare";
import { ChangedLines } from "./lines";
import { Measure } from "./Measures";
import { Ended, resultRow } from "./Result";
import { Scene } from "./Scenes";
import { Tests, testsInWords } from "./Tests";
import { because, does, finding, impacts, kinds, obstacles, reason, sentences, strengths, weakened } from "./words";
import "./evidence.css";

type Page = Ops["evidence.view"]["output"];

function Warning(p: { of: CheckWarning; on: string; here: string; open: boolean }) {
  const w = p.of;
  return (
    <li>
      <Anchored subject={p.here} part={`warning:${w.id}`} label={w.about}>
        <details className="warning" open={p.open && !w.accepted}>
          <summary>
            <StatusMark mark={w.accepted ? "done" : "warn"} {...(w.accepted ? {} : { tone: "wait" as const })}>
              {weakened[w.kind]}
            </StatusMark>
            <strong className="mono" dir="ltr">
              {w.about}
            </strong>
            {w.path && (
              <span className="mono muted" dir="ltr">
                {w.path}
                {w.line ? `:${w.line}` : ""}
              </span>
            )}
          </summary>
          {(w.before || w.after) && <ChangedLines lines={compare(w.before ?? "", w.after ?? "")} path={w.path || w.about} />}
          {w.accepted ? (
            <div className="aside">
              <span>{t("Accepted by")}</span>
              <By of={w.accepted.by} />
              <Time at={w.accepted.at} />
              <span dir="auto">{w.accepted.why}</span>
            </div>
          ) : (
            !p.on.startsWith("compare:") && <FormButton op="evidence.accept_warning" input={(f) => ({ on: p.on, warning: w.id, why: String(f.get("why")) })}>
              <TextField name="why" label={t("Why this is right")} tell={t("Everyone who reads this change later sees it.")} rows={3} required />
            </FormButton>
          )}
        </details>
      </Anchored>
    </li>
  );
}

/** The first few names, and how many more there are. */
const some = (names: string[]) => names.slice(0, 5).join(", ") + (names.length > 5 ? ` +${number(names.length - 5)}` : "");

function Critical(p: { of: CriticalPiece; on: string; claims: Page["claims"]; here: string }) {
  const c = p.of;
  const name = c.name ?? t("Outside of any function");
  const shows = p.claims.filter((x) => c.claims.includes(x.claim.id));
  return (
    <Anchored subject={p.here} part={`code:${c.path}:${c.name ?? ""}`} label={name}>
      <div className="critical">
        <header>
          <div>
            <h3 className="mono">{name}</h3>
            <span className="mono muted small" dir="ltr">
              {c.path}:{c.from}
            </span>
            <ul className="why-picked">
              {c.reasons.map((r) => (
                <li key={JSON.stringify(r)}>
                  <Tag {...(r === "not_covered" ? { tone: "wait" as const } : {})}><span dir="auto">{reason(r)}</span></Tag>
                </li>
              ))}
              {c.gone && (
                <li>
                  <Tag>{t("Removed")}</Tag>
                </li>
              )}
            </ul>
          </div>
          <Act op="evidence.pick_code" input={{ on: p.on, path: c.path, name: c.name ?? null, shown: false }} label={t("Hide this piece")} icon={EyeOff} compact undo={() => ({ op: "evidence.pick_code", input: { on: p.on, path: c.path, name: c.name ?? null, shown: true, why: "" } })} />
        </header>
        <ChangedLines lines={c.lines} path={c.path} />
        <p className="small covered-by">
          {c.check ? t("It is a check itself, and it ran.") : c.ran_by.length > 0 ? t("Its changed lines ran, as measured by {checks}.", { checks: some(c.ran_by) }) : c.unknown ? t("Nothing says whether any check runs it.") : t("No evidence touches it.")}{" "}
          {shows.map((x) => (
            <a key={x.claim.id} href={`#claim:${x.claim.id}`} dir="auto">
              {x.claim.text}
            </a>
          ))}
          {c.cut && <span className="muted">{t("It is longer than what is shown.")}</span>}
        </p>
      </div>
    </Anchored>
  );
}

function CodeToRead(p: { of: Page; on: string; here: string }) {
  const { critical } = p.of;
  const start = useStart();
  const left = critical.others.filter((o) => !critical.shown.some((s) => s.path === o.path && s.name === o.name));
  const unread = left.filter((o) => o.check || o.ran_by.length > 0);
  const untouched = critical.others.filter((o) => !o.check && o.ran_by.length === 0 && !o.unknown);
  return (
    <Section id="critical-code" title={t("Critical code")} folded note={number(critical.shown.length)}>
      <p className="muted">
        {critical.shown.length === 0 ? t("Nothing in this change stands out as critical.") : plural(critical.shown.length, { one: "{n} piece shown.", other: "{n} pieces shown." })}{" "}
        {critical.lines_not_shown > 0 &&
          t("{lines} in {files} not shown.", {
            lines: plural(critical.lines_not_shown, { one: "{n} changed line", other: "{n} changed lines" }),
            files: plural(critical.files_not_shown, { one: "{n} file", other: "{n} files" }),
          })}
      </p>
      {critical.shown.map((c) => (
        <Critical key={`${c.path} ${c.name}`} of={c} on={p.on} claims={p.of.claims} here={p.here} />
      ))}
      <div className="evidence-choices">
        {left.length > 0 && (
          <Picker
            label={t("Add a piece of this change")}
            placeholder={t("Name or path")}
            options={left.map((o, i) => ({ value: String(i), name: o.name ?? o.path, note: o.name ? o.path : t("{n} lines", { n: number(o.added + o.removed) }) }))}
            onPick={(i) => {
              const o = left[Number(i)];
              if (o) void start("evidence.pick_code", { on: p.on, path: o.path, name: o.name ?? null, shown: true, why: "" }).catch(() => undefined);
            }}
          />
        )}
      </div>
      {untouched.length > 0 && (
        <details className="fold">
          <summary>{plural(untouched.length, { one: "{n} changed piece that no evidence touches", other: "{n} changed pieces that no evidence touches" })}</summary>
          <ul className="plain-list mono small">
            {untouched.map((o) => (
              <li key={`${o.path} ${o.name}`} dir="ltr">
                {o.path}:{o.from} {o.name}
              </li>
            ))}
          </ul>
        </details>
      )}
      {unread.length > 0 && (
        <details className="fold">
          <summary>{plural(unread.length, { one: "What exercises {n} other changed piece", other: "What exercises each of {n} other changed pieces" })}</summary>
          <ul className="plain-list">
            {unread.map((o) => (
              <li key={`${o.path} ${o.name}`}>
                <span className="mono small" dir="ltr">
                  {o.path}:{o.from} {o.name}
                </span>{" "}
                <span className="muted small" dir="auto">
                  {o.check ? t("It is a check itself, and it ran.") : some(o.ran_by)}
                </span>{" "}
                {p.of.claims
                  .filter((x) => o.claims.includes(x.claim.id))
                  .map((x) => (
                    <a key={x.claim.id} href={`#claim:${x.claim.id}`} dir="auto">
                      {x.claim.text}
                    </a>
                  ))}
              </li>
            ))}
          </ul>
        </details>
      )}
      {critical.hidden.length > 0 && (
        <details className="fold">
          <summary>{plural(critical.hidden.length, { one: "{n} piece hidden by a reader", other: "{n} pieces hidden by readers" })}</summary>
          <ul className="plain-list">
            {critical.hidden.map((h) => (
              <li key={`${h.path} ${h.name}`}>
                <span className="mono">{h.name ?? h.path}</span> <By of={h.said.by} /> <Time at={h.said.at} />
                <Act op="evidence.pick_code" input={{ on: p.on, path: h.path, name: h.name ?? null, shown: true, why: "" }} label={t("Show it again")} icon={Eye} />
              </li>
            ))}
          </ul>
        </details>
      )}
    </Section>
  );
}

type Effect = Page["impact"]["effects"][number];
function OneEffect(p: { of: Effect }) {
  const e = p.of;
  const stored = e.affects === "stored_data";
  return (
    <details className="fold">
      <summary>
        <span className={stored ? undefined : "mono"}>{stored ? fromServer(e.what) : e.what}</span>
        {e.breaking && <Tag tone="wait">{stored ? t("Loses data") : t("Can break others")}</Tag>}
        <span className="mono muted small" dir="ltr">
          {e.path}
          {e.line ? `:${e.line}` : ""}
        </span>
      </summary>
      <ChangedLines lines={compare(e.before ?? "", e.after ?? "")} path={e.path} />
    </details>
  );
}
/** What can do harm first, and of a long list only the beginning, so that it hides nothing below it. */
function Effects(p: { of: Effect[] }) {
  const FEW = 8;
  const all = p.of.toSorted((a, b) => Number(b.breaking) - Number(a.breaking));
  const first = all.length > FEW + 1 ? all.slice(0, FEW) : all;
  const rest = all.slice(first.length);
  return (
    <>
      {first.map((e, i) => (
        <OneEffect key={i} of={e} />
      ))}
      {rest.length > 0 && (
        <details className="fold">
          <summary>
            {plural(rest.length, { one: "{n} more", other: "{n} more" })}
            {rest.some((e) => e.breaking) && <Tag tone="wait">{t("Some can do harm")}</Tag>}
          </summary>
          {rest.map((e, i) => (
            <OneEffect key={i} of={e} />
          ))}
        </details>
      )}
    </>
  );
}

function Impact(p: { of: Page["impact"] }) {
  const { effects, affected } = p.of;
  const groups = [...new Set(effects.map((e) => e.affects))];
  // What cannot be taken back is said before anyone opens it.
  const harm = [
    ...(p.of.obstacles.some((o) => o.what === "sent_outside" && o.found === "found") ? [t("Sends something outside")] : []),
    ...(effects.some((e) => e.affects === "stored_data" && e.breaking) ? [t("Loses data")] : []),
  ];
  return (
    <Section id="impact" title={t("Impact")} folded note={harm.length > 0 && harm.map((h) => <Tag key={h} tone="wait">{h}</Tag>)}>
      <dl className="impact">
        {groups.map((g) => (
          <div key={g}>
            <dt>{impacts[g]}</dt>
            <dd>
              <Effects of={effects.filter((e) => e.affects === g)} />
            </dd>
          </div>
        ))}
        {affected.length > 0 && (
          <div>
            <dt>{t("Likely affected")}</dt>
            <dd className="affected">
              {affected.map((a) => (
                <span key={`${a.place} ${a.why}`}>
                  <strong dir="auto">{a.name}</strong> <span className="muted">{fromServer(a.why)}</span>
                </span>
              ))}
            </dd>
          </div>
        )}
        <div>
          <dt>{t("Taking it back")}</dt>
          <dd>
            <ul className="obstacles">
              {p.of.obstacles.map((o) => (
                <li key={o.what}>
                  <strong>{obstacles[o.what]}</strong>
                  <StatusMark mark={o.found === "found" ? "warn" : o.found === "not_known" ? "dashed" : "empty"} {...(o.found === "not_found" ? {} : { tone: "wait" as const })}>
                    {finding[o.found]}
                  </StatusMark>
                  <div>
                    {because[o.because]}
                    {o.changes.map((c) => (
                      <Reference key={c} subject={c} />
                    ))}
                    {o.places.map((x) => (
                      <span key={`${x.path} ${x.line}`} className="mono muted small" dir="ltr">
                        {x.path}
                        {x.line ? `:${x.line}` : ""} {x.text}
                      </span>
                    ))}
                  </div>
                </li>
              ))}
            </ul>
          </dd>
        </div>
      </dl>
    </Section>
  );
}

function Asked(p: { of: EvidenceAsked[] }) {
  if (p.of.length === 0) return null;
  return (
    <ul className="asked" aria-label={t("What the branch asks for")}>
      {p.of.map((a, i) => (
        <li key={i}>
          <StatusMark mark={a.met ? "done" : "dashed"} tone={a.met ? "good" : "wait"}>
            {a.before_and_after ? t("A recording from before and after") : t("A claim that is at least {level}", { level: strengths[a.at_least].toLowerCase() })}
          </StatusMark>
          {(a.kinds?.length ?? 0) > 0 && <span className="muted small">{t("Because it changes: {kinds}", { kinds: list((a.kinds ?? []).map((k) => does[k].toLowerCase())) })}</span>}
          {a.paths.length > 0 && <span className="mono muted small">{a.paths.join(" ")}</span>}
          {a.missing && <span className="small">{plainly(a.missing)}</span>}
        </li>
      ))}
    </ul>
  );
}

function Rest(p: { of: Page }) {
  const { other, other_count } = p.of;
  if (other_count === 0) return null;
  const failed = other.filter((o) => o.ended === "failed" && o.current).length;
  return (
    <details className="fold">
      <summary>
        {plural(other_count, { one: "{n} other result", other: "{n} other results" })}
        {failed > 0 && (
          <StatusMark mark="failed" tone="bad">
            {plural(failed, { one: "{n} failed", other: "{n} failed" })}
          </StatusMark>
        )}
      </summary>
      <Rows label={t("Other results")}>
        {other.map((o) => {
          const { to, title, tool } = resultRow(o);
          return (
            <Row
              key={o.id}
              to={to}
              title={title}
              lead={<Ended of={{ ended: o.ended, inconsistent: false }} />}
              meta={`${kinds[o.kind]}${tool ? `, ${tool}` : ""}`}
              status={
                <>
                  {!o.current && <Tag tone="wait">{t("Out of date")}</Tag>}
                  {o.reported && <Tag>{t("Reported")}</Tag>}
                </>
              }
            />
          );
        })}
      </Rows>
    </details>
  );
}

/**
 * Claims in the order in which this reader first saw them. What needs a look comes first when the page
 * opens, and nothing moves away from under them when a result arrives.
 */
class Steady {
  private readonly places = new Map<string, number>();
  sort(claims: JudgedClaim[]): JudgedClaim[] {
    for (const c of claims) if (!this.places.has(c.claim.id)) this.places.set(c.claim.id, this.places.size);
    const at = (c: JudgedClaim) => this.places.get(c.claim.id) ?? 0;
    return [...claims].sort((a, b) => at(a) - at(b));
  }
}

const many = (to: string, n: number, name: (n: number) => string): [string, string][] => (n > 0 ? [[to, name(n)]] : []);

/** What someone should know about the evidence at the moment they approve a change. */
export function BeforeApproving(p: { subject: string; /** What it does, if it makes no claims because it needs none. */ without?: string }) {
  const v = useRead("evidence.view", { on: p.subject }).data;
  if (!v) return null;
  const weaker = v.warnings.filter((w) => !w.accepted).length;
  return (
    <div className="aside">
      <p>
        {p.without && v.claims.length + v.claims_not_shown === 0 ? p.without : sentences(v.claims, v.claims_not_shown).join(" ")} {weaker > 0 && plural(weaker, { one: "{n} check was weakened, and nobody said why that is right.", other: "{n} checks were weakened, and nobody said why that is right." })}
      </p>
    </div>
  );
}

/**
 * The evidence for a change, in the order of EV-1. A pull request gives what it knows itself: its
 * intent, comments from people, and what else belongs under the fold.
 */
export function EvidenceView(p: { subject: string; intent?: ReactNode; people?: ReactNode; rest?: ReactNode; without?: string; author?: string; open?: ReadonlyMap<string, ReactNode>; openAll?: ReactNode; ended?: number }) {
  const read = useRead("evidence.view", { on: p.subject });
  const steady = useRef(new Steady());
  const { full } = usePrefs();
  // A running copy says more than a recording of one.
  const previews = useAll("previews.list", { about: p.subject }).data?.items.filter((d) => d.kind === "preview" && d.state === "open") ?? [];
  return (
    <Loaded read={read}>
      {(v) => {
        const { repo } = v.change;
        const checks = [...v.other, ...v.scenes.flatMap((x) => [x.after, x.before].flatMap((c) => (c ? [{ check: c.check }] : [])))];
        const open = v.warnings.filter((w) => !w.accepted);
        const [first, ...others] = p.without && v.claims.length + v.claims_not_shown === 0 ? [p.without] : sentences(v.claims, v.claims_not_shown);
        const tests = v.tests ?? [];
        // Whoever reads only the first lines still learns whether it was tested.
        const tested = testsInWords(tests);
        if (tested) others.push(tested);
        const ran = v.files > 0 && <Tests on={p.subject} tests={tests} other={v.other} trying={v.trying === true} ended={v.claims.some((c) => c.support.some((x) => x.result)) ? 0 : (p.ended ?? 0)} />;
        const add = (
          <FormButton op="evidence.add_claim" icon={<Plus aria-hidden="true" />} input={(f) => ({ on: p.subject, text: String(f.get("text")) })}>
            <TextField name="text" label={t("What should be true")} hint={t("One thing that can be true or not, in plain words.")} rows={3} required autoFocus />
          </FormButton>
        );
        // What only takes another change back says so above, so a heading with nothing below it would say less.
        const none = p.without !== undefined && v.claims.length + v.claims_not_shown === 0 && !v.asked?.length;
        // Few claims about a huge change leave most of it unsaid.
        if (v.files >= 20) others.push(t("It changes {n} files.", { n: number(v.files) }));
        // What there is to look at, and how much of it. The page is long, and few read all of it.
        const places: [string, string][] = [
          ...many("weaker", v.warnings.length, (n) => plural(n, { one: "{n} check weakened", other: "{n} checks weakened" })),
          ...many("claims", v.claims.length, (n) => plural(n, { one: "{n} claim", other: "{n} claims" })),
          ...many("before-and-after", previews.length + v.scenes.length + v.measurements.length, () => t("Before and after")),
          ...many("critical-code", v.critical.shown.length, (n) => plural(n, { one: "{n} critical piece of code", other: "{n} critical pieces of code" })),
          ...many("impact", v.files, () => t("Impact")),
          ...many("from-people", p.people ? 1 : 0, () => t("From people")),
        ];
        const code = v.files > 0 && <CodeToRead of={v} on={p.subject} here={p.subject} />;
        return (
          <div className="evidence">
            <div className="evidence-head">
              <p className="summary">
                {first} <span>{others.join(" ")}</span>
              </p>
              {full && places.length > 2 && (
                <nav className="evidence-places" aria-label={t("On this page")}>
                  {places.map(([to, name]) => (
                    <a key={to} href={`#${to}`}>
                      {name}
                    </a>
                  ))}
                </nav>
              )}
            </div>
            {v.warnings.length > 0 && (
              <Section id="weaker" title={plural(v.warnings.length, { one: "{n} check weakened", other: "{n} checks weakened" })}>
                <ul className="warnings">
                  {v.warnings.map((w) => (
                    <Warning key={w.id} of={w} on={p.subject} here={p.subject} open={open.length < 3} />
                  ))}
                </ul>
              </Section>
            )}
            {p.intent && <Section title={t("What it is for")}>{p.intent}</Section>}
            {none ? (
              ran
            ) : (
              <Section
                id="claims"
                title={t("Claims")}
                actions={
                  <More>
                    {add}
                  </More>
                }
              >
                <Asked of={v.asked} />
                {p.openAll}
                <ol className="claims">
                  {steady.current.sort(v.claims).map((c) => (
                    <Claim key={c.claim.id} of={c} on={p.subject} here={p.subject} repo={repo} checks={checks} author={p.author} settle={"ticket" in c.claim.from ? p.open?.get(`${c.claim.from.ticket.ticket} ${c.claim.from.ticket.criterion}`) : undefined} few={(p.open?.size ?? 0) < 2} tests={tests} />
                  ))}
                </ol>
                {v.claims_not_shown > 0 && <p className="muted">{plural(v.claims_not_shown, { one: "{n} claim is not shown here. It counts all the same.", other: "{n} claims are not shown here. They count all the same." })}</p>}
                {ran}
              </Section>
            )}
            {(previews.length + v.scenes.length + v.measurements.length > 0 || v.no_scenes) && (
              <Section id="before-and-after" title={v.scenes.length + v.measurements.length > 0 || v.no_scenes ? t("Before and after") : t("Try it")}>
                {previews.map((d) => (
                  <p key={d.id}>
                    <Reference subject={`preview:${d.id}`} />
                    {d.contents && d.contents.commit !== v.change.head && d.contents.commit !== v.change.together && <Tag tone="wait">{t("Out of date")}</Tag>}
                  </p>
                ))}
                {v.no_scenes && v.scenes.length === 0 && (
                  <div className="aside" data-tone="wait">
                    <StatusMark mark="half" tone="wait">
                      {t("Not recorded")}
                    </StatusMark>
                    <By of={v.no_scenes.by} />
                    <span dir="auto">{v.no_scenes.why}</span>
                  </div>
                )}
                {v.scenes.map((s) => (
                  <Scene key={`${s.kind} ${s.name}`} scene={s} subject={p.subject} />
                ))}
                {v.measurements.map((m) => (
                  <Measure key={`${m.check} ${m.name}`} of={m} />
                ))}
              </Section>
            )}
            {v.critical.shown.length > 0 && code}
            {v.files > 0 && <Impact of={v.impact} />}
            {p.people && <Section id="from-people" title={t("From people")}>{p.people}</Section>}
            {(v.other_count > 0 || p.rest || v.files > 0) && (
              <Section title={t("Everything else")} folded>
                {v.critical.shown.length === 0 && code}
                <Rest of={v} />
                {p.rest}
                {none && <div>{add}</div>}
              </Section>
            )}
          </div>
        );
      }}
    </Loaded>
  );
}
