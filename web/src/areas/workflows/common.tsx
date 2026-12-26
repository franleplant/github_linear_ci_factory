// What the pages of this area share: places, amounts, lengths of time, and what started a run.
import { ChevronDown } from "lucide-react";
import type { ReactNode } from "react";
import { Link, useSearchParams } from "react-router";
import { useAll, useRead } from "../../api/client";
import { type Run } from "../../api/ops.gen";
import { duration, fromServer, number, rich, t } from "../../text";
import { By, Menu, Reference, SelectField, Tag, useNow } from "../../ui";
import { sayEvent } from "../agents/moments";

export const percent = (n: number): string => number(n / 100, { style: "percent" });

export type Where = { scope: string; name: string };
/** Everywhere a workflow, a machine or a secret can belong: the organization, teams and repositories. */
export function usePlaces(): Where[] {
  const teams = useAll("access.teams", {}).data?.items ?? [];
  const repos = useAll("code.repositories", {}).data?.items ?? [];
  return [{ scope: "org", name: t("Organization") }, ...teams.map((p) => ({ scope: p.scope, name: p.name })), ...repos.map((r) => ({ scope: `repo:${r.id}`, name: r.name }))];
}
export function PlaceName(p: { scope: string }) {
  const found = usePlaces().find((x) => x.scope === p.scope);
  if (p.scope === "org") return <>{t("Organization")}</>;
  return <bdi>{found?.name ?? p.scope.slice(p.scope.indexOf(":") + 1)}</bdi>;
}

/** The place chosen on the lists of this area. It is in the address, so a link keeps it. */
export function useWhere(): string | undefined {
  return useSearchParams()[0].get("in") ?? undefined;
}
export const inPlace = (path: string, place: string | undefined): string => (place ? `${path}?in=${encodeURIComponent(place)}` : path);

/** A guest reads the places they were invited to, and nothing of the whole organization. */
export const useIsGuest = (): boolean => useRead("access.me", {}).data?.role === "guest";

/** `name` says what the place is for, where that is not clear from the page. */
export function ChoosePlace(p: { every?: boolean; name?: (place: string) => string }) {
  const every = p.every !== false;
  const guest = useIsGuest();
  const places = usePlaces().filter((x) => !guest || x.scope !== "org");
  const [params, setParams] = useSearchParams();
  const at = params.get("in") ?? (every || guest ? null : "org");
  const chosen = places.find((x) => x.scope === at)?.name ?? (at || (every ? t("Everywhere") : t("Choose a place")));
  return (
    <Menu
      label={t("Choose a place")}
      button={
        <>
          <bdi>{p.name ? p.name(chosen) : chosen}</bdi> <ChevronDown aria-hidden="true" />
        </>
      }
      choices={[
        ...(every ? [{ name: t("Everywhere"), chosen: !at, run: () => setParams({}) }] : []),
        ...places.map((x) => ({ name: x.name, chosen: x.scope === at, run: () => setParams({ in: x.scope }) })),
      ]}
    />
  );
}
/** Where something new belongs. Starts at the place being looked at. */
export function PlaceField(p: { hint?: string }) {
  const at = useWhere();
  return (
    <SelectField
      name="place"
      label={t("Where")}
      {...(p.hint ? { hint: p.hint } : {})}
      options={usePlaces().map((x) => ({ value: x.scope, name: x.name }))}
      defaultValue={at ?? "org"}
    />
  );
}

/** Amounts are kept in millionths of a dollar. */
export function dollars(millionths: number): string {
  // Nobody can use the digits of less than a tenth of a cent.
  if (millionths > 0 && millionths < 1000) return t("under {amount}", { amount: number(0.001, { style: "currency", currency: "USD", maximumFractionDigits: 3 }) });
  // Two digits that say something, and never fewer than cents have.
  const digits = millionths > 0 && millionths < 995_000 ? Math.max(2, 1 - Math.floor(Math.log10(millionths / 1e6))) : 2;
  return number(millionths / 1e6, { style: "currency", currency: "USD", maximumFractionDigits: digits });
}
export function size(bytes: number): string {
  const units = ["byte", "kilobyte", "megabyte", "gigabyte"];
  const at = Math.min(units.length - 1, Math.floor(Math.log10(Math.max(1, bytes)) / 3));
  return number(bytes / 1000 ** at, { style: "unit", unit: units[at] ?? "byte", unitDisplay: at ? "short" : "long", maximumFractionDigits: at ? 1 : 0 });
}
/** Short lengths of time matter here, so those under ten seconds have a decimal. */
export const took = (ms: number): string =>
  ms < 9950 ? number(ms / 1000, { style: "unit", unit: "second", unitDisplay: "short", maximumFractionDigits: 1 }) : duration(ms);

