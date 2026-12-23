import { useRead } from "../api/client";
import type { Member } from "../api/ops.gen";
import { t } from "../text";

/** Members by identifier. */
export function useMembers(): Map<string, Member> {
  const members = useRead("access.members", {});
  return new Map(members.data?.items.map((m) => [m.id, m]));
}
/** Member names by identifier, for sentences. */
export function useNames(): (id: string) => string {
  const members = useMembers();
  return (id) => members.get(id)?.name ?? t("Someone");
}

const hue = (id: string): number => [...id].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7);

/** People are round and agents are square, so they are told apart everywhere (ACC-4). */
export function Avatar(p: { member: Pick<Member, "id" | "name" | "kind"> | undefined; large?: boolean }) {
  const m = p.member;
  return (
    <span className="avatar" data-kind={m?.kind} data-large={p.large} style={{ "--hue": hue(m?.id ?? "") } as React.CSSProperties} aria-hidden="true">
      {[...(m?.name ?? "?")][0]?.toUpperCase()}
    </span>
  );
}

function Shown(p: { member: Member | undefined; name: string }) {
  const agent = p.member?.kind === "agent";
  return (
    <span className="who">
      <Avatar member={p.member} />
      <bdi>{p.name}</bdi>
      {agent && <span className="tag">{t("Agent")}</span>}
    </span>
  );
}
/** A member, with picture and whether it is an agent. */
export function Who(p: { id: string }) {
  const m = useMembers().get(p.id);
  return <Shown member={m} name={m?.name ?? t("Someone")} />;
}
/** Someone mentioned by name in text. A name nobody has stays text. */
export function WhoByName(p: { name: string }) {
  const m = [...useMembers().values()].find((m) => m.name.toLowerCase().replaceAll(" ", "-") === p.name.toLowerCase());
  return m ? <Shown member={m} name={m.name} /> : <>@{p.name}</>;
}
