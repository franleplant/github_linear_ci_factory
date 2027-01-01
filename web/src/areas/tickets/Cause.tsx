// On the page of a fault: which version brought it to people, which change in it is the likely one, and
// what takes it back.
import { Undo2 } from "lucide-react";
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { Suspect, WentOut } from "../../api/ops.gen";
import { list, number, plural, rich, t } from "../../text";
import { CorrectForGood } from "../agents/Corrections";
import { Act, By, FormButton, Reference, Section, StatusMark, TextField, Time, Who, useMembers } from "../../ui";
import { Revert, SameGuess } from "../pulls/Since";
import { isClosed } from "./state";
import type { Ticket } from "./types";

/** More that are as likely as the first are not singled out. */
const LIKELY = 3;
const idOf = (s: Suspect): number => Number(s.pull.slice("pull:".length));

/** Without links where it is part of something to press. */
function When(p: { of: WentOut; plain?: boolean }) {
  const { target, tag, repo, release, deployment, at, went_back } = p.of;
  const when = <Time at={at} />;
  const to = (address: string, name: string) => (p.plain ? <bdi>{name}</bdi> : <Link to={address} dir="auto">{name}</Link>);
  const version = tag && to(`/at/release:${repo}/${release}`, tag);
  if (!target) return rich("Released in {version} {when}", { version, when });
  const where = to(`/at/deployment:${deployment}`, target);
  if (went_back) return rich("Went to {where} {when}, and back since", { where, when });
  return version ? rich("Went to {where} {when}, in {version}", { where, when, version }) : rich("Went to {where} {when}", { where, when });
}
/** Where nothing is deployed or released from here, nobody knows when people got it. */
const onlyMerged = (w: WentOut): boolean => !w.target && !w.tag;
function LetIn(p: { of: Suspect }) {
  const { let_in_by, merged_at } = p.of;
  return let_in_by && merged_at != null ? <span>{rich("{who} let it in {when}", { who: <By of={let_in_by} />, when: <Time at={merged_at} /> })}</span> : null;
}
/** What nobody had said is often what was wrong. The one that has to do with the ticket comes first. */
function Assumed(p: { of: Suspect }) {
  const [first] = p.of.assumed ?? [];
  return first ? <p className="cause-assumed">{rich("It assumed: {guess}", { guess: <bdi>{first}</bdi> })}</p> : null;
}
function Why(p: { of: Suspect }) {
  const { words, critical = [] } = p.of;
  return (
    <>
      {words.length > 0 && <span>{rich("Both speak of {words}.", { words: <bdi>{list(words)}</bdi> })}</span>}
      {critical.map((c) => (
        <span key={c.path} className="cause-critical">
          {c.reason ? rich("{path}: {reason}", { path: <bdi className="mono">{c.path}</bdi>, reason: <bdi>{c.reason}</bdi> }) : rich("{path} decides what runs by itself", { path: <bdi className="mono">{c.path}</bdi> })}
        </span>
      ))}
    </>
  );
}
function Change(p: { of: Suspect }) {
  return (
    <>
      <Reference subject={p.of.pull} plain />
      {p.of.by && <Who id={p.of.by.member} />}
    </>
  );
}
function TakeBack(p: { of: Suspect; ticket: Ticket }) {
  const { of: s, ticket: x } = p;
  if (s.revert)
    return (
      <span className="finger">
        <StatusMark mark={s.taken_back ? "done" : "half"} tone={s.taken_back ? "good" : "wait"}>
          <Link to={`/pulls/${s.revert.slice("pull:".length)}`}>{s.taken_back ? t("Taken back") : t("Being taken back")}</Link>
        </StatusMark>
      </span>
    );
  return s.can_revert && !isClosed(x.category) ? <Revert pull={idOf(s)} why={{ ticket: x.id, reason: x.title, customers: x.wanted ?? 0 }} /> : null;
}
/** The quickest way to end it: everything that went out goes back, and the repair can wait. */
function GoBack(p: { of: WentOut; why: string }) {
  const { deployment, changes } = p.of;
  if (!deployment) return null;
  return (
    <FormButton op="deployments.roll_back" short={t("Roll back")} submit={t("Roll back")} icon={<Undo2 aria-hidden="true" />} input={(form) => ({ deployment, why: String(form.get("why")) })}>
      <p className="muted">{plural(changes.length, { one: "People get the version before it again. The change stays in the code until it is reverted.", other: "People get the version before it again, without any of its {n} changes. They stay in the code until they are reverted." })}</p>
      <TextField name="why" label={t("Reason")} rows={2} required autoFocus defaultValue={p.why} />
    </FormButton>
  );
}
function Others(p: { of: WentOut; without: Suspect[]; ticket: string; canName: boolean; alone: boolean }) {
  const rest = p.of.changes.filter((c) => !p.without.some((w) => w.pull === c.pull));
  if (rest.length === 0) return null;
  return (
    <details>
      <summary>
        {p.alone ? (
          <>
            {plural(rest.length, { one: "{n} change", other: "{n} changes" })}{" "}
            <span className="cause-when muted small">{onlyMerged(p.of) ? t("merged in the two weeks before") : <When of={p.of} plain />}</span>
          </>
        ) : onlyMerged(p.of) ? (
          plural(rest.length, { one: "{n} other change merged in the two weeks before", other: "{n} other changes merged in the two weeks before" })
        ) : (
          plural(rest.length, { one: "{n} other change went with it", other: "{n} other changes went with it" })
        )}
      </summary>
      <ul className="may-causes">
        {rest.map((c) => (
          <li key={c.pull}>
            <Change of={c} />
            {p.canName && <Act op="tickets.name_cause" label={t("It was this one")} input={{ ticket: p.ticket, pull: idOf(c) }} />}
          </li>
        ))}
      </ul>
    </details>
  );
}

