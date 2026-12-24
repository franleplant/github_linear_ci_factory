import { Lock } from "lucide-react";
import { t } from "../../text";
import { type Area, screen } from "../../ui";

export const holds: Area = {
  path: "holds",
  name: t("Legal holds"),
  icon: Lock,
  key: "z",
  page: screen(() => import("./Holds").then((m) => m.Holds)),
  kinds: [{ kind: "hold", name: t("Legal hold"), icon: Lock, to: () => "/holds", look: async () => ({ title: t("Legal hold") }) }],
};
