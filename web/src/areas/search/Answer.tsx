// The answer to a question, with its sources beside every statement (NAV-6). It fills in by
// itself while it is being looked for.
import { MessageCircleQuestion, Search as SearchIcon } from "lucide-react";
import { useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { type Refused, useAct, useRead } from "../../api/client";
import type { Ops } from "../../api/ops.gen";
import { fromServer, t } from "../../text";
import { Loaded, Notice, Page, Reference, RefusalText, Section, StatusMark, Time } from "../../ui";
import "./search.css";

type AnswerOut = Ops["search.answer"]["output"];

/** `about` is the object that is on screen, if there is one. `then` is called once the question has arrived. */
type Asked = { about?: string | undefined; then?: () => void };
/** Asks what was typed, and goes to the answer. */
export function useAsking(): { ask: (question: string, more?: Asked) => void; busy: boolean; error: Refused | null } {
  const act = useAct("search.ask");
  const go = useNavigate();
  const ask = (question: string, { about, then }: Asked = {}) => {
    if (act.isPending) return;
    const onSuccess = (a: { id: string }) => {
      then?.();
      void go(`/search/ask/${a.id}`);
    };
    act.mutate({ question, ...(about ? { about } : {}) }, { onSuccess });
  };
  return { ask, busy: act.isPending, error: act.error };
}

function Told(p: { of: AnswerOut }) {
  const { of } = p;
  const [near, setNear] = useState<number | null>(null);
  if (of.answer.length === 0)
    return (
      <Notice title={t("You cannot read what this answer rests on any more")} icon={MessageCircleQuestion}>
        <p>{t("Ask again to get an answer from what you can read now.")}</p>
      </Notice>
    );
  return (
    <>
      <div className="answer" aria-live="polite">
        {of.answer.map((part) => (
          <p key={part.text}>
            <span dir="auto">{part.text}</span>
            {part.sources.map((s) => (
              <a key={s} className="answer-mark" href={`#source-${s + 1}`} onPointerEnter={() => setNear(s)} onPointerLeave={() => setNear(null)} onFocus={() => setNear(s)} onBlur={() => setNear(null)}>
                <span className="unseen">{t("Source")} </span>
                {s + 1}
              </a>
            ))}
          </p>
        ))}
      </div>
      {of.withheld && <p className="muted">{t("Parts of this answer are left out, because you cannot read what they rest on any more.")}</p>}
      <Section title={t("Sources")}>
        <ol className="answer-sources">
          {of.sources.map((s, i) => (
            <li key={s.about} id={`source-${i + 1}`} data-near={near === i || undefined}>
              <Reference subject={s.about} />
            </li>
          ))}
        </ol>
      </Section>
      <p className="muted small">{t("A model wrote this from these sources, and can be wrong. Open a source to be sure.")}</p>
    </>
  );
}

function Looking(p: { of: AnswerOut }) {
  return (
    <div className="answer-looking" role="status">
      <StatusMark mark="half" tone="active">
        {t("Looking for the answer")}
      </StatusMark>
      {p.of.searches.length > 0 && (
        <p className="muted">
          {t("Searched for")}{" "}
          {p.of.searches.map((s) => (
            <bdi key={s} className="tag">
              {s}
            </bdi>
          ))}
        </p>
      )}
    </div>
  );
}

function State(p: { of: AnswerOut }) {
  const { of } = p;
  const again = useAsking();
  if (of.state === "looking") return <Looking of={of} />;
  if (of.state === "answered") return <Told of={of} />;
  const isMissing = of.state === "not_in_sources";
  return (
    <Notice title={isMissing ? t("What you can read does not answer this") : t("There is no answer this time")} icon={isMissing ? SearchIcon : MessageCircleQuestion}>
      {typeof of.state === "object" && <p>{fromServer(of.state.failed)}</p>}
      {isMissing && of.searches.length > 0 && (
        <p>
          {t("Searched for")}{" "}
          {of.searches.map((s) => (
            <bdi key={s} className="tag">
              {s}
            </bdi>
          ))}
        </p>
      )}
      <button type="button" className="button" aria-busy={again.busy} onClick={() => again.ask(of.question, { about: of.about ?? undefined })}>
        {t("Ask again")}
      </button>
      <RefusalText error={again.error} />
    </Notice>
  );
}

export function Answer() {
  const { id = "" } = useParams();
  const read = useRead("search.answer", { question: id });
  return (
    <Page title={read.data?.question ?? t("Question")} crumbs={[{ name: t("Search"), to: "/search" }]}>
      <Loaded read={read}>
        {(of) => (
          <div className="answered">
            {of.about && (
              <p className="muted">
                {t("Asked about")} <Reference subject={of.about} />
              </p>
            )}
            <State of={of} />
          </div>
        )}
      </Loaded>
    </Page>
  );
}

/** What someone asked before. */
export function Before() {
  const read = useRead("search.questions", {});
  return (
    <Loaded read={read}>
      {({ items }) =>
        items.length > 0 && (
          <Section title={t("Your questions")}>
            <ul className="asked-before">
              {items.slice(0, 8).map((q) => (
                <li key={q.id}>
                  <Link to={`/search/ask/${q.id}`}>
                    <bdi>{q.question}</bdi>
                  </Link>{" "}
                  <span className="muted small">
                    <Time at={q.at} />
                  </span>
                </li>
              ))}
            </ul>
          </Section>
        )
      }
    </Loaded>
  );
}
