import { GitMerge, ListOrdered } from "lucide-react";
import { lazy } from "react";
import { Refused, call } from "../../api/client";
import { plural, t } from "../../text";
import type { Area } from "../../ui";
import { EntryState, lineAt, queueOf, titleOfEntry } from "./state";

export const queue: Area = {
  path: "queue",
  name: t("Merge queues"),
  short: t("Queues"),
  icon: GitMerge,
  key: "q",
  page: lazy(() => import("./Queues").then((m) => ({ default: m.Queues }))),
  kinds: [
    {
      kind: "queue",
      name: t("Merge queue"),
      icon: ListOrdered,
      to: (id) => {
        const { repo, branch } = queueOf(id);
        return lineAt(repo, branch);
      },
      look: async (id) => {
        const { repo, branch } = queueOf(id);
        const q = await call("queue.get", { repo, branch });
        const n = q.entries.length;
        return { title: `${q.repo_name} / ${q.branch}`, status: <span className="muted small">{plural(n, { one: "{n} in line", other: "{n} in line" })}</span> };
      },
    },
    {
      kind: "queue_entry",
      name: t("Queue entry"),
      icon: GitMerge,
      to: (id) => `/queue/entry/${id}`,
      look: async (id) => {
        const row = await call("queue.entry", { entry: id });
        return { title: titleOfEntry(row), status: <EntryState row={row} /> };
      },
    },
  ],
  connected: async (subject) => {
    const [kind, id = ""] = subject.split(":");
    if (kind !== "pull") return [];
    try {
      const { entry } = await call("queue.entry", { pull: Number(id) });
      const how = { waiting: t("In the merge queue"), testing: t("In the merge queue"), passed: t("In the merge queue"), merged: t("Merged through"), removed: t("Was in the merge queue") }[entry.state];
      return [{ how, subject: `queue_entry:${entry.id}` }];
    } catch (e) {
      if (e instanceof Refused && e.refusal.code === "not_found") return [];
      throw e;
    }
  },
};
