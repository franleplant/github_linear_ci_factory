import { ShieldCheck, SlidersHorizontal } from "lucide-react";
import { t } from "../../text";
import { type Area, screen } from "../../ui";

export const settings: Area = {
  path: "settings",
  name: t("Settings"),
  icon: SlidersHorizontal,
  key: "g",
  page: screen(() => import("./Settings").then((m) => m.Settings)),
  kinds: [
    {
      kind: "policy",
      name: t("Policy"),
      icon: ShieldCheck,
      // `policy:repo:k3f9` is the policy of one place, and `policy:org` that of all.
      to: (id) => (id === "org" ? "/settings/policy" : `/settings/policy?in=${encodeURIComponent(id)}`),
      look: async () => ({ title: t("Policy") }),
    },
  ],
};
