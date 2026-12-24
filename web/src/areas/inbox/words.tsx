import type { NoticeKind, NoticeReason, NoticeSource } from "../../api/ops.gen";
import { rich, t } from "../../text";
import { Reference, useTeams } from "../../ui";

export const kinds = (): Record<NoticeKind, { name: string; about: string }> => ({
  decision: { name: t("Decisions"), about: t("Only you, or a few of you, can make them") },
  request: { name: t("Requests"), about: t("Reviews, assignments, and whatever else you are asked to do") },
  mention: { name: t("Mentions"), about: t("Someone wrote to you") },
  outcome: { name: t("Yours"), about: t("Something of yours was finished or went wrong") },
  news: { name: t("News"), about: t("What happens to things you follow") },
});
export const sources = (): Record<NoticeSource, string> => ({ person: t("From people"), agent: t("From agents"), plumbline: t("From Plumbline") });

/** Why something was told, for whoever reads it. */
export function Why(p: { why: NoticeReason; about: string }) {
  const { why } = p;
  const teams = useTeams();
  if (why === "asked") return <>{t("You were asked")}</>;
  if (why === "yours") return <>{t("It is yours")}</>;
  if (why === "manages") return <>{t("You manage it")}</>;
  if (why === "reminded") return <>{t("You asked for it")}</>;
  if (why === "mentioned") return <>{t("You were mentioned")}</>;
  if ("team" in why) return <>{t("The {name} team was asked", { name: teams.get(why.team) ?? why.team })}</>;
  if (why.follows === p.about) return <>{t("You follow it")}</>;
  const [object = "", path] = why.follows.split("#");
  return path ? <>{rich("You follow {path}", { path: <bdi key="p" className="mono">{path}</bdi> })}</> : <>{rich("You follow {what}", { what: <Reference key="w" subject={object} plain /> })}</>;
}
