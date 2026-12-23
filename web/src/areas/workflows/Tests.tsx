// What single tests did: in one run, over time, and which cannot be relied on (CI-7, CI-8).
import { FlaskConical } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Link } from "react-router";
import { useAll, useRead } from "../../api/client";
import type { StepRun, TestChange, TestLine, TestOutcome, UnreliableTest } from "../../api/ops.gen";
import { plural, rich, shortDate, t } from "../../text";
import { Act, By, Dialog, FormButton, Loaded, type Mark, Notice, Picker, Reference, Section, StatusMark, Tag, TextField, Time, type Tone, Who, useMembers } from "../../ui";
import { Commit, Lasted, PlaceName, itemName, took, useWhere } from "./common";

const outcomes: Record<TestOutcome, { mark: Mark; name: string; tone?: Tone }> = {
  failed: { mark: "failed", name: t("Failed"), tone: "bad" },
  passed: { mark: "done", name: t("Passed"), tone: "good" },
  skipped: { mark: "crossed", name: t("Skipped") },
};
function Outcome(p: { of: TestOutcome }) {
  const { mark, name, tone } = outcomes[p.of];
  return (
    <StatusMark mark={mark} {...(tone ? { tone } : {})}>
      {name}
    </StatusMark>
  );
}
const changes: Partial<Record<TestChange, { name: string; tone?: Tone }>> = {
  new: { name: t("New") },
  broken: { name: t("Passed before"), tone: "bad" },
  fixed: { name: t("Failed before"), tone: "good" },
  skipped: { name: t("Ran before"), tone: "wait" },
  unskipped: { name: t("Skipped before") },
};

function History(p: { workflow: string; step: string; test: string }) {
  const read = useRead("tests.history", p);
  return (
    <Loaded read={read}>
      {(h) => {
        const longest = Math.max(1, ...h.results.map((r) => r.millis));
        return (
          <div className="dialog-body">
            <p className="muted small">
              {h.unreliable ? t("It passed and failed on the same contents, so its result alone proves little.") : t("Newest first. The bar is how long it took.")}
            </p>
            <ol className="test-history">
              {h.results.map((r) => (
                <li key={`${r.run}-${r.item}-${r.attempt}`}>
                  <Outcome of={r.outcome} />
                  <span className="length" aria-hidden="true">
                    <i style={{ inlineSize: `${(100 * r.millis) / longest}%` }} />
                  </span>
                  <span className="small"><Lasted ms={r.millis} /></span>
                  <Reference subject={`run:${r.run}`} plain />
                  <span className="muted small">
                    <Time at={r.when} />
                  </span>
                </li>
              ))}
            </ol>
          </div>
        );
      }}
    </Loaded>
  );
}
export function HistoryButton(p: { workflow: string; step: string; test: string }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" className="button quiet" aria-haspopup="dialog" onClick={() => setOpen(true)}>
        {t("History")}
      </button>
      <Dialog open={open} label={p.test} onClose={() => setOpen(false)} wide>
        <History {...p} />
      </Dialog>
    </>
  );
}

function TestRow(p: { workflow: string; line: TestLine; part?: string | undefined }) {
  const x = p.line;
  const change = changes[x.change];
  return (
    <li className="test" data-outcome={x.outcome}>
      <div className="test-line">
        <Outcome of={x.outcome} />
        <span className="test-name mono">{x.test}</span>
        {p.part && (
          <span className="muted small" dir="auto">
            {p.part}
          </span>
        )}
        {change && <Tag {...(change.tone ? { tone: change.tone } : {})}>{change.name}</Tag>}
        {x.unreliable && <Tag tone="wait">{t("Unreliable")}</Tag>}
        {x.set_aside_until && <Tag tone="wait">{t("Does not count until {day}", { day: shortDate(x.set_aside_until) })}</Tag>}
        <span className="muted small"><Lasted ms={x.millis} /></span>
        <HistoryButton workflow={p.workflow} step={x.step} test={x.test} />
      </div>
      {x.message && <pre className="test-message">{x.message}</pre>}
      {(x.file || x.seed) && x.outcome === "failed" && (
        <p className="muted small">
          {x.file && <span className="mono">{x.file}</span>} {x.seed && rich("Seed {seed}", { seed: <span className="mono">{x.seed}</span> })}
        </p>
      )}
    </li>
  );
}

