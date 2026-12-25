import { GitPullRequest } from "lucide-react";
import { lazy } from "react";
import { call } from "../../api/client";
import type { Listed } from "../../api/ops.gen";
import { t } from "../../text";
import { type Area, screen } from "../../ui";
import { sentence } from "./happened";
import { PullMark, home } from "./state";

const Pages = screen(() => import("./Pulls").then((m) => m.Pulls));
const TeamReviews = lazy(() => import("./TeamReviews").then((m) => ({ default: m.TeamReviews })));

export const pulls: Area = {
  path: "pulls",
  name: t("Pull requests"),
  icon: GitPullRequest,
  key: "p",
  also: t("merge requests changes prs reviews"),
  starts: [
    { name: t("New pull request"), also: t("create open propose change merge pr"), to: "/pulls/new" },
    { name: t("For you to review"), also: t("my reviews approve pull requests waiting"), to: "/pulls/review" },
  ],
  page: Pages,
  team: TeamReviews,
  kinds: [
    {
      kind: "pull",
      name: t("Pull request"),
      icon: GitPullRequest,
      to: (id) => home(Number(id)),
      happened: sentence,
      // A ticket's identifier has five characters or more, and a letter.
      written: /(?<![\w&/#])#(\d{1,7})\b/,
      look: async (id) => {
        const { pull } = await call("pulls.get", { pull: Number(id) });
        return { title: pull.title, status: <PullMark pull={pull} /> };
      },
      find: async (text) => {
        const both = await Promise.all([call("pulls.list", {}), call("pulls.list", { finished: true })]);
        const words = text.toLowerCase().replace("#", "").split(/\s+/);
        const fits = ({ pull }: Listed) => words.every((w) => `${pull.id} ${pull.title}`.toLowerCase().includes(w));
        return both
          .flatMap((page) => page.items)
          .filter(fits)
          .slice(0, 8)
          .map(({ pull }) => ({ subject: `pull:${pull.id}`, title: pull.title, status: <PullMark pull={pull} /> }));
      },
    },
  ],
};
