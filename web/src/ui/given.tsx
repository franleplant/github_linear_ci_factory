// The exact input of an operation, for whoever decides whether it is carried out (MCP-3, NAV-12).
import { fullTime } from "../text";
import { Facts } from "./page";
import { Reference } from "./things";

/** `single_sign_on` as people read it. */
const nameOf = (field: string): string => {
  const words = field.replaceAll("_", " ");
  return words.charAt(0).toUpperCase() + words.slice(1);
};
/** Milliseconds of any year from 2001 on. Nothing else that operations take is a number that large. */
const isTime = (value: unknown): value is number => typeof value === "number" && value > 1e12;
const written = (value: unknown): string => (typeof value === "string" ? value : isTime(value) ? fullTime(value) : JSON.stringify(value, null, 2));

/** `names` says what the values stand for, where the server knows. They are shown beside the value. */
export function Given(p: { input: Record<string, unknown>; names?: { value: string; about: string; title: string }[] }) {
  const facts = Object.entries(p.input).filter(([, value]) => value !== null);
  if (facts.length === 0) return null;
  const known = (value: unknown) => p.names?.filter((n) => (typeof value === "object" ? JSON.stringify(value).includes(JSON.stringify(n.value)) : String(value) === n.value)) ?? [];
  return (
    <div className="exact-input">
      <Facts
        facts={facts.map(([field, value]) => [
          nameOf(field),
          <span key={field}>
            <bdi>{written(value)}</bdi>
            {known(value).map((n) => (
              <span key={n.about} className="exact-name">
                {n.about.startsWith("team:") || n.about.startsWith("channel:") ? <bdi>{n.title}</bdi> : <Reference subject={n.about} plain />}
              </span>
            ))}
          </span>,
        ])}
      />
    </div>
  );
}