export function WhatBroughtIt(p: { ticket: Ticket }) {
  const { ticket: x } = p;
  const members = useMembers();
  const read = useRead("tickets.causes", { ticket: x.id }).data;
  if (!read) return null;
  const { cause, went_out, can_name } = read;
  if (cause) {
    const { change: s, said_by, said_at } = cause;
    const within = went_out.find((w) => w.changes.some((c) => c.pull === s.pull));
    return (
      <Section title={t("What brought it")} actions={within?.can_go_back && !s.taken_back && !isClosed(x.category) && <GoBack of={within} why={x.title} />}>
        <ul className="may-causes">
          <li>
            <Change of={s} />
            <span className="cause-does">
              {said_by && can_name && !s.revert && !isClosed(x.category) && <Act op="tickets.name_cause" label={t("It was another one")} input={{ ticket: x.id, pull: idOf(s), not: true }} />}
              <TakeBack of={s} ticket={x} />
              {s.revert && s.by && members.get(s.by.member)?.kind === "agent" && <CorrectForGood about={s.pull} />}
            </span>
            <Assumed of={s} />
            <span className="cause-why muted small">
              {within && !onlyMerged(within) ? <span><When of={within} /></span> : <LetIn of={s} />}
              {said_by && <span>{rich("{who} said so {when}", { who: <By of={said_by} />, when: <Time at={said_at ?? 0} /> })}</span>}
            </span>
          </li>
        </ul>
        <SameGuess as={idOf(s)} />
      </Section>
    );
  }
  if (isClosed(x.category) || went_out.length === 0) return null;
  const all = went_out.flatMap((w) => w.changes.map((c) => ({ c, w })));
  const most = Math.max(...all.map(({ c }) => c.words.length));
  const likely = most === 0 ? [] : all.filter(({ c }) => c.words.length === most).slice(0, LIKELY);
  // That something merged lately is true of every ticket. Without a hint it is one click away.
  const only = likely.length === 0 && went_out.every(onlyMerged);
  const back = (likely[0]?.w ?? went_out[0])?.can_go_back ? (likely[0]?.w ?? went_out[0]) : undefined;
  return (
    <Section title={t("What may have brought it")} actions={back && <GoBack of={back} why={x.title} />} {...(only ? { folded: true, note: number(all.length) } : {})}>
      {likely.length === 0 && <p className="muted">{t("None of what went out or merged before this was reported speaks of the same. Look through it if this is new.")}</p>}
      {likely.length > 0 && (
        <ul className="may-causes">
          {likely.map(({ c, w }) => (
            <li key={`${c.pull}/${w.at}`}>
              <Change of={c} />
              <span className="cause-does">
                {can_name && <Act op="tickets.name_cause" label={t("It was this one")} input={{ ticket: x.id, pull: idOf(c) }} />}
                <TakeBack of={c} ticket={x} />
              </span>
              <Assumed of={c} />
              <span className="cause-why muted small">
                {onlyMerged(w) ? <LetIn of={c} /> : <span><When of={w} /></span>}
                <Why of={c} />
              </span>
            </li>
          ))}
        </ul>
      )}
      {went_out.map((w) => (
        <Others key={w.deployment ?? w.release ?? w.repo} of={w} without={likely.map((l) => l.c)} ticket={x.id} canName={can_name} alone={!likely.some((l) => l.w === w)} />
      ))}
    </Section>
  );
}
