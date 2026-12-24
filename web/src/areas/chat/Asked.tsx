// The open questions about an object, first on its page: work that waits for a person says so there.
import { Link } from "react-router";
import { useAll, useRead } from "../../api/client";
import { t } from "../../text";
import { StatusMark, useNames } from "../../ui";
import { excerpt } from "./parts";

/** Goes to the question where it is shown on this page, and to its first option. False if it is not shown. */
function goThere(id: string): boolean {
  const shown = document.querySelector<HTMLElement>(`[data-decision="${CSS.escape(id)}"]`);
  shown?.scrollIntoView({ block: "center" });
  shown?.querySelector<HTMLElement>("button.choice")?.focus({ preventScroll: true });
  return shown !== null;
}

/** Answering stays in one place, which is the question itself. */
export function AskedAbout(p: { subject: string }) {
  const open = useAll("decisions.list", { about: p.subject }).data?.items.filter((x) => x.decision.state === "open") ?? [];
  const me = useRead("access.me", {}).data?.id;
  const name = useNames();
  if (open.length === 0) return null;
  return (
    <ul className="asked-about" aria-label={t("Questions it waits on")}>
      {open.map(({ decision: d, can_answer }) => {
        const mine = me !== undefined && (d.ask.includes(me) || (d.ask.length === 0 && can_answer));
        return (
          <li key={d.id}>
            <div>
              <StatusMark mark="paused" tone="wait">
                {mine ? t("Waits for your answer") : d.ask.length > 0 ? t("Waits for an answer from {names}", { names: d.ask.map(name).join(", ") }) : t("Waits for an answer")}
              </StatusMark>
              <p dir="auto">{excerpt(d.question)}</p>
            </div>
            <Link className={mine ? "button primary" : "button"} to={`/chat/d/${d.id}`} onClick={(e) => goThere(d.id) && e.preventDefault()}>
              {mine ? t("Answer") : t("Look at the question")}
            </Link>
          </li>
        );
      })}
    </ul>
  );
}
