// The one action that a model worked out from someone's words (NAV-12). It shows exactly what would
// be done, in the words of Plumbline and not of the model, and nothing changes until they press it.
import { Hand } from "lucide-react";
import { useNavigate, useParams } from "react-router";
import { type Refused, useAct, useRead } from "../../api/client";
import type { Ops, SuggestedAction } from "../../api/ops.gen";
import { type OpName, ops } from "../../api/ops.gen";
import { fromServer, t } from "../../text";
import { Act, Given, Loaded, Notice, Page, Reference, RefusalText, StatusMark } from "../../ui";
import { useAsking } from "./Answer";
import "./search.css";

type SuggestionOut = Ops["search.suggestion"]["output"];

/** `about` is the object that is on screen, if there is one. `then` is called once the words have arrived. */
type Telling = { about?: string | undefined; then?: () => void };
/** Has an action worked out from what was typed, and goes to where it is shown. */
export function useTelling(): { tell: (words: string, more?: Telling) => void; busy: boolean; error: Refused | null } {
  const act = useAct("search.suggest");
  const go = useNavigate();
  const tell = (words: string, { about, then }: Telling = {}) => {
    if (act.isPending) return;
    const onSuccess = (s: { id: string }) => {
      then?.();
      void go(`/search/do/${s.id}`);
    };
    act.mutate({ words, ...(about ? { about } : {}) }, { onSuccess });
  };
  return { tell, busy: act.isPending, error: act.error };
}

/** `known` leaves out what the input names already, with a link. */
function Touches(p: { action: SuggestedAction; title: string; known?: boolean }) {
  const isKnown = (about: string) => p.known === true && p.action.names.some((n) => n.about === about);
  const things = p.action.touches.filter((x) => !isKnown(x.about) && !x.about.startsWith("team:") && !x.about.startsWith("channel:"));
  if (things.length === 0) return null;
  return (
    <div>
      <p className="muted">{p.title}</p>
      <ul className="search-touches">
        {things.map((x) => (
          <li key={x.about}>
            <Reference subject={x.about} />
          </li>
        ))}
      </ul>
    </div>
  );
}

function Ready(p: { of: SuggestionOut; action: SuggestedAction }) {
  const { action, of } = p;
  if (!(action.op in ops)) return null;
  const op = action.op as OpName;
  return (
    <div className="search-suggested">
      <h2>{t(ops[op].title)}</h2>
      <p>{t(ops[op].about)}</p>
      <Given input={action.input as Record<string, unknown>} names={action.names} />
      <Touches action={action} title={t("It also changes")} known />
      {action.happens.length > 0 && (
        <div>
          <p className="muted">{t("The record will say:")}</p>
          <ul>
            {action.happens.map((h) => (
              <li key={h}>{fromServer(h)}</li>
            ))}
          </ul>
        </div>
      )}
      <Act op={op} input={action.input as Ops[OpName]["input"]} expect={action.expect ?? undefined} asKey={`suggestion:${of.id}`} suggestion={of.id} primary />
      <p className="muted small">{t("A model chose this from your words, and can be wrong. Nothing has changed yet. The record will say that a model suggested it.")}</p>
    </div>
  );
}

function State(p: { of: SuggestionOut }) {
  const { of } = p;
  const again = useTelling();
  const asking = useAsking();
  if (of.state === "looking")
    return (
      <div role="status">
        <StatusMark mark="half" tone="active">
          {t("Working out what you mean")}
        </StatusMark>
      </div>
    );
  if (of.action && of.state === "ready") return <Ready of={of} action={of.action} />;
  if (of.action && of.state === "done")
    return (
      <div className="search-suggested">
        <Notice title={t("{action}: done", { action: t(ops[of.action.op as OpName]?.title ?? of.action.title) })}>
          <Touches action={of.action} title={t("Go to")} />
        </Notice>
      </div>
    );
  return (
    <Notice title={t("There is nothing to do from these words")} icon={Hand}>
      {typeof of.state === "object" && <p>{fromServer(of.state.cannot)}</p>}
      <p className="search-ask">
        <button type="button" className="button" aria-busy={again.busy} onClick={() => again.tell(of.words, { about: of.about ?? undefined })}>
          {t("Try again")}
        </button>
        <button type="button" className="button" aria-busy={asking.busy} onClick={() => asking.ask(of.words, { about: of.about ?? undefined })}>
          {t("Ask it as a question")}
        </button>
      </p>
      <RefusalText error={again.error ?? asking.error} />
    </Notice>
  );
}

export function Suggestion() {
  const { id = "" } = useParams();
  const read = useRead("search.suggestion", { suggestion: id });
  return (
    <Page title={read.data?.words ?? t("What you want done")} crumbs={[{ name: t("Search"), to: "/search" }]}>
      <Loaded read={read}>
        {(of) => (
          <div className="answered">
            {of.about && (
              <p className="muted">
                {t("Said while looking at")} <Reference subject={of.about} />
              </p>
            )}
            <State of={of} />
          </div>
        )}
      </Loaded>
    </Page>
  );
}
