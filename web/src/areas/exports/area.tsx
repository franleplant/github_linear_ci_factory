import { PackageOpen } from "lucide-react";
import { call } from "../../api/client";
import { t } from "../../text";
import { type Area, screen } from "../../ui";
import { ExportState, named } from "./state";

export const exports: Area = {
  path: "exports",
  name: t("Exports"),
  icon: PackageOpen,
  key: "x",
  page: screen(() => import("./Exports").then((m) => m.Exports)),
  kinds: [
    {
      kind: "export",
      name: t("Export"),
      icon: PackageOpen,
      to: (id) => `/exports/${id}`,
      look: async (id) => {
        const e = await call("exports.get", { export: id });
        return { title: named(e), status: <ExportState of={e} /> };
      },
    },
  ],
};