/** The tests of a run, failures first. */
export function TestResults(p: { run: string; workflow: string; parts: StepRun[] }) {
  const partOf = (x: TestLine) => {
    const s = p.parts.find((s) => s.at === x.at && s.item === x.item && s.item > 0);
    return s && itemName(s.each);
  };
  const [words, setWords] = useState("");
  const [slowest, setSlowest] = useState(false);
  const [limit, setLimit] = useState(25);
  const read = useRead("tests.results", { run: p.run, limit, slowest, ...(words.trim() ? { search: words.trim() } : {}) });
  const r = read.data;
  if (!r || (r.tests.length === 0 && !words)) return null;
  const all = r.passed + r.failed + r.skipped;
  const part = (n: number) => ({ inlineSize: `${(100 * n) / Math.max(1, all)}%` });
  return (
    <Section title={t("Tests")}>
      <div className="test-summary">
        <span className="workflows-share" aria-hidden="true">
          <i data-tone="bad" style={part(r.failed)} />
          <i data-tone="good" style={part(r.passed)} />
          <i style={part(r.skipped)} />
        </span>
        <span className="small tabular">
          {[
            r.failed > 0 && plural(r.failed, { one: "{n} failed", other: "{n} failed" }),
            plural(r.passed, { one: "{n} passed", other: "{n} passed" }),
            r.skipped > 0 && plural(r.skipped, { one: "{n} skipped", other: "{n} skipped" }),
          ]
            .filter(Boolean)
            .map((x, i) => (
              <span key={i}>{x}</span>
            ))}
          <span className="muted">{t("{time} in all", { time: took(r.millis) })}</span>
          {r.compared_with && (
            <span className="muted">
              {rich("Compared with {run}", { run: <Link to={`/workflows/run/${r.compared_with.run}`}>{r.compared_with.commit ? <Commit id={r.compared_with.commit} /> : t("the run before")}</Link> })}
            </span>
          )}
        </span>
      </div>
      <div className="test-tools">
        <input type="search" aria-label={t("Find a test")} placeholder={t("Find a test")} value={words} onChange={(e) => setWords(e.target.value)} />
        <fieldset className="workflows-choice">
          <legend className="unseen">{t("Order")}</legend>
          {[false, true].map((s) => (
            <button key={String(s)} type="button" aria-pressed={slowest === s} onClick={() => setSlowest(s)}>
              {s ? t("Slowest first") : t("Failures first")}
            </button>
          ))}
        </fieldset>
      </div>
      <ul className="tests" aria-label={t("Tests")}>
        {r.tests.map((x) => (
          <TestRow key={`${x.at}-${x.item}-${x.test}`} workflow={p.workflow} line={x} part={partOf(x)} />
        ))}
      </ul>
      {r.tests.length === 0 && <p className="muted">{t("No test has this in its name.")}</p>}
      {r.matching > r.tests.length && limit < 1000 && (
        <button type="button" className="button quiet" onClick={() => setLimit(Math.min(1000, limit * 4))}>
          {plural(r.matching - r.tests.length, { one: "Show {n} more", other: "Show {n} more" })}
        </button>
      )}
      {r.gone.length > 0 && (
        <details>
          <summary>{plural(r.gone.length, { one: "{n} test is no longer there", other: "{n} tests are no longer there" })}</summary>
          <ul className="workflows-plain mono small">
            {r.gone.map((x) => (
              <li key={x}>{x}</li>
            ))}
          </ul>
        </details>
      )}
    </Section>
  );
}

