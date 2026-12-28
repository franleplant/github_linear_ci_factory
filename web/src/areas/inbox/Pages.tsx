import { useParams } from "react-router";
import { Route, Routes } from "react-router";
import { useRead } from "../../api/client";
import type { InboxPart } from "../../api/ops.gen";
import { t } from "../../text";
import { Page, Tabs } from "../../ui";
import { Following } from "./Following";
import { ClearAll, Items } from "./Items";
import { Saved } from "./Saved";
import { Settings } from "./Settings";
import "./inbox.css";

const at = (view: string) => (view === "open" ? "/inbox" : `/inbox/${view}`);

function View() {
  const { view = "open" } = useParams();
  const open = useRead("inbox.count", {}).data?.rows;
  const views: [string, string][] = [
    ["open", t("Open")],
    ["later", t("Put off")],
    ["done", t("Done")],
    ["saved", t("Saved")],
    ["following", t("Following")],
    ["settings", t("What reaches you")],
  ];
  const here = views.some(([v]) => v === view) ? view : "open";
  return (
    <Page
      title={t("Notifications")}
      actions={here === "open" && <ClearAll />}
      tabs={<Tabs label={t("Kinds of notifications")} at={at(here)} tabs={views.map(([v, name]) => ({ to: at(v), name, ...(v === "open" ? { count: open } : {}) }))} />}
    >
      {here === "following" ? <Following /> : here === "saved" ? <Saved /> : here === "settings" ? <Settings /> : <Items key={here} part={here as InboxPart} />}
    </Page>
  );
}

export const Pages = () => (
  <Routes>
    <Route index element={<View />} />
    <Route path=":view" element={<View />} />
  </Routes>
);
