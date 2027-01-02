// What someone who opens a pull request said about it themselves, what is new since then, and which
// review waits for them next (PR-5). Without it, approving would leave the page as it was.
import { ArrowRight } from "lucide-react";
import { Link, useNavigate, useSearchParams } from "react-router";
import type { Review, Verdict } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Keys, Said, StatusMark, Time, useCommand } from "../../ui";
import { AskedBefore } from "../agents/Corrections";
import { CameBackWith, GoesOn, isDoubtful } from "./CameBack";
import { useSitting } from "./Sitting";
import { home, tabOf, verdicts } from "./state";
import type { Detail } from "./types";

/** The last thing they said about it that still counts. */
export const ownReview = (d: Detail, me: string | undefined): Review | undefined => d.reviews.findLast((r) => r.by.member === me && !r.set_aside);
/** They judged what it is now. */
export function judged(d: Detail, me: string | undefined): boolean {
  // Saying what has to be different sends it back as well.
  if (d.unsure.some((u) => u.settled?.correction != null && u.settled.head === d.pull.head && u.settled.by.member === me)) return true;
  const own = d.reviews.findLast((r) => r.by.member === me && !r.set_aside && r.verdict !== "comment");
  // Asked to look again, they can say something else, also where nothing is new.
  return own?.version === d.pull.versions && !(own.verdict === "request_changes" && own.answered);
}

const saids: Record<Verdict, string> = {
  approve: t("You approved this"),
  request_changes: t("You asked for changes"),
  comment: t("You reviewed this without a verdict"),
};
const news: Record<Verdict, string> = {
  approve: t("There is something new since you approved it"),
  request_changes: t("There is something new since you asked for changes"),
  comment: t("There is something new since you reviewed it"),
};

export function OwnReview(p: { detail: Detail; me: string | undefined }) {
  const { pull, access } = p.detail;
  const since = Number(useSearchParams()[0].get("since"));
  const own = ownReview(p.detail, p.me);
  const sitting = useSitting(null, own !== undefined);
  if (!own || pull.state !== "open") return null;
  const old = own.version < pull.versions;
  const last = !old && sitting.known && sitting.all.length === 0;
  const { mark, tone } = verdicts[own.verdict];
  const came = p.detail.asked_before;
  const again = own.verdict === "request_changes" && (old || own.answered);
  return (
    <div className="pulls-own" role="status">
      {again && came && isDoubtful(came) ? <CameBackWith of={came} pull={pull.id} /> : <StatusMark {...(old ? { mark: "warn" as const, tone: "wait" as const } : { mark, ...(tone ? { tone } : {}) })}>{old ? news[own.verdict] : saids[own.verdict]}</StatusMark>}
      {own.verdict === "request_changes" && !again && <GoesOn pull={pull.id} review={own.id} />}
      <span className="muted small">
        <Time at={own.at} />
      </span>
      {own.verdict === "request_changes" && own.text && <Said text={own.text} />}
      {!old && !again && own.verdict === "request_changes" && <AskedBefore about={`pull:${pull.id}`} review={own.text} />}
      {!old && own.verdict === "approve" && access === "read" && <span className="muted">{t("It does not count toward the rules, because you cannot write in this repository.")}</span>}
      {last && <span className="muted">{t("Nothing else waits for your review.")}</span>}
      {old &&
        (since === own.version ? (
          <Link className="button" to={tabOf(pull.id, "code")}>
            {t("Show all changes")}
          </Link>
        ) : (
          <Link className="button" to={tabOf(pull.id, "code", `?since=${own.version}`)}>
            {t("Show only what is new")}
          </Link>
        ))}
    </div>
  );
}

/** The next review in the order of the list, so that nobody goes back to it between two, and how many there are. */
export function NextReview(p: { after: number; primary: boolean }) {
  const go = useNavigate();
  const left = useSitting().all.filter((x) => x.pull.id !== p.after);
  const [next] = left;
  useCommand(next ? { id: "next-review", name: t("Next review"), keys: "n", run: () => void go(home(next.pull.id)) } : null);
  if (!next) return null;
  return (
    <Link className={p.primary ? "button primary" : "button"} to={home(next.pull.id)} title={next.pull.title} aria-keyshortcuts="n">
      {t("Next review")} <span className="next-left">{plural(left.length, { one: "{n} left", other: "{n} left" })}</span> {p.primary ? <Keys keys="n" seen /> : <ArrowRight className="flip" aria-hidden="true" />}
    </Link>
  );
}
