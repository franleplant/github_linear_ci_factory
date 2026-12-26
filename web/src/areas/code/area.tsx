import { BookMarked, FileCode, GitCommitHorizontal, Megaphone, MessageCircleQuestion, PackageCheck, ShieldAlert } from "lucide-react";
import { call } from "../../api/client";
import { t } from "../../text";
import { type Area, screen } from "../../ui";
import * as links from "./links";

const Pages = screen(() => import("./Code").then((m) => m.Pages));

export const code: Area = {
  path: "code",
  name: t("Code"),
  icon: BookMarked,
  key: "c",
  page: Pages,
  kinds: [
    {
      kind: "repo",
      name: t("Repository"),
      icon: BookMarked,
      to: links.home,
      look: async (id) => ({ title: (await call("code.repository", { repo: id })).name }),
      find: async (text) => {
        const all = await call("code.repositories", {});
        const words = text.toLowerCase().split(/\s+/);
        return all.items
          .filter((r) => words.every((w) => r.name.toLowerCase().includes(w)))
          .slice(0, 8)
          .map((r) => ({ subject: `repo:${r.id}`, title: r.name }));
      },
    },
    {
      // As in `path:repository/folder/file`.
      kind: "path",
      name: t("File"),
      icon: FileCode,
      to: (id) => links.files(id.slice(0, id.indexOf("/")), id.slice(id.indexOf("/") + 1)),
      look: async (id) => ({ title: id.slice(id.indexOf("/") + 1) }),
      // Only for what looks like one. Every word is in the path of some file.
      find: async (text) => {
        if (!/^[\w@.-]*[./][\w@./-]*$/.test(text)) return [];
        const found = await call("code.search", { query: `path:${text}` });
        return found.items.slice(0, 6).map((m) => ({ subject: `path:${m.repo_name}/${m.path}`, title: m.path, status: m.repo_name }));
      },
    },
    {
      kind: "topic",
      name: t("Question"),
      icon: MessageCircleQuestion,
      to: links.question,
      look: async (id) => ({ title: (await call("questions.get", { question: id })).title }),
    },
    {
      // As in `release:repository/identifier`.
      kind: "release",
      name: t("Release"),
      icon: PackageCheck,
      to: (id) => {
        const [repo = "", release = ""] = id.split("/");
        return `${links.releases(repo)}#${release}`;
      },
      look: async (id) => {
        const [repo = "", release = ""] = id.split("/");
        const r = await call("code.get_release", { repo, release });
        return { title: r.title || r.tag };
      },
    },
    {
      kind: "vulnerability",
      name: t("Private report"),
      icon: ShieldAlert,
      to: links.report,
      look: async (id) => ({ title: (await call("security.get", { report: id })).title }),
    },
    {
      kind: "advisory",
      name: t("Advisory"),
      icon: Megaphone,
      to: links.advisory,
      look: async (id) => ({ title: (await call("security.advisory", { advisory: id })).title }),
    },
    {
      // As in `commit:repository/identifier`.
      kind: "commit",
      name: t("Commit"),
      icon: GitCommitHorizontal,
      to: (id) => {
        const [repo = "", commit = ""] = id.split("/");
        return links.commit(repo, commit);
      },
      look: async (id) => {
        const [repo = "", commit = ""] = id.split("/");
        return { title: (await call("code.commit", { repo, commit })).title };
      },
    },
  ],
};
