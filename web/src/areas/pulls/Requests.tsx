// Asking an agent to settle something, and what came of it (PR-14).
import { Bot } from "lucide-react";
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { HandedOver, Handoff } from "../../api/ops.gen";
import { rich, t } from "../../text";
import { By, Act, FormButton, Said, Section, SelectField, StatusMark, TextField, Time, Who, useMembers } from "../../ui";
import { tabOf } from "./state";

export function HandOver(p: { pull: number; about: HandedOver; label?: string }) {
  const author = useRead("pulls.get", { pull: p.pull }).data?.pull.author.member;
  const at = useRead("pulls.requests", { pull: p.pull }).data?.requests ?? [];
  // Whoever made it knows it best, so an agent that did comes first.
  const agents = [...useMembers().values()].filter((m) => m.kind === "agent" && m.active).sort((a, b) => Number(b.id === author) - Number(a.id === author));
  if (agents.length === 0) return null;
  // One that is at work on it does not have to be asked again, and a second one would do the same.
  if (at.some((r) => r.state === "asked" && r.run && !r.stopped && JSON.stringify(r.about) === JSON.stringify(p.about))) return null;
  return (
    <FormButton
      op="pulls.hand_over"
      icon={<Bot aria-hidden="true" />}
      {...(p.label ? { label: p.label } : {})}
      submit={t("Ask")}
      input={(form) => ({ pull: p.pull, about: p.about, to: String(form.get("to")), note: String(form.get("note")) })}
    >
      <p>{sentence(p.about)}</p>
      <SelectField name="to" label={t("Agent")} options={agents.map((a) => ({ value: a.id, name: a.name }))} />
      <TextField name="note" label={t("Anything it should know")} autoFocus rows={3} />
    </FormButton>
  );
}

function sentence(about: HandedOver): string {
  if (about === "conflicts") return t("It settles the conflicts with the target branch.");
  if (about === "corrected") return t("It shows what was asked for, and changes what was corrected.");
  if (about === "everything") return t("It settles everything that still waits on the author.");
  if ("check" in about) return t("It finds out why the check {check} failed, and fixes that.", { check: about.check });
  if ("evidence" in about) return t("It adds the evidence that is missing.");
  if ("review" in about) return t("It changes what the reviewer asked for.");
  return t("It settles this comment.");
}

const states: Record<Handoff["state"], [Parameters<typeof StatusMark>[0]["mark"], "active" | "good" | "wait" | "bad" | undefined, string]> = {
  asked: ["half", "active", t("At work")],
  answered: ["done", "good", t("Answered with new commits")],
  taken_back: ["crossed", undefined, t("Taken back")],
  over: ["crossed", undefined, t("No longer needed")],
};

type State = (typeof states)[Handoff["state"]];
/** Where nobody works on it, it does not say so. */
function stateOf(r: Handoff): State {
  if (r.state !== "asked") return states[r.state];
  if (r.not_started) return ["failed", "bad", t("Could not begin")];
  if (r.stopped) return ["warn", "wait", t("Stopped without a new version")];
  return r.run ? states.asked : ["empty", undefined, t("Asked")];
}

export function Requests(p: { pull: number }) {
  const all = useRead("pulls.requests", { pull: p.pull }).data?.requests ?? [];
  if (all.length === 0) return null;
  return (
    <Section title={t("Handed to agents")}>
      <ul className="pulls-requests">
        {all.map((r) => {
          const [mark, tone, name] = stateOf(r);
          return (
            <li key={r.id}>
              <p>{sentence(r.about)}</p>
              {r.note && <Said text={r.note} />}
              <p className="small muted request-line">
                {rich("{by} asked {to}", { by: <By of={r.by} />, to: <Who id={r.to} /> })} <Time at={r.at} />
                <StatusMark mark={mark} {...(tone ? { tone } : {})}>
                  {name}
                </StatusMark>
                {r.version != null && <Link to={tabOf(p.pull, "code", `?since=${r.version - 1}`)}>{t("See what it changed")}</Link>}
              </p>
              {r.state === "asked" && r.not_started && <p className="small">{r.not_started}</p>}
              {r.state === "asked" && <Act op="pulls.take_back" input={{ pull: p.pull, request: r.id }} />}
            </li>
          );
        })}
      </ul>
    </Section>
  );
}
