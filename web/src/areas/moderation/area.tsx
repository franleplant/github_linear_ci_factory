import { Flag } from "lucide-react";
import { t } from "../../text";
import { type Area, screen } from "../../ui";

export const moderation: Area = {
  path: "moderation",
  name: t("Moderation"),
  icon: Flag,
  key: "b",
  page: screen(() => import("./Moderation").then((m) => m.Moderation)),
  kinds: [
    { kind: "report", name: t("Report"), icon: Flag, to: () => "/moderation", look: async () => ({ title: t("Reported content") }) },
    // `moderation:repo:k3f9` is who may take part at one place.
    { kind: "moderation", name: t("Who may take part"), icon: Flag, to: (id) => (id === "org" ? "/moderation" : `/moderation?in=${encodeURIComponent(id)}`), look: async () => ({ title: t("Who may take part") }) },
  ],
};
