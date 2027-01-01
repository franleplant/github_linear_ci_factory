// Something that agents took for granted and that is wrong: saying once what is right, for all that rests on it,
// and seeing what came of each.
import { useState } from "react";
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { BeliefCame, BeliefStage, CorrectionChoice, CorrectionOut, RestsOnIt } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Dialog, Form, Loaded, Reference, Section, SelectField, StatusMark, TextField, toast, useMembers, useTeams, Who } from "../../ui";

const order: BeliefStage[] = ["merged", "open", "at_work", "remembered"];
/** What happens to it once someone says what is right. */
function happens(stage: BeliefStage): string {
  switch (stage) {
    case "merged":
      return t("Merged. Its agent repairs it");
    case "open":
      return t("Waits for review. Goes back to its author");
    case "at_work":
      return t("An agent is on it, and is told");
    case "remembered":
      return t("Remembers it, and will remember this instead");
  }
}

/** Words can be alike and mean something else, so whoever decides reads them. */
const inOtherWords = (x: RestsOnIt, guess: string) => [x.said ?? guess, ...(x.also_said ?? [])].filter((said) => said.trim() !== guess.trim());

/** Ticked from the start, because all of it rests on what is wrong. */
function Resting(p: { guess: string; items: RestsOnIt[]; off: string[]; onOff: (off: string[]) => void; first?: string }) {
  const { items, off } = p;
  const names = useMembers();
  return (
    <fieldset className="beliefs">
      <legend className="unseen">{t("What rests on it")}</legend>
      {order.map((stage) => {
        const all = items.filter((x) => x.stage === stage);
        if (all.length === 0) return null;
        return (
          <div key={stage} className="belief-stage">
            <p className="muted small">{happens(stage)}</p>
            {all.map((x) => (
              <div key={x.about} className="belief">
                <input
                  type="checkbox"
                  id={`rests-${x.about}`}
                  disabled={x.cannot === true}
                  checked={!x.cannot && !off.includes(x.about)}
                  onChange={(e) => p.onOff(e.target.checked ? off.filter((a) => a !== x.about) : [...off, x.about])}
                />
                <label htmlFor={`rests-${x.about}`}>
                  <bdi>{x.title}</bdi>
                  {x.stage !== "remembered" && <span className="muted"> · {names.get(x.who)?.name}</span>}
                  {x.cannot && <span className="muted"> · {t("you cannot change this")}</span>}
                  {inOtherWords(x, p.guess).map((said) => (
                    <q key={said} className="muted small" dir="auto">{said}</q>
                  ))}
                  {x.shows && !x.cannot && <span className="belief-shows muted small">{t("Shows its words to everyone who can read the pull request.")}</span>}
                </label>
                {x.about !== p.first && (
                  <Link to={`/at/${x.about}`} className="small" aria-label={t("Open {title}", { title: x.title })}>
                    {t("Open")}
                  </Link>
                )}
              </div>
            ))}
          </div>
        );
      })}
    </fieldset>
  );
}
const chosen = (items: RestsOnIt[], off: string[]) => items.filter((x) => !x.cannot && !off.includes(x.about)).map((x) => x.about);

function More(p: { unseen: boolean; cut: boolean }) {
  if (!p.unseen && !p.cut) return null;
  return <p className="muted small">{p.unseen ? t("More that you cannot see rests on it.") : t("There is more than was looked through.")}</p>;
}

const later = "later";
/** Those who begin later should not begin on it again, so the widest place that one may decide comes first. */
function useKeep(choices: CorrectionChoice[]): { value: string; name: string }[] {
  const teams = useTeams();
  const rank = (c: CorrectionChoice) => (c.at === "team" ? 0 : c.at === "everyone" ? 1 : typeof c.at === "object" ? 2 : c.at === "memory" ? 3 : 4);
  const name = (c: CorrectionChoice) => {
    if (c.at === "team") return t("All agents of {team}", { team: teams.get(c.team ?? "") ?? "" });
    if (c.at === "everyone") return t("All agents");
    if (c.at === "memory" || c.at === "instructions") return c.at === "memory" ? t("Only this agent, in what it remembers") : t("Only this agent, in its instructions");
    return "guidance" in c.at ? t("All in this repository, once a pull request merges") : t("A rule");
  };
  const may = choices.filter((c) => c.may).sort((a, b) => rank(a) - rank(b));
  return [...may.map((c) => ({ value: JSON.stringify([c.at, c.team ?? null]), name: name(c) })), { value: later, name: t("Nobody for now") }];
}

