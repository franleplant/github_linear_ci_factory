// Reads the five fields of a schedule: minute, hour, day of the month, month, day of the week.
export type Schedule = { everyMinutes: number } | { everyHours: number } | { at: [hour: number, minute: number][]; days: number[]; monthDay?: number };

/** All values of a field such as `1-5`, `1,3` or `*`. Undefined if it is anything else. */
function values(field: string, from: number, to: number): number[] | undefined {
  if (field === "*") return Array.from({ length: to - from + 1 }, (_, i) => from + i);
  const all = new Set<number>();
  for (const part of field.split(",")) {
    const range = /^(\d{1,2})(?:-(\d{1,2}))?$/.exec(part);
    if (!range) return undefined;
    const [first, last] = [Number(range[1]), Number(range[2] ?? range[1])];
    if (first < from || last > to || last < first) return undefined;
    for (let v = first; v <= last; v++) all.add(v);
  }
  return [...all].sort((a, b) => a - b);
}

/** Their names, as the server reads them in crates/workflows/src/schedule.rs. */
const DAYS = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];

/** What a schedule says, if a short sentence can say it too. Whatever it does not know for certain, it leaves. */
export function readSchedule(fields: string): Schedule | undefined {
  const [minute = "", hour = "", monthDay = "", month = "", weekDay = "", ...more] = fields.trim().split(/\s+/);
  if (more.length > 0 || month !== "*") return undefined;
  const always = monthDay === "*" && weekDay === "*";
  const step = (field: string, whole: number) => {
    const n = Number(/^\*\/(\d{1,2})$/.exec(field)?.[1]);
    // Only steps that fit evenly come at the same distance each time.
    return n > 0 && n < whole && whole % n === 0 ? n : undefined;
  };
  if (always && hour === "*") {
    const n = minute === "*" ? 1 : step(minute, 60);
    if (n) return { everyMinutes: n };
    if (minute === "0") return { everyHours: 1 };
  }
  const hours = step(hour, 24);
  if (always && minute === "0" && hours) return { everyHours: hours };

  if (hour === "*" || minute === "*") return undefined;
  const at = values(hour, 0, 23)?.flatMap((h) => (values(minute, 0, 59) ?? []).map((m): [number, number] => [h, m]));
  if (!at || at.length === 0 || at.length > 3) return undefined;
  if (monthDay !== "*") {
    const day = values(monthDay, 1, 31);
    return weekDay === "*" && day?.length === 1 ? { at, days: [], monthDay: day[0] as number } : undefined;
  }
  // Both 0 and 7 are Sunday.
  const days = values(weekDay.replace(/[a-z]+/gi, (name) => String(DAYS.indexOf(name.toLowerCase()))), 0, 7);
  return days && { at, days: [...new Set(days.map((d) => d % 7))].sort((a, b) => a - b) };
}
