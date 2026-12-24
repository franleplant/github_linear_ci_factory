import { BookCheck, GitCompareArrows, Scale, ShieldCheck } from "lucide-react";
import { lazy } from "react";
import { call } from "../../api/client";
import { t } from "../../text";
import { type Area, StatusMark, screen } from "../../ui";
import { BatchStatus } from "./Batch";
import { ended, named } from "./words";

export const evidence: Area = {
  path: "evidence",
  name: t("Evidence"),
  icon: Scale,
  key: "e",
  page: screen(() => import("./Evidence").then((m) => m.Evidence)),
  evidence: lazy(() => import("./Elsewhere").then((m) => ({ default: m.EvidenceElsewhere }))),
  change: lazy(() => import("./View").then((m) => ({ default: m.EvidenceView }))),
  kinds: [
    {
      kind: "evidence",
      name: t("Evidence"),
      icon: ShieldCheck,
      to: (id) => `/evidence/e/${id}`,
      preview: lazy(() => import("./Shared").then((m) => ({ default: m.SharedResult }))),
      look: async (id) => {
        // What an agent sent in is a whole report, and one result of it has a number behind a dot.
        if (!id.includes(".")) {
          const { report } = await call("evidence.results", { report: id });
          return { title: [report.tool, report.version].filter(Boolean).join(" "), status: <BatchStatus of={report} /> };
        }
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
      // `REPOSITORY:BASE...HEAD`
      kind: "compare",
      name: t("Comparison"),
      icon: GitCompareArrows,
      to: (id) => `/evidence/compare/${id}`,
      look: async (id) => ({ title: (await call("evidence.view", { on: `compare:${id}` })).summary }),
    },
  ],
};