/** Says what holds instead of a guess: for this work, and for all else that rests on the same. */
export function SetRight(p: { about: string; pull: number; /** It can still go back to its author. */ open: boolean; guess: string; /** As `pulls.settle_assumption` names it. */ what: { n: number } | { said: string } }) {
  const [open, setOpen] = useState(false);
  const close = () => setOpen(false);
  return (
    <>
      <button type="button" className="button" aria-haspopup="dialog" onClick={() => setOpen(true)}>
        {t("Correct it")}
      </button>
      <Dialog open={open} label={t("Correct it")} onClose={close}>
        <Right {...p} onClose={close} />
      </Dialog>
    </>
  );
}
function Right(p: Parameters<typeof SetRight>[0] & { onClose: () => void }) {
  const read = useRead("corrections.same_belief", { about: p.about, guess: p.guess });
  return (
    <Loaded read={read}>
      {(x) =>
        p.open && x.items.every((i) => i.about === p.about) && !x.unseen ? (
          <Form op="pulls.settle_assumption" submit={t("Send back to the author")} input={(form) => ({ pull: p.pull, ...p.what, correction: String(form.get("correction")) })} onCancel={p.onClose} onDone={p.onClose}>
            <TextField name="correction" label={t("What holds instead")} hint={t("The ticket then asks for this, and evidence has to show it.")} required autoFocus rows={3} />
          </Form>
        ) : (
          <Everywhere {...p} items={x.items} choices={x.choices} unseen={x.unseen} cut={x.cut} />
        )
      }
    </Loaded>
  );
}
function Everywhere(p: Parameters<typeof Right>[0] & { items: RestsOnIt[]; choices: CorrectionChoice[]; unseen: boolean; cut: boolean }) {
  const [off, setOff] = useState<string[]>([]);
  const keep = useKeep(p.choices);
  const work = chosen(p.items, off);
  return (
    <Form
      op="corrections.set_right"
      // It writes a new correction. What someone else put right meanwhile is refused.
      editing={undefined}
      submit={work.length === 0 ? t("Write it down") : plural(work.length, { one: "Put {n} right", other: "Put {n} right" })}
      input={(form) => {
        const at = String(form.get("keep"));
        const [place, team] = at === later ? [null, null] : JSON.parse(at);
        return { about: p.about, guess: p.guess, text: String(form.get("text")), work, keep: place, team };
      }}
      onCancel={p.onClose}
      onDone={(c) => {
        p.onClose();
        toast({ text: t("Said. Its page shows what comes of it."), to: `/agents/correction/${c.id}` });
      }}
    >
      <p>
        <s dir="auto">{p.guess}</s>
      </p>
      <TextField name="text" label={t("What holds instead")} hint={t("Agents read exactly this.")} rows={2} maxLength={1000} required autoFocus />
      <Resting guess={p.guess} items={p.items} off={off} onOff={setOff} first={p.about} />
      <More unseen={p.unseen} cut={p.cut} />
      <SelectField name="keep" label={t("Who hears it before they begin from now on")} options={keep} />
    </Form>
  );
}

function Came(p: { of: RestsOnIt }) {
  const { came, stage } = p.of;
  const text: Record<BeliefCame, string> = {
    told: stage === "merged" ? t("To be repaired") : stage === "open" ? t("Sent back") : t("Told"),
    at_it: stage === "merged" ? t("Being repaired") : stage === "open" ? t("New commits came") : t("Heard it"),
    done: stage === "merged" ? t("Repaired") : stage === "remembered" ? t("Remembers this now") : t("Done"),
    dropped: stage === "remembered" ? t("Does not remember it any more") : t("Given up"),
  };
  if (!came) return null;
  return came === "done" ? (
    <StatusMark mark="done" tone="good">{text[came]}</StatusMark>
  ) : came === "dropped" ? (
    <StatusMark mark="empty">{text[came]}</StatusMark>
  ) : (
    <StatusMark mark={came === "at_it" ? "half" : "paused"} tone="wait">{text[came]}</StatusMark>
  );
}

/** On the page of the correction: what came of each, and what rests on the guess and nobody put right. */
export function WhatRestedOnIt(p: { of: CorrectionOut }) {
  const { id, guess, text } = p.of;
  const read = useRead("corrections.same_belief", { correction: id }, guess != null);
  const [off, setOff] = useState<string[]>([]);
  const x = read.data;
  if (!x || guess == null) return null;
  const said = x.items.filter((i) => i.came);
  const left = x.items.filter((i) => !i.came);
  const work = chosen(left, off);
  const done = said.filter((i) => i.came === "done" || i.came === "dropped").length;
  return (
    <>
      {left.length > 0 && (
        <Section title={said.length > 0 ? t("Still rests on it") : t("What rests on it")}>
          <Form op="corrections.set_right" editing={undefined} submit={plural(work.length, { one: "Put {n} right", other: "Put {n} right" })} input={() => ({ correction: id, text, work })} onDone={() => setOff([])}>
            <Resting guess={guess} items={left} off={off} onOff={setOff} />
          </Form>
        </Section>
      )}
      {said.length > 0 && (
        <Section title={t("What came of it")} note={done === said.length ? t("All of it is settled") : t("{n} of {all} settled", { n: done, all: said.length })}>
          <ul className="belief-came">
            {said.map((i) => (
              <li key={i.about}>
                <Came of={i} /> {i.stage === "remembered" ? <Who id={i.who} /> : <Reference subject={i.about} plain />}
                {i.stage !== "remembered" && i.who && <Who id={i.who} />}
                {i.ticket && <Link to={`/at/${i.ticket}`} className="small">{t("Its ticket")}</Link>}
              </li>
            ))}
          </ul>
        </Section>
      )}
      <More unseen={x.unseen} cut={x.cut} />
    </>
  );
}
