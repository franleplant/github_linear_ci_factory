import type { Caps } from "../../api/ops.gen";
import { list, t } from "../../text";

export const EVERYWHERE = "";
export type Level = "read" | "write" | "manage";
export const levels: { value: Level; name: string }[] = [
  { value: "read", name: t("Only read") },
  { value: "write", name: t("Read and change") },
  { value: "manage", name: t("Everything you can do, also managing") },
];

const short = (level: string): string => levels.find((l) => l.value === level)?.name ?? t("Nothing");

/** What a program is limited to, in a line. */
export function inWords(caps: Caps, places: Map<string, string>): string {
  const some = Object.entries(caps.places);
  if (some.length === 0) return short(caps.elsewhere);
  return list(some.map(([place, level]) => t("{access} in {place}", { access: short(level), place: places.get(place) ?? place })));
}
export const limits = (level: Level, place: string): Caps =>
  place === EVERYWHERE ? { elsewhere: level, places: {} } : { elsewhere: "none", places: { [place]: level } };
