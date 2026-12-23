// Settling what two branches changed in ways that do not go together (PR-13).
import { Fragment, useState } from "react";
import { useNavigate, useParams } from "react-router";
import { useAct, useRead } from "../../api/client";
import type { Choice, ConflictPart, ConflictWhy, Ops, PullConflict, PullRequest } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { By, CodeSnippet, Loaded, Notice, Page, Reference, RefusalText, Section, StatusMark } from "../../ui";
import { HandOver } from "./Requests";
import { crumbs } from "./Pull";
import { home } from "./state";

const reasons: Record<ConflictWhy, string> = {
  lines: t("Both changed the same lines."),
  not_text: t("Both changed it, and it is not text that can be compared here."),
  deleted_here: t("This pull request deletes it, and the target branch changed it."),
  deleted_there: t("The target branch deleted it, and this pull request changes it."),
  moved_apart: t("Each moved it somewhere else."),
  in_the_way: t("A file would be where something else is."),
  kind: t("Each turned it into something else."),
};
const isOpen = (x: ConflictPart): x is { open: { before: string; here: string; there: string } } => "open" in x;

/** The answer for one place where both changed the same lines. */
type Answer = { how: "here" | "there" | "both" | "own"; text: string };

function Side(p: { title: string; text: string; path: string; chosen: boolean; onPick: () => void }) {
  return (
    <div className="conflict-side" data-chosen={p.chosen}>
      <button type="button" className="button" aria-pressed={p.chosen} onClick={p.onPick}>
        {p.title}
      </button>
      {p.text ? <CodeSnippet text={p.text} language={p.path} /> : <p className="nothing">{t("Nothing: the lines are taken out.")}</p>}
    </div>
  );
}

function OneFile(p: { file: PullConflict; pull: PullRequest; answer: Choice | undefined; onAnswer: (c: Choice | undefined) => void }) {
  const { file, pull } = p;
  const [answers, setAnswers] = useState<Record<number, Answer>>({});
  const open = file.parts.map((x, i) => (isOpen(x) ? i : -1)).filter((i) => i >= 0);
  const choose = (i: number, a: Answer) => {
    const all = { ...answers, [i]: a };
    setAnswers(all);
    p.onAnswer(open.every((n) => all[n]) ? { text: file.parts.map((x, n) => (isOpen(x) ? (all[n]?.text ?? "") : x.same)).join("") } : undefined);
  };
  const whole = file.parts.length === 0;
  return (
    <section className="conflict">
      <header>
        <h2 className="mono" dir="ltr">
          {file.path}
        </h2>
        {p.answer ? (
          <StatusMark mark="done" tone="good">
            {t("Settled")}
          </StatusMark>
        ) : (
          <StatusMark mark="failed" tone="bad">
            {file.simple ? t("Needs your answer") : t("Cannot be settled here")}
          </StatusMark>
        )}
      </header>
      <p>{reasons[file.why]}</p>
      {file.causes.length > 0 && (
        <ul className="causes">
          {file.causes.map((c) => (
            <li key={c.pull}>
              {t("Changed on {branch} by", { branch: pull.into })} <Reference subject={`pull:${c.pull}`} plain /> <By of={c.by} />
            </li>
          ))}
        </ul>
      )}
      {whole && file.simple && (
        <div className="actions">
          <button type="button" className="button" aria-pressed={p.answer === "here"} onClick={() => p.onAnswer("here")}>
            {file.why === "deleted_here" ? t("Delete it, as here") : t("Keep it as this pull request has it")}
          </button>
          <button type="button" className="button" aria-pressed={p.answer === "there"} onClick={() => p.onAnswer("there")}>
            {file.why === "deleted_there" ? t("Delete it, as on {branch}", { branch: pull.into }) : t("Keep it as {branch} has it", { branch: pull.into })}
          </button>
        </div>
      )}
      {file.parts.map((x, i) => {
        if (!isOpen(x)) {
          const lines = x.same.replace(/\n$/, "").split("\n");
          if (lines.length <= 8) return <CodeSnippet key={i} text={lines.join("\n")} language={file.path} />;
          const [first, last] = [i > 0 ? lines.slice(0, 3) : [], i < file.parts.length - 1 ? lines.slice(-3) : []];
          return (
            <Fragment key={i}>
              {first.length > 0 && <CodeSnippet text={first.join("\n")} language={file.path} />}
              <p className="code-gap">{plural(lines.length - first.length - last.length, { one: "{n} line that both have", other: "{n} lines that both have" })}</p>
              {last.length > 0 && <CodeSnippet text={last.join("\n")} language={file.path} />}
            </Fragment>
          );
        }
        const { here, there } = x.open;
        const a = answers[i];
        const set = (how: Answer["how"], text: string) => choose(i, { how, text });
        return (
          <div key={i} className="conflict-place" role="group" aria-label={t("Place {n} in {path}", { n: open.indexOf(i) + 1, path: file.path })}>
            <div className="conflict-sides">
              <Side title={t("Take this pull request's")} text={here} path={file.path} chosen={a?.how === "here"} onPick={() => set("here", here)} />
              <Side title={t("Take what is on {branch}", { branch: pull.into })} text={there} path={file.path} chosen={a?.how === "there"} onPick={() => set("there", there)} />
            </div>
            <div className="actions">
              <button type="button" className="button" aria-pressed={a?.how === "both"} onClick={() => set("both", there + here)}>
                {t("Take both, one after the other")}
              </button>
              <button type="button" className="button" aria-pressed={a?.how === "own"} onClick={() => set("own", a?.text ?? here)}>
                {t("Write it yourself")}
              </button>
            </div>
            {a?.how === "own" && (
              <div className="field">
                <textarea className="mono" dir="ltr" aria-label={t("What should be here")} rows={Math.min(12, a.text.split("\n").length + 1)} defaultValue={a.text} autoFocus onChange={(e) => set("own", e.target.value === "" || e.target.value.endsWith("\n") ? e.target.value : `${e.target.value}\n`)} />
              </div>
            )}
          </div>
        );
      })}
    </section>
  );
}

