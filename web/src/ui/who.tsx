import { useQuery } from "@tanstack/react-query";
import { call, org, useRead } from "../api/client";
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

const shown = new Map<string, Promise<string | null>>();
/** A member's picture, if they have one. Asked for once, until it changes. */
function usePicture(id: string | undefined): string | null | undefined {
  const all = useRead("access.pictures", {}, org() !== "" && id !== undefined);
  const hash = id ? all.data?.pictures[id] : undefined;
  const picture = useQuery({
    queryKey: ["picture", id, hash],
    queryFn: () => {
      const key = `${id} ${hash}`;
      const got = shown.get(key) ?? call("access.picture", { member: id ?? "" }).then((r) => r.picture ?? null);
      shown.set(key, got);
      got.catch(() => shown.delete(key));
      return got;
    },
    enabled: hash !== undefined,
    retry: false,
  });
  return hash ? picture.data : undefined;
}

/** People are round and agents are square, so they are told apart everywhere (ACC-4). */
export function Avatar(p: { member: Pick<Member, "id" | "name" | "kind"> | undefined; large?: boolean }) {
  const m = p.member;
  const picture = usePicture(m?.id);
  return (
    <span className="avatar" data-kind={m?.kind} data-large={p.large} style={{ "--hue": hue(m?.id ?? "") } as React.CSSProperties} aria-hidden="true">
      {picture ? <img src={picture} alt="" /> : [...(m?.name ?? "?")][0]?.toUpperCase()}
    </span>
  );
}

function Shown(p: { member: Pick<Member, "id" | "name" | "kind"> | undefined; name: string }) {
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
  const members = useRead("access.members", {});
  const m = members.data?.items.find((m) => m.id === p.id);
  // Someone who left, or who is not on the first page of a large organization.
  const other = useRead("access.who", { member: p.id }, members.isSuccess && !m && p.id !== "");
  if (m || !other.data) return <Shown member={m} name={m?.name ?? t("Someone")} />;
  return <Shown member={{ id: p.id, name: other.data.name, kind: other.data.kind }} name={other.data.name} />;
}
/** Someone mentioned by name in text. A name nobody has stays text. */
export function WhoByName(p: { name: string }) {
  const m = [...useMembers().values()].find((m) => m.name.toLowerCase().replaceAll(" ", "-") === p.name.toLowerCase());
  return m ? <Shown member={m} name={m.name} /> : <>@{p.name}</>;
}
