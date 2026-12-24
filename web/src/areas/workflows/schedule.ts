// A schedule as people say it. The five fields are what the workflow keeps, and few can read them.
import { list, locale, plural, t } from "../../text";
import { readSchedule } from "./cron";

/** Any Sunday, to name days and hours after it. */
const SUNDAY = Date.UTC(2023, 0, 1);
const named = (at: number, how: Intl.DateTimeFormatOptions) => new Intl.DateTimeFormat(locale(), { ...how, timeZone: "UTC" }).format(at);
const dayName = (day: number): string => named(SUNDAY + day * 86_400_000, { weekday: "long" });

/** Such as "Monday to Friday at 9:00 AM". Names the clock it goes by, unless it is the reader's own. */
export function saySchedule(fields: string, zone?: string | null): string {
  const x = readSchedule(fields);
  const when = say(fields, x);
  const clock = zone || "UTC";
  if ((x && !("at" in x)) || clock === Intl.DateTimeFormat().resolvedOptions().timeZone) return when;
  return t("{when} ({zone})", { when, zone: (clock.split("/").pop() ?? clock).replaceAll("_", " ") });
}

/** The fields themselves where no short sentence says the same. */
function say(fields: string, x: ReturnType<typeof readSchedule>): string {
  if (!x) return t("At {schedule}", { schedule: fields });
  if ("everyMinutes" in x) return plural(x.everyMinutes, { one: "Every minute", other: "Every {n} minutes" });
  if ("everyHours" in x) return plural(x.everyHours, { one: "Every hour", other: "Every {n} hours" });
  const times = list(x.at.map(([hour, minute]) => named(SUNDAY + (hour * 60 + minute) * 60_000, { hour: "numeric", minute: "2-digit" })));
  if (x.monthDay) return t("On day {day} of each month at {times}", { day: x.monthDay, times });
  if (x.days.length === 7) return t("Every day at {times}", { times });
  if (x.days.length === 1) return t("Every {day} at {times}", { day: dayName(x.days[0] ?? 0), times });
  const inRow = x.days.length > 2 && x.days.every((d, i) => i === 0 || d === (x.days[i - 1] ?? 0) + 1);
  if (inRow) return t("{first} to {last} at {times}", { first: dayName(x.days[0] ?? 0), last: dayName(x.days.at(-1) ?? 0), times });
  return t("{days} at {times}", { days: list(x.days.map(dayName)), times });
}