function Settle(p: { pull: PullRequest }) {
  const read = useRead("pulls.conflicts", { pull: p.pull.id });
  return (
    <Loaded
      read={read}
      empty={(c) =>
        c.conflicts.length === 0 && (
          <Notice title={t("Nothing to settle")}>
            <p>{t("The two branches go together.")}</p>
          </Notice>
        )
      }
    >
      {/* The answers are about two exact commits. If either branch moves, it starts again. */}
      {(c) => <Answers key={`${c.head}:${c.onto}`} pull={p.pull} out={c} />}
    </Loaded>
  );
}

function Answers(p: { pull: PullRequest; out: Ops["pulls.conflicts"]["output"] }) {
  const { pull } = p;
  const { conflicts, head, onto } = p.out;
  const go = useNavigate();
  const act = useAct("pulls.settle_conflicts");
  const [answers, setAnswers] = useState<Record<string, Choice | undefined>>({});
    const settled = conflicts.filter((c) => answers[c.path]);
    const simple = conflicts.every((c) => c.simple);
    return (
      <div className="conflicts">
        <p className="muted">
          {t("This pull request and {branch} each changed these files. Say what they should have in them. It becomes one commit on {from}, and checks run again.", { branch: pull.into, from: pull.from.branch })}
        </p>
        {!simple && (
          <Notice title={t("Not all of this can be settled here")}>
            <p>{t("Merge the branches with Git on your computer and push the result, or ask an agent to do it.")}</p>
            <HandOver pull={pull.id} about="conflicts" />
          </Notice>
        )}
        {conflicts.map((c) => (
          <OneFile key={c.path} file={c} pull={pull} answer={answers[c.path]} onAnswer={(a) => setAnswers((all) => ({ ...all, [c.path]: a }))} />
        ))}
        <Section title={t("When you are done")}>
          <p className="muted" aria-live="polite">
            {plural(conflicts.length, { one: "{done} of {n} file settled", other: "{done} of {n} files settled" }, { done: settled.length })}
          </p>
          <div className="actions">
            <button
              type="button"
              className="button primary"
              aria-busy={act.isPending}
              disabled={!onto || settled.length < conflicts.length}
              onClick={() =>
                onto &&
                !act.isPending &&
                act.mutate(
                  { pull: pull.id, head, onto, files: conflicts.flatMap((c) => (answers[c.path] ? [{ path: c.path, choice: answers[c.path] as Choice }] : [])) },
                  { onSuccess: () => void go(home(pull.id)) },
                )
              }
            >
              {t("Settle conflicts")}
            </button>
            {simple && <HandOver pull={pull.id} about="conflicts" label={t("Ask an agent instead")} />}
          </div>
          <RefusalText error={act.error} />
        </Section>
      </div>
    );
}

export function Conflicts() {
  const id = Number(useParams().view);
  const read = useRead("pulls.get", { pull: id }, Number.isInteger(id));
  return (
    <Loaded read={read}>
      {({ pull }) => (
        <Page title={t("Settle conflicts")} crumbs={[...crumbs, { name: pull.title, to: home(id) }]}>
          <Settle key={pull.head} pull={pull} />
        </Page>
      )}
    </Loaded>
  );
}
