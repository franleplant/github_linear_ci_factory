import { FileText } from "lucide-react";
import { call } from "../../api/client";
import { t } from "../../text";
import { type Area, screen } from "../../ui";

export const documents: Area = {
  path: "docs",
  name: t("Documents"),
  icon: FileText,
  key: "d",
  also: t("wiki pages notes specs decisions knowledge"),
  starts: [
    { name: t("New document"), also: t("write create add page note wiki spec decision"), to: "/docs", command: "form:documents.create", needs: "write" },
  ],
  page: screen(() => import("./Documents").then((m) => m.Documents)),
  kinds: [
    {
      kind: "document",
      name: t("Document"),
      icon: FileText,
      to: (id) => `/docs/d/${id}`,
      look: async (id) => ({ title: (await call("documents.get", { document: id })).document.title }),
      find: async (text) =>
        (await call("documents.list", {})).items
          .filter((d) => d.title.toLowerCase().includes(text.toLowerCase()))
          .slice(0, 5)
          .map((d) => ({ subject: `document:${d.id}`, title: d.title })),
    },
  ],
  connected: async (subject) => (await call("documents.list", { about: subject })).items.map((d) => ({ how: t("Mentioned in"), subject: `document:${d.id}` })),
};
