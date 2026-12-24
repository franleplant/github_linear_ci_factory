// The words for what the server names, in one place.
import type { CheckEnded, EvidenceKind, EvidenceStrength, ImpactKind, KindOfChange, PickReason, RevertSafety, WeakenedKind, WhyNotCounted } from "../../api/ops.gen";
import { duration, number, plural, t } from "../../text";

export const strengths: Record<EvidenceStrength, string> = {
  proved: t("Proved"),
  checked_within_limits: t("Checked within limits"),
  tested: t("Tested"),
  demonstrated: t("Demonstrated"),
  reviewed: t("Reviewed"),
  asserted: t("Asserted"),
};
/** Weakest first. */
export const levels: EvidenceStrength[] = ["reviewed", "demonstrated", "tested", "checked_within_limits", "proved"];

export const kinds: Record<EvidenceKind, string> = {
  theorem_prover: t("Theorem prover"),
  model_checker: t("Model checker"),
  property_test: t("Property test"),
  model_based_test: t("Model-based test"),
  simulation: t("Simulation"),
  fuzzing: t("Fuzzing"),
  test: t("Test"),
  coverage: t("Coverage"),
  mutation: t("Mutation testing"),
  static_check: t("Static check"),
  security_scan: t("Security scan"),
  benchmark: t("Benchmark"),
  video: t("Video"),
  screenshot: t("Screenshot"),
  output: t("Output"),
  accessibility: t("Accessibility check"),
  document: t("Document"),
};
export const ended: Record<CheckEnded, string> = { passed: t("Passed"), failed: t("Failed"), undecided: t("No result") };

/** Why a result does not count for its claim. */
export const whyNot: Record<WhyNotCounted, string> = {
  failed: t("It failed on this version."),
  undecided: t("It ended without a result, so it shows nothing either way."),
  inconsistent: t("It gave different results on the same code, so neither counts."),
  out_of_date: t("It is about another version, and nothing shows that this one gives the same result."),
  retried: t("It passed only after a retry, and this repository does not count that."),
  reported: t("It was sent in from elsewhere, and this repository does not accept reports from there."),
  model_only: t("It is about a model, and nothing that ran ties the model to the code."),
  by_producer: t("It is by someone who worked on the change."),
};

export const weakened: Record<WeakenedKind, string> = {
  test_removed: t("Test removed"),
  test_skipped: t("Test skipped"),
  statement_changed: t("What it states is different"),
  assumption_added: t("Assumption added"),
  check_disabled: t("Check turned off"),
  limits_narrowed: t("Limits narrowed"),
  fewer_cases: t("Fewer cases tried"),
  expectation_changed: t("Expected result changed"),
  critical_marking_removed: t("No longer marked critical"),
  owners_changed: t("Code owners changed"),
  policy_changed: t("Policy changed"),
  workflow_changed: t("Workflow changed"),
  check_missing: t("Gives no result any more"),
  test_set_aside: t("Test set aside, so its failures do not count"),
};

export const impacts: Record<ImpactKind, string> = {
  public_interface: t("Public interface"),
  stored_data: t("Stored data"),
  permissions: t("Permissions"),
  dependencies: t("Dependencies"),
  configuration: t("Configuration"),
  cost: t("Cost"),
};
export const does: Record<KindOfChange, string> = { ...impacts, critical_code: t("Critical code") };
export const revert: Record<RevertSafety, string> = {
  safe: t("Taking this change back restores how things were."),
  care: t("Taking this change back leaves stored data or infrastructure as this change made it."),
  loses: t("Taking this change back does not bring back what it deletes."),
};

export function reason(r: PickReason): string {
  if (r === "permissions") return t("Decides who may do what");
  if (r === "money") return t("Handles money");
  if (r === "data_deletion") return t("Deletes data");
  if (r === "concurrency") return t("Runs beside other work");
  if (r === "not_covered") return t("No evidence runs it");
  if ("marked" in r) return r.marked || t("Marked critical");
  if ("added" in r) return r.added || t("Added by a reader");
  return plural(r.complex, { one: "{n} branch", other: "{n} branches" });
}

/** What a result can be linked by: the tool, and what it calls the check. */
export function named(check: string): { tool: string; name: string } {
  const at = check.indexOf("/");
  return at < 0 ? { tool: "", name: check } : { tool: check.slice(0, at), name: check.slice(at + 1) };
}

type Standing = { standing: { failing: boolean; supported: boolean; matched: boolean }; state: { disputed?: unknown } };
/** How claims stand, in the words that agents also get from the server. */
export const summary = (claims: Standing[], hidden = 0): string => sentences(claims, hidden).join(" ");
/** The same, sentence by sentence. The first is the one that matters most. */
export function sentences(claims: Standing[], hidden = 0): string[] {
  const n = claims.length;
  const beyond = hidden ? plural(hidden, { one: "{n} claim comes from a ticket that you cannot see, so ask someone who can how it stands.", other: "{n} claims come from tickets that you cannot see, so ask someone who can how they stand." }) : "";
  if (n === 0 && beyond) return [beyond];
  if (n === 0) return [t("This change makes no claims, so nothing says what it should do or whether it does.")];
  const count = (f: (c: (typeof claims)[number]) => unknown) => claims.filter(f).length;
  const failing = count((c) => c.standing.failing);
  const supported = count((c) => c.standing.supported);
  const unread = count((c) => c.standing.supported && !c.standing.matched);
  const asserted = n - failing - supported;
  const disputed = count((c) => c.state.disputed);
  const said: string[] = [];
  if (failing) said.push(plural(failing, { one: "{n} of {all} claims is failing on this version.", other: "{n} of {all} claims are failing on this version." }, { all: number(n) }));
  if (supported === n) said.push(plural(n, { one: "The claim is supported on this version.", other: "All {n} claims are supported on this version." }));
  else if (supported) said.push(plural(supported, { one: "{n} of {all} claims is supported on this version.", other: "{n} of {all} claims are supported on this version." }, { all: number(n) }));
  else if (!failing) said.push(plural(n, { one: "The claim is not supported on this version.", other: "None of the {n} claims is supported on this version." }));
  if (unread) said.push(supported === 1 ? t("Its match is not yet reviewed.") : plural(unread, { one: "{n} of them has a match not yet reviewed.", other: "{n} of them have matches not yet reviewed." }));
  if (asserted && asserted < n) said.push(plural(asserted, { one: "{n} is only asserted.", other: "{n} are only asserted." }));
  if (disputed) said.push(plural(disputed, { one: "{n} is disputed.", other: "{n} are disputed." }));
  if (beyond) said.push(beyond);
  return said;
}

/** A measured value with its unit, in as many digits as mean something. */
export function measured(value: number, unit: string): string {
  const n = number(value, { maximumSignificantDigits: 3 });
  return unit ? t("{value} {unit}", { value: n, unit }) : n;
}
/** A place in a recording: 1:04. */
export function moment(ms: number): string {
  const s = Math.floor(ms / 1000);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}
export const lasts = duration;