const inTwoWeeks = (): string => new Date(Date.now() + 14 * 86_400_000).toISOString().slice(0, 10);

function Unreliable(p: { test: UnreliableTest; place: boolean }) {
  const { workflow, step, test, aside, owner, ticket } = p.test;
  const which = { workflow, step, test };
  const members = [...useMembers().values()].filter((m) => m.active);
  return (
    <li className="unreliable">
      <div className="test-line">
        <StatusMark mark="warn" tone="wait">
          {aside ? t("Set aside") : t("Unreliable")}
        </StatusMark>
        <span className="test-name mono">{test}</span>
        <span className="muted small">{plural(p.test.times, { one: "Seen once", other: "Seen {n} times" })}</span>
      </div>
      <p className="small muted">
        {rich("On {commit} it passed in {passed} and failed in {failed}", {
          commit: <Commit id={p.test.contents.commit} />,
          passed: <Reference subject={`run:${p.test.passed_in}`} plain />,
          failed: <Reference subject={`run:${p.test.failed_in}`} plain />,
        })}{" "}
        <Time at={p.test.last_at} />
      </p>
      <p className="small">
        <span className="unreliable-facts">
          <span>{rich("Looked after by {who}", { who: <Who id={owner} /> })}</span>
          {ticket && <Reference subject={`ticket:${ticket}`} />}
          <Reference subject={`workflow:${workflow}`} plain />
          {p.place && <PlaceName scope={p.test.place} />}
        </span>
      </p>
      {aside && (
        <p className="notice boxed small">
          <span>
            {rich("{who} set it aside until {day}: {reason}", { who: <By of={aside.by} />, day: shortDate(aside.until), reason: <bdi>{aside.reason}</bdi> })}
          </span>
          <span className="muted">{t("While it is set aside, the check that has it counts as weakened.")}</span>
        </p>
      )}
      <div className="workflows-fact-actions">
        <FormButton
          op="tests.assign"
          input={(form) => ({ ...which, owner: String(form.get("owner") || owner), ticket: String(form.get("ticket") || "").replace(/^#/, "") || null })}
        >
          <Picker name="owner" label={t("Who looks after it")} options={members.map((m) => ({ value: m.id, name: m.name }))} />
          <TextField name="ticket" label={t("Ticket")} hint={t("Its identifier, such as #k3f9a.")} {...(ticket ? { defaultValue: ticket } : {})} mono />
        </FormButton>
        {aside ? (
          <Act op="tests.take_back" input={which} />
        ) : (
          <FormButton op="tests.set_aside" editing={undefined} input={(form) => ({ ...which, reason: String(form.get("reason")), until: new Date(`${form.get("until")}T23:59:59`).getTime() })}>
            <TextField name="reason" label={t("Reason")} hint={t("Everyone who relies on the check sees it.")} rows={2} required autoFocus />
            <TextField name="until" label={t("Until")} type="date" defaultValue={inTwoWeeks()} required />
          </FormButton>
        )}
        <HistoryButton {...which} />
      </div>
    </li>
  );
}

export function UnreliableTests(): ReactNode {
  const place = useWhere();
  const read = useAll("tests.unreliable", place ? { place } : {});
  return (
    <Loaded
      read={read}
      empty={(r) =>
        r.items.length === 0 && (
          <Notice title={t("Every test can be relied on")} icon={FlaskConical}>
            <p>{t("A test that passes and fails on the same contents appears here by itself, with someone to look after it. Steps have to keep their results as junit for that.")}</p>
          </Notice>
        )
      }
    >
      {(r) => (
        <ul className="workflows-plain">
          {r.items.map((x) => (
            <Unreliable key={`${x.workflow}/${x.step}/${x.test}`} test={x} place={!place} />
          ))}
        </ul>
      )}
    </Loaded>
  );
}
