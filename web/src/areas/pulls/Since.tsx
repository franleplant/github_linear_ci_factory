// What a merged change led to: what was built on it, and whether its branch fails with it.
import { Undo2 } from "lucide-react";
import { useNavigate } from "react-router";
import { useRead } from "../../api/client";
import { number, plural, t } from "../../text";
import { FormButton, Reference, Section, TextField, ThingsField } from "../../ui";
import { WhyOne } from "./Runs";
import { home } from "./state";
import type { Detail } from "./types";

/** What came after a change and touches the same files, or uses what it changed: merged, or still open. */
function useBuiltOn(pull: number): { later: string[]; open: string[] } {
  const found = useRead("evidence.view", { on: `pull:${pull}` }).data?.impact.obstacles.find((o) => o.what === "later_changes");
  return found?.found === "found" ? { later: found.changes, open: found.open ?? [] } : { later: [], open: [] };
}
const Things = (p: { of: string[] }) => (
  <ul className="about">
    {p.of.map((x) => (
      <li key={x}><Reference subject={x} /></li>
    ))}
  </ul>
);

/** On the page of a change that merged, folded: few come for it, and whoever takes it back is told anyway. */
export function BuiltOn(p: { pull: number }) {
  const { later, open } = useBuiltOn(p.pull);
  if (later.length + open.length === 0) return null;
  return (
    <Section title={t("Built on it since")} folded note={open.length > 0 ? t("{n}, of which {open} still open", { n: later.length + open.length, open: open.length }) : number(later.length)}>
      <Things of={[...open, ...later]} />
    </Section>
  );
}

/** On the page of what takes a change back: what stays, and was written with that change there or on the same guess. */
export function StaysWithout(p: { reverts: number }) {
  const { later, open } = useBuiltOn(p.reverts);
  const same = useSameGuess(p.reverts);
  if (later.length + open.length === 0 && !same) return null;
  return (
    <Section title={t("Look at these as well")}>
      <SameGuess as={p.reverts} />
      {later.length > 0 && (
        <>
          <p className="muted">{t("They were built on what this takes back, and they stay.")}</p>
          <Things of={later} />
        </>
      )}
      {open.length > 0 && (
        <>
          <p className="muted">{t("These are still open and have what this takes back in them. They may no longer fit.")}</p>
          <Things of={open} />
        </>
      )}
    </Section>
  );
}

function useSameGuess(pull: number): { of: string[]; more: boolean } | null {
  const { same_guess = [], same_guess_unseen: more = false } = useRead("tickets.brought_by", { pull }).data ?? {};
  return same_guess.length > 0 || more ? { of: same_guess.map((g) => g.pull), more } : null;
}
/** Other changes that may be wrong in the same way, once something speaks against one. */
export function SameGuess(p: { as: number }) {
  const same = useSameGuess(p.as);
  if (!same) return null;
  return (
    <div className="pulls-same-guess">
      {same.of.length > 0 && (
        <>
          <p className="muted">{plural(same.of.length, { one: "This rests on the same guess and may be wrong too:", other: "These rest on the same guess and may be wrong too:" })}</p>
          <Things of={same.of} />
        </>
      )}
      {same.more && <p className="muted">{same.of.length > 0 ? t("More that you cannot see rests on it.") : t("Something that you cannot see rests on the same guess.")}</p>}
    </div>
  );
}

/** From the page of a ticket that this change brought, it says why by itself and closes that ticket. */
export function Revert(p: { pull: number; why?: { ticket: string; reason: string; customers: number } }) {
  const go = useNavigate();
  const { why } = p;
  return (
    <FormButton
      op="pulls.revert"
      icon={<Undo2 aria-hidden="true" />}
      input={(form) => ({ pull: p.pull, reason: String(form.get("reason")), closes: why ? [why.ticket] : form.getAll("closes").map((c) => String(c).replace("ticket:", "")) })}
      onDone={(r) => void go(home(r.pull.id))}
    >
      <Before pull={p.pull} />
      <TextField name="reason" label={t("Why it has to go")} required autoFocus rows={3} defaultValue={why?.reason ?? ""} />
      {why ? (
        <p className="muted">
          {why.customers > 0
            ? t("This ticket is done once that merges. When it reaches the customers who reported it, whoever is in touch with them gets a message to send.")
            : t("This ticket is done once that merges.")}
        </p>
      ) : (
        <ThingsField name="closes" label={t("Tickets this settles")} hint={t("Such as the one that says what is wrong.")} kinds={["ticket"]} />
      )}
    </FormButton>
  );
}
/** Only read once someone is about to do it. */
function Before(p: { pull: number }) {
  const { later, open } = useBuiltOn(p.pull);
  return (
    <>
      <p className="muted">{t("This opens a pull request that takes back what this one did, and nothing that came after it.")}</p>
      {later.length > 0 && (
        <>
          <p>{plural(later.length, { one: "One later change was built on it, and stays:", other: "{n} later changes were built on it, and stay:" })}</p>
          <Things of={later} />
        </>
      )}
      {open.length > 0 && (
        <>
          <p>{plural(open.length, { one: "One open pull request has it in it, and may no longer fit:", other: "{n} open pull requests have it in them, and may no longer fit:" })}</p>
          <Things of={open} />
        </>
      )}
    </>
  );
}

/** The checks of the branch, if they began to fail with this change. */
export function FailsSince(p: { detail: Detail }) {
  const { landed, repo, into } = p.detail.pull;
  const versions = useRead("checks.of_versions", { repo, commits: landed ? [landed.commit, landed.before] : [] }, landed != null).data?.versions;
  const [after, before] = versions ?? [];
  const failed = after?.failed.filter((c) => !before?.failed.includes(c)) ?? [];
  const checks = useRead("checks.list", { repo, commit: landed?.commit ?? "" }, failed.length > 0).data?.checks;
  if (failed.length === 0) return null;
  return (
    <section className="needed-first">
      <h2>{t("The checks of {branch} failed once this was in", { branch: into })}</h2>
      <ul className="about">
        {failed.map((check) => {
          const run = checks?.find((c) => c.name === check)?.run;
          return <li key={check}>{run ? <WhyOne check={check} run={run} /> : <span className="mono">{check}</span>}</li>;
        })}
      </ul>
    </section>
  );
}
