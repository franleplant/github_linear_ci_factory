// Nobody may want this change any more, such as because its ticket was cancelled. Whoever can write here says what
// becomes of it (NAV-15).
import { fromServer, t } from "../../text";
import { Act, StatusMark } from "../../ui";
import { isFinished } from "./state";
import type { Detail } from "./types";

export function LeftOver(p: { detail: Detail }) {
  const { pull, left_over: left, access } = p.detail;
  if (!left || isFinished(pull)) return null;
  return (
    <section className="pulls-left" aria-label={t("Is it still wanted?")}>
      <StatusMark mark="warn" tone="wait">
        {fromServer(left.what)}
      </StatusMark>
      {access !== "read" && (
        <div>
          <Act op="pulls.close" input={{ pull: pull.id }} label={t("Close it")} />
          {left.into ? <Act op="pulls.edit" input={{ pull: pull.id, into: left.into }} label={t("Have it go into {branch}", { branch: left.into })} /> : <Act op="wish.want" input={{ of: `pull:${pull.id}` }} label={t("Keep it")} />}
        </div>
      )}
    </section>
  );
}
