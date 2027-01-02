// Whose wish a piece of work serves (NAV-15): on its page the way back to a person's own words, and
// in every list a mark on work that nobody asked for, or whose ticket or goal ended or changed.
import { Link } from "react-router";
import { useRead } from "../api/client";
import type { WishStep, WishTrouble } from "../api/ops.gen";
import { fromServer, plural, t } from "../text";
import { SubjectName } from "./access";
import { Act } from "./act";
import { Side } from "./page";
import { StatusMark, Tag } from "./status";
import { Reference, useKind } from "./things";
import { By } from "./who";

const KINDS = ["ticket", "pull", "run"];
export const hasWish = (subject: string): boolean => KINDS.includes(subject.split(":")[0] ?? "");

const troubles = (): Record<WishTrouble, string> => ({
  unasked: t("Nobody asked for this"),
  over: t("What it is for is over"),
  changed: t("What it is for changed"),
});

/** On a list row, if someone should look at this work. */
export function WishMark(p: { subject: string }) {
  const { data } = useRead("wish.astray", {});
  const found = data?.items.find((i) => i.about === p.subject);
  return found ? <Tag tone="wait">{troubles()[found.trouble]}</Tag> : null;
}

function Step(p: { step: WishStep; here: boolean }) {
  const { step } = p;
  const { kind, id } = useKind(step.about ?? "");
  const title = <bdi>{step.title}</bdi>;
  return (
    <li aria-current={p.here ? "true" : undefined}>
      <span className="trace-how">
        {step.by && <By of={{ ...step.by, run: null }} />}
        <span>{fromServer(step.what)}</span>
      </span>
      {step.title && !p.here && (kind ? <Link to={kind.to(id)}>{title}</Link> : <span>{title}</span>)}
      {step.words && step.words !== step.title && !p.here && (
        <blockquote className="wish-words" dir="auto">
          {step.words}
        </blockquote>
      )}
    </li>
  );
}

/** What is wrong comes before everything else beside it, because it is why someone was sent here. */
export function WishTrouble(p: { subject: string }) {
  const { data } = useRead("wish.show", { of: p.subject });
  const astray = useRead("wish.astray", {}, data?.trouble === "changed").data;
  if (!data?.trouble) return null;
  // Whoever changed it knows what they want, and whoever works on it knows too.
  if (astray?.items.some((i) => i.about === p.subject && i.told))
    return (
      <Side title={troubles().changed}>
        <p className="muted">{t("Its agent was told of it while it works.")}</p>
      </Side>
    );
  return (
    <Side title={troubles()[data.trouble]}>
      <div className="wish-trouble">
        <StatusMark mark="warn" tone="wait">
          {data.trouble === "unasked" ? t("As far as the record shows, no person, ticket or goal is behind it.") : data.trouble === "changed" ? t("The work began before that. Someone should say whether it still fits.") : t("Someone should say whether it is still wanted.")}
        </StatusMark>
        {data.because && data.because !== p.subject && <Reference subject={data.because} />}
        <Act op="wish.want" input={{ of: p.subject }} {...(data.trouble === "changed" ? { label: t("It still fits") } : {})} />
      </div>
    </Side>
  );
}

export function Wish(p: { subject: string }) {
  const { data } = useRead("wish.show", { of: p.subject });
  // What a person made themselves is their own wish, and the page says who made it.
  if (!data || (data.steps.length < 2 && !data.trouble && data.end === "person")) return null;
  const said: Partial<Record<typeof data.end, string>> = {
    agent: t("As far as the record shows, nobody asked for this."),
    gone: t("The record of who asked for this is not complete any more."),
  };
  // Whoever wanted it comes first. How it came from there to here is in the way if nothing is wrong.
  const fine = !data.trouble && data.end === "person";
  const [first, ...later] = data.steps;
  // The ticket is in the trace right below.
  const serves = data.serves.filter((s) => !fine || !s.about.startsWith("ticket:"));
  const step = (s: WishStep) => <Step key={`${s.about ?? ""} ${s.what}`} step={s} here={s === data.steps.at(-1)} />;
  return (
    <Side title={t("Whose wish this is")}>
      {!data.trouble && said[data.end] && <p className="muted">{said[data.end]}</p>}
      <ol className="trace" aria-label={t("From who wanted it to this")}>
        {fine && first ? step(first) : data.steps.map(step)}
      </ol>
      {fine && later.length > 0 && (
        <details className="wish-later">
          <summary className="muted">{plural(later.length, { one: "{n} step from there to this", other: "{n} steps from there to this" })}</summary>
          <ol className="trace">{later.map(step)}</ol>
        </details>
      )}
      {data.end !== "person" && data.accountable && (
        <p className="muted">
          {t("Who answers for it:")} <SubjectName subject={data.accountable} />
          {data.accountable_now && (
            <>
              {" "}
              {t("Now:")} <SubjectName subject={data.accountable_now} />
            </>
          )}
        </p>
      )}
      {serves.length > 0 && (
        <ul className="wish-serves" aria-label={t("What it is for")}>
          {serves.map((s) => (
            <li key={s.about}>
              <Reference subject={s.about} />
            </li>
          ))}
        </ul>
      )}
    </Side>
  );
}
