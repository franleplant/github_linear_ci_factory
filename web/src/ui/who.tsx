import { useQuery } from "@tanstack/react-query";
import { type ReactNode, createContext, useContext } from "react";
import { Link } from "react-router";
import { call, org, useAll, useRead } from "../api/client";
import type { Author, Member, Ops } from "../api/ops.gen";
import { inOrder, rich, t } from "../text";
import { Reference } from "./things";

/**
 * What to ask `access.members` for everywhere, so that all of a page shares one answer. Every page
 * needs the names, so they come at once and not in one part after another.
 */
export const EVERYONE = { limit: 10_000 };

const byId = new WeakMap<Ops["access.members"]["output"], Map<string, Member>>();
/** People before agents, and each by name, the way a person looks for one. */
const byName = (a: Member, b: Member) => Number(a.kind === "agent") - Number(b.kind === "agent") || inOrder(a.name, b.name);
/** Members by identifier, in the order in which lists show them. */
export function useMembers(): Map<string, Member> {
  const { data } = useAll("access.members", EVERYONE);
  if (!data) return new Map();
  // Made once for each answer, because hundreds of names on a page look here.
  const known = byId.get(data) ?? new Map([...data.items].sort(byName).map((m) => [m.id, m]));
  byId.set(data, known);
  return known;
}
/** Member names by identifier, for sentences, where no picture tells an agent from a person (ACC-4). */
export function useNames(): (id: string) => string {
  const members = useMembers();
  return (id) => {
    const m = members.get(id);
    if (!m) return t("Someone");
    return m.kind === "agent" ? t("{name} (agent)", { name: m.name }) : m.name;
  };
}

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
    <span className="avatar" data-kind={m?.kind} data-large={p.large} aria-hidden="true">
      {picture ? <img src={picture} alt="" /> : [...(m?.name ?? "?")][0]?.toUpperCase()}
    </span>
  );
}

/**
 * Whether names lead to the page of whoever they name. They do beside the title of a page, among its facts,
 * and beside what someone said. In a list a row leads to what it is about, and a button does what it says.
 */
export const NamesLead = createContext(false);
/** The name of someone, as a way to their page where names are that. */
export function Named(p: { member: Pick<Member, "id" | "kind"> | undefined; children: ReactNode }) {
  const leads = useContext(NamesLead);
  if (!leads || !p.member) return p.children;
  return (
    <Link className="who-page" to={p.member.kind === "agent" ? `/agents/a/${p.member.id}` : `/members/m/${p.member.id}`}>
      {p.children}
    </Link>
  );
}

function Shown(p: { member: Pick<Member, "id" | "name" | "kind"> | undefined; name: string; sponsor?: string | null | undefined }) {
  const agent = p.member?.kind === "agent";
  return (
    <span className="who">
      <Named member={p.member}>
        <Avatar member={p.member} />
        <bdi>{p.name}</bdi>
      </Named>
      {agent && <span className="tag"><span>{p.sponsor ? rich("Agent for {sponsor}", { sponsor: <bdi key="sponsor">{p.sponsor}</bdi> }) : t("Agent")}</span></span>}
    </span>
  );
}
/** The program that acted for a person, so that it never passes for them (ACC-11). */
function Through(p: { member: string; client: string }) {
  const who = useRead("access.who", p);
  return <span className="tag">{who.data?.client ? t("Through {program}", { program: who.data.client }) : t("Through a program")}</span>;
}
/**
 * A member, with picture and whether it is an agent. For who did or wrote something, use `By`.
 */
export function Who(p: { id: string; client?: string | null | undefined }) {
  const members = useMembers();
  const m = members.get(p.id);
  // Someone who left.
  const other = useRead("access.who", { member: p.id }, members.size > 0 && !m && p.id !== "");
  const member = m ?? (other.data && { id: p.id, name: other.data.name, kind: other.data.kind });
  return (
    <>
      <Shown member={member} name={member?.name ?? t("Someone")} />
      {/* What an agent does is always done by a program. */}
      {p.client && member?.kind === "person" && <Through member={p.id} client={p.client} />}
    </>
  );
}
/**
 * Who did or wrote something: a person, and the program if one acted for them (ACC-11), or an agent
 * with who answers for it, and the run it came from (ACC-5).
 */
export function By(p: { of: Pick<Author, "member" | "client" | "run"> }) {
  const { member, client, run } = p.of;
  const known = useMembers().get(member);
  const { data } = useRead("access.who", { member }, member !== "");
  const m = data ? { id: member, name: data.name, kind: data.kind } : known;
  return (
    <span className="by">
      <Shown member={m} name={m?.name ?? t("Someone")} sponsor={data?.sponsor} />
      {/* What an agent does is always done by a program. */}
      {client && m?.kind === "person" && <Through member={member} client={client} />}
      {run && <Reference subject={`run:${run}`} plain />}
    </span>
  );
}
/** Someone mentioned by name in text. A name nobody has stays text. */
export function WhoByName(p: { name: string }) {
  const m = [...useMembers().values()].find((m) => m.name.toLowerCase().replaceAll(" ", "-") === p.name.toLowerCase());
  return m ? <Shown member={m} name={m.name} /> : <>@{p.name}</>;
}
