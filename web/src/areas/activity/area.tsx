import { Activity as Pulse, Hourglass } from "lucide-react";
import { lazy } from "react";
import { call, titleOf } from "../../api/client";
import type { OpName } from "../../api/ops.gen";
import { t } from "../../text";
import type { Area } from "../../ui";
import { WorkState } from "./Work";

export const activity: Area = {
  path: "activity",
  name: t("Activity"),
  icon: Pulse,
  key: "a",
  page: lazy(() => import("./Activity").then((m) => ({ default: m.Activity }))),
  kinds: [
    {
      kind: "work",
      name: t("Lengthy work"),
      icon: Hourglass,
      to: (id) => `/activity/work/${id}`,
      look: async (id) => {
        const work = await call("work.get", { work: id });
        return { title: titleOf(work.operation as OpName), status: <WorkState work={work} /> };
      },
    },
  ],
};
