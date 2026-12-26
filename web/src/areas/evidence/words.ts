// The words for what the server names, in one place.
import type { CheckEnded, EvidenceKind, EvidenceStrength, ImpactKind, KindOfChange, PickReason, RevertBecause, RevertFinding, RevertObstacleKind, WeakenedKind, WhyNotCounted } from "../../api/ops.gen";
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
/** What can stand in the way of taking a change back. */
export const obstacles: Record<RevertObstacleKind, string> = {
  stored_data: t("Stored data"),
  sent_outside: t("Sent outside"),
  later_changes: t("Later changes"),
};
export const finding: Record<RevertFinding, string> = {
  found: t("Found"),
  not_found: t("Not found"),
  not_known: t("Not known"),
};
export const because: Record<RevertBecause, string> = {
  data_lost: t("It deletes stored data or gives it another type, which taking it back does not undo."),
  data_changed: t("It changes stored data in a way that is not clear from here. Check that the version before can still read it."),
  data_only_added: t("It only adds places to store something in."),
  no_statements: t("It has no SQL and no migration. Data that code writes by itself is not looked at."),
  sends: t("Code that it changes sends something, and what was sent stays sent."),
  sends_nothing: t("No code that it changes calls anything known to send."),
  unread: t("Some of its files cannot be read here."),
  built_on: t("Its files changed again since, or something new uses what it added or changed."),
  stacked: t("Other pull requests build on it."),
  not_merged: t("It is not merged, and no pull request builds on it."),
  nothing_later: t("Nothing that came after touches its files or names what it added."),
  cannot_tell: t("Too much changed since, or its branch is gone."),
};

export function reason(r: PickReason): string {
  if (r === "permissions") return t("Decides who may do what");
  if (r === "money") return t("Handles money");
  if (r === "data_deletion") return t("Deletes data");
  if (r === "concurrency") return t("Runs beside other work");
  if (r === "not_covered") return t("No evidence runs it");
  if ("marked" in r) return r.marked || t("Marked critical");
  if ("added" in r) return r.added || t("Added by a reader");
  return plural(r.complex, { one: "Among the most complex tenth here, {n} branch", other: "Among the most complex tenth here, {n} branches" });
}

/** What a result can be linked by: the tool, and what it calls the check. */
export function named(check: string): { tool: string; name: string } {
  const at = check.indexOf("/");
  return at < 0 ? { tool: "", name: check } : { tool: check.slice(0, at), name: check.slice(at + 1) };
}

type Standing = { idle?: boolean; standing: { failing: boolean; supported: boolean; matched: boolean }; state: { disputed?: unknown } };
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
  const unread = count((c) => c.standing.supported && !c.standing.matched && !c.idle);
  const idle = count((c) => c.idle);
  const asserted = n - failing - supported;
  const disputed = count((c) => c.state.disputed);
  const said: string[] = [];
  if (failing) said.push(plural(failing, { one: "{n} of {all} claims is failing on this version.", other: "{n} of {all} claims are failing on this version." }, { all: number(n) }));
  if (supported === n) said.push(plural(n, { one: "The claim is supported on this version.", other: "All {n} claims are supported on this version." }));
  else if (supported) said.push(plural(supported, { one: "{n} of {all} claims is supported on this version.", other: "{n} of {all} claims are supported on this version." }, { all: number(n) }));
  else if (!failing) said.push(plural(n, { one: "The claim is not supported on this version.", other: "None of the {n} claims is supported on this version." }));
  if (unread) said.push(n === 1 ? t("Nobody has reviewed yet whether its evidence fits it.") : plural(unread, { one: "For {n} of them, nobody has reviewed yet whether the evidence fits.", other: "For {n} of them, nobody has reviewed yet whether the evidence fits." }));
  if (idle) said.push(n === 1 ? t("Its test passes without the change too, so it shows nothing.") : plural(idle, { one: "{n} is shown only by tests that pass without the change too.", other: "{n} are shown only by tests that pass without the change too." }));
  if (asserted && asserted < n) said.push(plural(asserted, { one: "Nothing shows {n} of them.", other: "Nothing shows {n} of them." }));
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
