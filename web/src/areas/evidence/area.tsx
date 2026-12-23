import { BookCheck, FolderGit2, GitCompareArrows, GitPullRequest, Scale, ShieldCheck } from "lucide-react";
import { lazy } from "react";
import { call } from "../../api/client";
import { t } from "../../text";
import { type Area, StatusMark } from "../../ui";
import { ended, named } from "./words";

export const evidence: Area = {
  path: "evidence",
  name: t("Evidence"),
  icon: Scale,
  key: "e",
  page: lazy(() => import("./Evidence").then((m) => ({ default: m.Evidence }))),
  evidence: lazy(() => import("./Elsewhere").then((m) => ({ default: m.EvidenceElsewhere }))),
  kinds: [
    {
      kind: "evidence",
      name: t("Evidence"),
      icon: ShieldCheck,
      to: (id) => `/evidence/e/${id}`,
      preview: lazy(() => import("./Shared").then((m) => ({ default: m.SharedResult }))),
      look: async (id) => {
        const { result } = await call("evidence.get", { evidence: id });
        const [mark, tone] = result.ended === "passed" ? (["done", "good"] as const) : result.ended === "failed" ? (["failed", "bad"] as const) : (["dashed", "wait"] as const);
        return {
          title: named(result.check).name,
          status: (
            <StatusMark mark={mark} tone={tone}>
              {ended[result.ended]}
            </StatusMark>
          ),
        };
      },
    },
    {
      kind: "claim",
      name: t("Claim"),
      icon: BookCheck,
      to: (id) => `/evidence/c/${id}`,
      preview: lazy(() => import("./Shared").then((m) => ({ default: m.SharedClaim }))),
      look: async (id) => ({ title: (await call("evidence.claim_history", { claim: id })).claim.text }),
    },
    {
      // Until repositories have a page of their own.
      kind: "repo",
      name: t("Repository"),
      icon: FolderGit2,
      to: (id) => `/evidence/r/${id}`,
      look: async (id) => ({ title: (await call("code.repository", { repo: id })).name }),
    },
    {
      // Until pull requests have a page of their own.
      kind: "pull",
      name: t("Pull request"),
      icon: GitPullRequest,
      to: (id) => `/evidence/pull/${id}`,
      look: async (id) => ({ title: (await call("pulls.get", { pull: Number(id) })).pull.title }),
    },
    {
      // `REPOSITORY:BASE...HEAD`
      kind: "compare",
      name: t("Comparison"),
      icon: GitCompareArrows,
      to: (id) => `/evidence/compare/${id}`,
      look: async (id) => ({ title: (await call("evidence.view", { on: `compare:${id}` })).summary }),
    },
  ],
};
