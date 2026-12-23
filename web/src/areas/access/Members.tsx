import { useRead } from "../../api/client";
import type { Member } from "../../api/ops.gen";
import { t } from "../../text";
import { Avatar, Loaded, Page, Row, Rows, Tag, useNames } from "../../ui";

const roles: Record<Member["role"], string> = {
  owner: t("Owner"),
  admin: t("Administrator"),
  member: t("Member"),
  guest: t("Guest"),
  outsider: t("Outsider"),
};

export function Members() {
  const members = useRead("access.members", {});
  const name = useNames();
  const about = (m: Member) => {
    if (m.kind === "person") return roles[m.role];
    if (!m.sponsor) return t("Has no sponsor, so it can do nothing");
    if ("member" in m.sponsor) return t("Sponsored by {name}", { name: name(m.sponsor.member) });
    return t("Sponsored by the {team} team", { team: m.sponsor.team });
  };
  return (
    <Page title={t("Members")}>
      <Loaded read={members}>
        {(page) => (
          <Rows label={t("Members")}>
            {page.items.map((m) => (
              <Row key={m.id} lead={<Avatar member={m} />} title={m.name} meta={about(m)} status={m.kind === "agent" && <Tag>{t("Agent")}</Tag>} />
            ))}
          </Rows>
        )}
      </Loaded>
    </Page>
  );
}
