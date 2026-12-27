// The tests that a change brings along, whether or not anyone linked them to a claim (EV-13). For most
// repositories this is the first thing that says whether a change is true.
import { FlaskConical } from "lucide-react";
import { Link } from "react-router";
import type { ChangeTest, OtherEvidence } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Act, Row, Rows, StatusMark, Tag } from "../../ui";
import { Ended } from "./Result";

/** A test's name as someone would say it: `test_ships_free_from_50` is "ships free from 50". */
export function spoken(x: Pick<ChangeTest, "name" | "path">): string {
  if (!x.name) return x.path;
  return x.name.includes(" ") ? x.name : x.name.replace(/^test_?(?=.)/i, "").replaceAll("_", " ").replaceAll(/([a-z])([A-Z])/g, "$1 $2").trim();
}
const words = (s: string) => new Set(s.toLowerCase().match(/[\p{L}\p{N}]{2,}/gu));
/** Tests that passed, the ones that share the most words with a claim first. */
export function nearest(tests: ChangeTest[], claim: { id: string; text: string }): ChangeTest[] {
  const own = words(claim.text);
  const shared = (x: ChangeTest) => [...words(spoken(x))].filter((w) => own.has(w)).length;
  const fit = tests.filter((x) => x.ended === "passed" && !x.claims?.includes(claim.id));
  return fit.map((x) => ({ x, n: shared(x) })).sort((a, b) => b.n - a.n).map(({ x }) => x);
}
/** All of them in one sentence, for the top of the page. */
export function testsInWords(tests: ChangeTest[]): string {
  const failed = tests.filter((x) => x.ended === "failed").length;
  const passed = tests.filter((x) => x.ended === "passed").length;
  if (failed) return plural(failed, { one: "{n} of its tests fails.", other: "{n} of its tests fail." });
  return passed ? plural(passed, { one: "{n} test that it brings passes.", other: "{n} tests that it brings pass." }) : "";
}

const FEW = 6;

function One(p: { of: ChangeTest }) {
  const x = p.of;
  return (
    <Row
      to={`/evidence/e/${x.evidence}`}
      title={x.name ?? x.path}
      lead={<Ended of={{ ended: x.ended, inconsistent: false }} />}
      meta={
        <>
          {!x.new && <Tag tone="wait">{t("Altered")}</Tag>}
          {x.without === "passes" && (
            <StatusMark mark="warn" tone="wait">
              {t("Passes without the change")}
            </StatusMark>
          )}
          {x.without === "fails" && <span>{t("Fails without the change")}</span>}
          {x.without === "cannot_run" && <span>{t("Cannot run without the change")}</span>}
        </>
      }
    />
  );
}

/** `ended` is how many checks did, if none of their results is known: that looks the same as if there were no tests. */
export function Tests(p: { on: string; tests: ChangeTest[]; other: OtherEvidence[]; trying: boolean; ended: number }) {
  const ran = p.other.filter((o) => o.kind === "test" && o.current).length;
  if (p.tests.length + ran + p.ended === 0) return null;
  if (p.tests.length === 0)
    return (
      <section id="tests" className="own-tests">
        <h3>{t("Tests")}</h3>
        <p className="muted">
          {ran > 0 ? (
            plural(ran, { one: "{n} test ran. It is not known to come from this change.", other: "{n} tests ran. None is known to come from this change." })
          ) : (
            <>
              {plural(p.ended, { one: "{n} check ended, and nothing that it printed says which tests ran.", other: "{n} checks ended, and nothing that they printed says which tests ran." })} <Link to="/help/guide/tests">{t("How to show each test here")}</Link>
            </>
          )}
        </p>
      </section>
    );
  const [first, rest] = [p.tests.slice(0, FEW), p.tests.slice(FEW)];
  const open = p.on.startsWith("pull:") && p.tests.some((x) => x.ended === "passed" && !x.without);
  return (
    <section id="tests" className="own-tests">
        <h3>{t("Tests")}</h3>
      <Rows label={t("Tests that the change adds or alters")}>
        {first.map((x) => (
          <One key={x.evidence} of={x} />
        ))}
      </Rows>
      {rest.length > 0 && (
        <details className="fold">
          <summary>{plural(rest.length, { one: "{n} more", other: "{n} more" })}</summary>
          <Rows label={t("More tests that the change adds or alters")}>
            {rest.map((x) => (
              <One key={x.evidence} of={x} />
            ))}
          </Rows>
        </details>
      )}
      {p.trying ? (
        <StatusMark mark="half" tone="active">
          {t("Being tried without the change")}
        </StatusMark>
      ) : (
        open && (
          <div className="actions">
            <Act op="evidence.try_without" input={{ on: p.on }} icon={FlaskConical} />
          </div>
        )
      )}
    </section>
  );
}