export const Lasted = (p: { ms: number }) => (
  <time className="tabular" dateTime={`PT${p.ms / 1000}S`}>
    {took(p.ms)}
  </time>
);

/** How long something took, or has taken until now. */
export function Took(p: { from: number | null | undefined; to?: number | null | undefined }) {
  const now = useNow();
  if (!p.from) return null;
  return <Lasted ms={Math.max(0, (p.to ?? Math.max(now, Date.now())) - p.from)} />;
}

type Event = { kind?: string; subject?: string; actor?: string; data?: { branch?: string; new?: string } } | null;
export const eventOf = (run: Pick<Run, "cause">): Event => run.cause.event as Event;

/** What started a run, in a few words. */
export function Cause(p: { run: Pick<Run, "cause" | "asked_by" | "deploys">; /** Without the program that someone used, which the run itself shows. */ brief?: boolean }): ReactNode {
  const { by, repeats, author } = p.run.cause;
  const event = eventOf(p.run);
  const asker = p.run.asked_by;
  // The program they used is known for whoever started it, and not for someone further back.
  const who = p.brief && (asker || author) ? { member: asker ?? author?.member ?? "" } : author && (!asker || asker === author.member) ? author : asker ? { member: asker } : undefined;
  const { deploys } = p.run;
  if (deploys) {
    const target = <bdi>{deploys.target}</bdi>;
    if (deploys.phase === "back") return rich("Takes {target} back", { target });
    const how = { target, percent: percent(deploys.percent) };
    return deploys.phase === "health" ? rich("Checks {percent} of {target}", how) : rich("Deploys {percent} of {target}", how);
  }
  if (repeats) return who ? rich("Run again by {who}", { who: <By of={who} /> }) : t("Run again");
  switch (by) {
    case "hand":
      return who ? rich("Started by {who}", { who: <By of={who} /> }) : t("Started by hand");
    case "schedule":
      return t("Started on schedule");
    case "request":
      return t("Started by a web request");
    case "workflow":
      return t("Started by another workflow");
    case "plumbline":
      return t("Started by Plumbline");
    default:
      if (event?.kind === "pull.tried" && event.subject) return rich("Checks {change}", { change: <Reference subject={event.subject} plain /> });
      if (event?.kind === "branch.moved" && event.data?.branch) return rich("Push to {branch}", { branch: <span className="mono">{event.data.branch}</span> });
      // The workflow says what starts it, so this says which one.
      if (/^(ticket|pull):/.test(event?.subject ?? "")) return <Reference subject={event?.subject ?? ""} plain />;
      return event?.kind ? sayEvent(event.kind) : t("Something happened");
  }
}

/** A commit, shortened as everywhere else. */
export const Commit = (p: { id: string }) => (
  <span className="mono">{p.id.slice(0, 8)}</span>
);

/** A sentence that the server wrote about something here. */
export const Told = (p: { text: string | null | undefined; className?: string }) => (p.text ? <span className={`as-written ${p.className ?? ""}`.trim()}>{fromServer(p.text)}</span> : null);

export const Untrusted = () => <Tag tone="wait">{t("Untrusted")}</Tag>;
export const PlainLink = (p: { to: string; children: ReactNode }) => <Link to={p.to}>{p.children}</Link>;

/** Text of `each`, short enough for a line: `node 22, alpine`. */
export function itemName(each: unknown): string {
  if (each && typeof each === "object" && !Array.isArray(each))
    return Object.entries(each)
      .map(([k, v]) => `${k} ${typeof v === "object" ? JSON.stringify(v) : v}`)
      .join(", ");
  return typeof each === "string" ? each : JSON.stringify(each);
}
