import type { ReactNode } from "react";
import { type Happened, type Subject, type Verdict, events } from "../../api/ops.gen";
import { fromServer, rich, t } from "../../text";
import { By, Reference, Who } from "../../ui";
import { Party } from "./state";

type Data = Record<string, unknown>;

/** What happened, in a sentence that calls the pull request "it". `undefined` where another event says it. */
export function sentence(h: Happened): ReactNode | undefined {
  const d = h.event.data as Data;
  const system = h.actor.route === "system";
  const who = <By of={h.actor} />;
  // The event of the merge itself says more.
  if (h.event.kind === "pull.moved" && d.to === "merged") return undefined;
  switch (h.event.kind) {
    case "pull.created":
      return d.draft ? rich("{who} opened it as a draft", { who }) : rich("{who} opened it", { who });
    case "pull.updated":
      return rich("{who} pushed version {n}", { who, n: String(d.version) });
    case "pull.edited":
      return rich("{who} edited it", { who });
    case "pull.unsure_said":
      return rich("{who} said what they were unsure of", { who });
    case "pull.assumption_settled":
      return d.corrected ? rich("{who} corrected something it assumed", { who }) : rich("{who} confirmed something it assumed", { who });
    case "pull.reviewed": {
      const said: Record<Verdict, string> = {
        approve: "{who} approved it",
        request_changes: "{who} asked for changes",
        comment: "{who} reviewed it without a verdict",
      };
      return rich(said[d.verdict as Verdict], { who });
    }
    case "pull.commented":
      // The review that it went out with says it.
      if (d.with_review) return undefined;
      return rich("{who} commented", { who });
    case "pull.thread_settled":
      return d.resolved ? rich("{who} settled a comment", { who }) : rich("{who} opened a comment again", { who });
    case "pull.comment_changed":
      return rich("{who} brought a comment up to date", { who });
    case "pull.comment_promoted":
      return d.promoted ? rich("{who} showed a program's comment to everyone", { who }) : rich("{who} folded a comment away again", { who });
    case "pull.review_set_aside":
      return rich("{who} set a review aside", { who });
    case "pull.accepted":
      return rich("{who} accepted what these commits bring", { who });
    case "pull.retargeted":
      return t("What it built on has merged, so it goes into {branch} now", { branch: String(d.to) });
    case "pull.request_ended":
      return d.state === "answered" ? rich("{who} answered what it was asked", { who }) : t("A request to an agent is over");
    case "pull.tried":
      return t("Git put it together with its target branch, so that checks can run on the result");
    case "pull.review_asked":
      return rich("{who} asked {other} for a review", { who, other: <Party who={d.who as Subject} /> });
    case "pull.merged":
      return d.automatic ? t("It merged by itself, because nothing was missing") : rich("{who} merged it", { who });
    case "pull.reverted":
      return rich("{who} proposed to take it back: {other}", { who, other: <Reference subject={`pull:${String(d.by)}`} plain /> });
    case "pull.handed_over":
      return rich("{who} asked {other} to settle something", { who, other: <Who id={String(d.to)} /> });
    case "spot_check.looked":
      return rich("{who} looked at it afterwards, and said whether it was right to merge", { who });
    case "spot_check.picked":
      return t("It was picked for a person to look at");
    case "pull.needs_work":
      return d.needs_work ? t("Something waits on its author") : t("Nothing waits on its author any more");
    case "pull.auto_merge":
      return d.on ? rich("{who} asked for it to merge once it is ready", { who }) : rich("{who} took back that it merges by itself", { who });
    case "pull.moved": {
      if (d.from === "queued" && d.to === "open") {
        const why = d.reason ? fromServer(String(d.reason)) : "";
        return system ? rich("The merge queue took it out. {why}", { why }) : rich("{who} took it out of the merge queue. {why}", { who, why });
      }
      if (system && d.to === "queued") return t("It went into the merge queue by itself, because nothing was missing");
      const to: Record<string, string> = { draft: "{who} made it a draft again", open: d.from === "closed" ? "{who} reopened it" : "{who} said that it is ready for review", closed: "{who} closed it", queued: "{who} added it to the merge queue" };
      return system ? t(events[h.event.kind] ?? h.event.kind) : rich(to[String(d.to)] ?? "{who} changed its state", { who });
    }
    default:
      return system ? t(events[h.event.kind] ?? h.event.kind) : rich("{what} By {who}", { what: t(events[h.event.kind] ?? h.event.kind), who });
  }
}
