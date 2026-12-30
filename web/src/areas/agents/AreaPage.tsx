import type { ReactNode } from "react";
import { t } from "../../text";
import { Page, Tabs } from "../../ui";

/** What the pages of this area have in common. */
export function AreaPage(p: { at: string; actions?: ReactNode; more?: ReactNode; children: ReactNode }) {
  const tabs = [
    { to: "/agents", name: t("Overview") },
    { to: "/agents/all", name: t("Agents") },
    { to: "/agents/flags", name: t("Odd behavior") },
    { to: "/agents/between", name: t("Between agents") },
    { to: "/agents/rules", name: t("Rules") },
    { to: "/agents/alone", name: t("What they do alone"), rare: true },
    { to: "/agents/asked", name: t("What they asked for"), rare: true },
    { to: "/agents/circles", name: t("Getting nowhere"), rare: true },
    { to: "/agents/limits", name: t("At their limit"), rare: true },
    { to: "/agents/mine", name: t("Your own agent"), rare: true },
    { to: "/agents/checks", name: t("Spot checks"), rare: true },
    { to: "/agents/ready", name: t("Ready-made"), rare: true },
    { to: "/agents/connections", name: t("Connections"), rare: true },
    { to: "/agents/models", name: t("Models"), rare: true },
  ];
  return (
    <Page title={t("Agents")} wide actions={p.actions} more={p.more} tabs={<Tabs label={t("Which part")} at={p.at} tabs={tabs} />}>
      {p.children}
    </Page>
  );
}
