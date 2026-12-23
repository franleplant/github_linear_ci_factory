import { ChevronsUpDown, Plus } from "lucide-react";
import { org, useRead } from "../api/client";
import { t } from "../text";
import { Menu } from "../ui";

/** The organization on screen, and the way to the person's others (ACC-2). */
export function Switcher() {
  const here = useRead("access.organization", {});
  // Someone who came with a token may have no account, and then has only this one.
  const mine = useRead("account.organizations", {});
  const name = here.data?.name ?? org();
  if (!mine.data) return <strong dir="auto">{name}</strong>;
  const go = (to: string) => () => location.assign(to);
  return (
    <Menu
      label={t("Switch organization")}
      className="button quiet switcher"
      button={
        <>
          <strong dir="auto">{name}</strong>
          <ChevronsUpDown aria-hidden="true" />
        </>
      }
      choices={[
        ...mine.data.organizations.map((o) => ({ name: o.name, chosen: o.org === org(), ...(o.org === o.name ? {} : { note: o.org }), run: go(`/${encodeURIComponent(o.org)}/`) })),
        { name: t("All organizations, or a new one"), icon: <Plus aria-hidden="true" />, run: go("/account") },
      ]}
    />
  );
}
