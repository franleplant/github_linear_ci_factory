// Names tickets, projects and other things in a form by finding them, so that nobody has to know an id.
import { X } from "lucide-react";
import { useDeferredValue, useId, useState } from "react";
import { ComboBox, Input, ListBox, ListBoxItem, Popover } from "react-aria-components";
import { call, useRead } from "../api/client";
import type { Member } from "../api/ops.gen";
import { Tip } from "./tip";
import { t } from "../text";
import { useGlance, useKind, useKinds } from "./things";

type Choice = { id: string; title: string };

/** What a person names in the middle of a text, after a `#`. */
export const NAMED_IN_TEXT = ["ticket", "pull", "project", "document"];
/** How a text names a thing, so that readers see its title and state. */
export const asWritten = (subject: string): string => (subject.startsWith("ticket:") ? `#${subject.slice("ticket:".length)}` : subject);
/** Things whose words begin like this, and how a text names them. */
export async function namedLike(text: string): Promise<{ write: string; title: string; subject: string }[]> {
  const { items } = await call("search.find", { text, kinds: NAMED_IN_TEXT, limit: 8 });
  return items.map((f) => ({ write: asWritten(f.subject), title: f.title, subject: f.subject }));
}
const handle = (name: string): string => name.trim().toLowerCase().replaceAll(" ", "-");
/** How a text names someone. Two can have the same name. Then only the identifier says which one. */
export const mention = (m: Member, all: Member[]): string => (all.some((o) => o !== m && handle(o.name) === handle(m.name)) ? `@member:${m.id}` : `@${handle(m.name)}`);

/** What was typed or pasted, as the name of a thing: `#k3f9a`, `project:p4x2`, or the address of its page. */
function named(text: string, kind: string | undefined): string {
  const last = text.trim().split(/[?#]/).findLast(Boolean)?.split("/").findLast(Boolean) ?? "";
  if (/^[a-z_]+:[\w:./-]+$/.test(last)) return last;
  return kind && /^[a-z0-9]{4,12}$/.test(last) ? `${kind}:${last}` : "";
}

function Icon(p: { of: string }) {
  const { kind } = useKind(p.of);
  return kind && <kind.icon aria-label={kind.name} />;
}

/** Its name without a link, which would lead away from what was typed in the form. */
function Chosen(p: { of: string }) {
  const title = useGlance(p.of).data?.title;
  return (
    <span className="found-name">
      <Icon of={p.of} />
      <span dir="auto">{title ?? p.of}</span>
    </span>
  );
}

/**
 * Tickets, projects or whatever else `kinds` says, found by their words. The form gets one value named
 * `name` for each, such as `ticket:k3f9`. With `one`, choosing another replaces the first.
 */
export function ThingsField(p: { name: string; label: string; hint?: string; kinds?: string[]; one?: boolean; required?: boolean; defaultValue?: string[] }) {
  const id = useId();
  const [chosen, setChosen] = useState(p.defaultValue ?? []);
  const [text, setText] = useState("");
  const wanted = useDeferredValue(text.trim());
  const known = useKinds();
  // The first page is enough, because another word of the title finds the rest.
  const found = useRead("search.find", { text: wanted, limit: 8, ...(p.kinds ? { kinds: p.kinds } : {}) }, wanted.length > 1);
  const typed = named(wanted, p.kinds?.[0]);
  const exact = useGlance(typed);
  const isOffered = (x: string) => !chosen.includes(x) && known.some((k) => x.startsWith(`${k.kind}:`)) && (!p.kinds || p.kinds.includes(x.slice(0, x.indexOf(":"))));
  const offers: Choice[] = [];
  if (exact.data && isOffered(typed)) offers.push({ id: typed, title: exact.data.title });
  if (wanted.length > 1) for (const f of found.data?.items ?? []) if (f.subject !== typed && isOffered(f.subject)) offers.push({ id: f.subject, title: f.title });
  const pick = (key: React.Key | null) => {
    if (key === null) return;
    setChosen(p.one ? [String(key)] : [...chosen, String(key)]);
    setText("");
  };
  return (
    <div className="field things-field" data-own-state>
      {chosen.map((x) => (
        <input key={x} type="hidden" name={p.name} value={x} />
      ))}
      <ComboBox
        aria-label={p.label}
        {...(p.hint ? { "aria-describedby": `${id}-hint` } : {})}
        className="field picker"
        items={offers}
        inputValue={text}
        onInputChange={setText}
        selectedKey={null}
        onSelectionChange={pick}
        isRequired={p.required === true && chosen.length === 0}
        allowsEmptyCollection={text.trim().length > 1}
        menuTrigger="input"
      >
        <span className="labelled">
          <span className="label" aria-hidden="true">
            {p.label} {!p.required && <span className="muted">{t("optional")}</span>}
          </span>
          {p.hint && (
            <Tip about={p.label} id={`${id}-hint`}>
              {p.hint}
            </Tip>
          )}
        </span>
        <Input placeholder={t("Type to find")} dir="auto" />
        <Popover className="popover">
          <ListBox<Choice> className="options" renderEmptyState={() => text.trim() && <p className="nothing">{found.isFetching || exact.isFetching ? t("Loading") : t("Nothing matches.")}</p>}>
            {(o) => (
              <ListBoxItem id={o.id} className="option" textValue={o.title}>
                <span className="found-name">
                  <Icon of={o.id} />
                  <span dir="auto">{o.title}</span>
                </span>
              </ListBoxItem>
            )}
          </ListBox>
        </Popover>
      </ComboBox>
      {chosen.length > 0 && (
        <ul className="things-chosen">
          {chosen.map((x) => (
            <li key={x}>
              <Chosen of={x} />
              <button type="button" className="icon-button" aria-label={t("Leave out")} onClick={() => setChosen(chosen.filter((y) => y !== x))}>
                <X aria-hidden="true" />
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
