// What someone who opens a pull request said about it themselves, what is new since then, and which
// review waits for them next (PR-5). Without it, approving would leave the page as it was.
import { ArrowRight } from "lucide-react";
import { Link, useNavigate, useSearchParams } from "react-router";
import { useAll } from "../../api/client";
import type { Listed, Review, Verdict } from "../../api/ops.gen";
import { t } from "../../text";
import { Keys, Said, StatusMark, Time, useCommand } from "../../ui";
import { home, isMember, tabOf, verdicts } from "./state";
import type { Detail } from "./types";

/** The last thing they said about it that still counts. */
export const ownReview = (d: Detail, me: string | undefined): Review | undefined => d.reviews.findLast((r) => r.by.member === me && !r.set_aside);
/** They judged what it is now. */
export function judged(d: Detail, me: string | undefined): boolean {
  const own = d.reviews.findLast((r) => r.by.member === me && !r.set_aside && r.verdict !== "comment");
  return own?.version === d.pull.versions;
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
  if (!own || pull.state !== "open") return null;
  const old = own.version < pull.versions;
  const { mark, tone } = verdicts[own.verdict];
  return (
    <div className="pulls-own" role="status">
      <StatusMark {...(old ? { mark: "warn" as const, tone: "wait" as const } : { mark, ...(tone ? { tone } : {}) })}>{old ? news[own.verdict] : saids[own.verdict]}</StatusMark>
      <span className="muted small">
        <Time at={own.at} />
      </span>
      {own.verdict === "request_changes" && own.text && <Said text={own.text} />}
      {!old && own.verdict === "approve" && access === "read" && <span className="muted">{t("It does not count toward the rules, because you cannot write in this repository.")}</span>}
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

/** All that waits for someone's review, from what waited longest, and since when each does. */
export function useWaiting(me: string, repo?: string | null) {
  // When they were asked, or else when it was proposed.
  const since = (x: Listed): number => x.pull.reviewers.find((r) => isMember(r.who) && r.who.member === me)?.at ?? x.pull.created_at;
  // The newest come first from the server. A verdict takes one off, so the list stays short.
  const all = useAll("pulls.list", { reviewer: { member: me }, ...(repo ? { repo } : {}) });
  const read = all.data ? { ...all, data: { ...all.data, items: [...all.data.items].sort((a, b) => since(a) - since(b)) } } : all;
  return { read: read as typeof all, since };
}

/** The review that waited longest for them, so that nobody goes back to the list between two. */
export function NextReview(p: { after: number; me: string; primary: boolean }) {
  const go = useNavigate();
  const next = useWaiting(p.me).read.data?.items.find((x) => x.pull.id !== p.after);
  useCommand(next ? { id: "next-review", name: t("Next review"), keys: "n", run: () => void go(home(next.pull.id)) } : null);
  if (!next) return null;
  return (
    <Link className={p.primary ? "button primary" : "button"} to={home(next.pull.id)} title={next.pull.title} aria-keyshortcuts="n">
      {t("Next review")} {p.primary ? <Keys keys="n" seen /> : <ArrowRight className="flip" aria-hidden="true" />}
    </Link>
  );
}
