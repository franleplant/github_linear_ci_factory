import { Import } from "lucide-react";
import { call } from "../../api/client";
import { t } from "../../text";
import { type Area, screen } from "../../ui";
import { ImportState } from "./state";

export const imports: Area = {
  path: "imports",
  name: t("Imports"),
  icon: Import,
  key: "j",
  page: screen(() => import("./Imports").then((m) => m.Imports)),
  kinds: [
    {
      kind: "import",
      name: t("Import"),
      icon: Import,
      to: (id) => `/imports/${id}`,
      look: async (id) => {
        const i = await call("imports.get", { import: id });
        return { title: i.name, status: <ImportState of={i} /> };
      },
    },
  ],
};
