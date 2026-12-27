// Other work in progress that overlaps with a ticket, a pull request or a run (TKT-25). It stops
// nobody: those involved say once how both go on.
import { ArrowDown, ArrowRightLeft, ArrowUp, Clock, Link2 } from "lucide-react";
import { type ReactNode, useId, useState } from "react";
import { useAct, useRead } from "../../api/client";
import type { Author, OverlapOut, SameCode, SettledHow } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Act, By, Dialog, Form, Reference, RefusalText, Section, SelectField, StatusMark, Tag, TextField, Time, Who, usePrefs } from "../../ui";
import "./tickets.css";

const how: Record<SettledHow, string> = {
  go_on: t("Both go on"),
  link: t("The tickets are linked, and both go on"),
  put_off: t("One of them was put off"),
  one_first: t("One of them goes in first"),
};
const ticketOf = (subject: string): string | null => (subject.startsWith("ticket:") ? subject.slice("ticket:".length) : null);

function lines(c: SameCode): string {
  if (!c.from || !c.to) return t("the whole file");
  return c.from === c.to ? t("line {n}", { n: c.from }) : t("lines {from} to {to}", { from: c.from, to: c.to });
}

function PutOff(p: { of: OverlapOut; onClose: () => void }) {
  const { of: o } = p;
  const ids = [o.this, o.other.subject].map(ticketOf).filter((x) => x !== null);
  return (
    <Dialog open label={t("Put one off")} onClose={p.onClose}>
      <Form
        op="overlaps.settle"
        submit={t("Put off")}
        onCancel={p.onClose}
        onDone={p.onClose}
        input={(form) => ({ overlap: o.id, how: "put_off" as SettledHow, ticket: String(form.get("ticket")), until: new Date(`${String(form.get("until"))}T00:00:00`).getTime() })}
      >
        <SelectField name="ticket" label={t("Which one waits")} defaultValue={ids.at(-1) ?? ""} options={ids.map((id) => ({ value: id, name: `ticket:${id}` === o.this ? t("This one") : o.other.title }))} />
        <TextField name="until" label={t("Until")} type="date" required hint={t("Whoever works on it gives it back, and is told why. What was made is kept.")} />
      </Form>
    </Dialog>
  );
}

/** How it was settled, said from the side that is open. */
function Outcome(p: { of: OverlapOut; how: SettledHow; by: Author; at: number }) {
  const { of: o } = p;
  const said = p.how === "one_first" ? (o.waits === o.this ? t("Goes in first, and this waits for it") : t("Waits until this went in")) : how[p.how];
  return (
    <span className="overlap-facts small">
      <StatusMark mark="done" tone="good">
        {said}
      </StatusMark>
      <By of={p.by} /> <Time at={p.at} />
    </span>
  );
}

/** Alone, it says at once how to settle it. Among several, each is one line until someone opens it. */
function One(p: { of: OverlapOut; alone: boolean }) {
  const { of: o } = p;
  const settle = useAct("overlaps.settle");
  const { full } = usePrefs();
  const [waiting, setWaiting] = useState(false);
  const [chosen, setChosen] = useState<boolean | null>(null);
  const opened = chosen ?? full;
  const id = useId();
  const x = o.other;
  const mine = ticketOf(o.this);
  const theirs = ticketOf(x.subject);
  const answer = (how: SettledHow, waits?: string) => () => settle.mutate({ overlap: o.id, how, ...(waits ? { waits } : {}) });
  const button = (name: string, icon: ReactNode, run: () => void) => (
    <button type="button" className="button" disabled={settle.isPending} onClick={run}>
      {icon}
      {name}
    </button>
  );
  const paths = [...new Set(o.code.map((c) => c.path))];
  const about = x.done
    ? t("Done already, and seems to ask for the same, by its title")
    : paths.length > 0
      ? plural(paths.length, { one: "Both change {path}", other: "Both change {path} and more" }, { path: paths[0] ?? "" })
      : t("Seems to ask for the same, by its title");
  // What is done cannot wait, and what only sounds alike has nothing to merge in an order.
  const main = o.can_settle && (
    <div className="overlap-facts">
      {!x.done && paths.length > 0 && button(t("This goes in first"), <ArrowUp aria-hidden="true" />, answer("one_first", x.subject))}
      {!x.done && paths.length > 0 && button(t("The other goes in first"), <ArrowDown aria-hidden="true" />, answer("one_first", o.this))}
      {o.alike != null && mine && theirs && <Act op="tickets.link" input={{ ticket: mine, kind: "duplicate_of", other: theirs }} label={t("It is the same, so close this")} />}
      {button(x.done ? t("It is not the same") : t("Both go on"), <ArrowRightLeft aria-hidden="true" />, answer("go_on"))}
    </div>
  );
  return (
    <li>
      <p className="overlap-facts">
        <Reference subject={x.subject} />
        {o.settled && !o.open ? <Outcome of={o} how={o.settled.how} by={o.settled.by} at={o.settled.at} /> : <span className="muted small">{about}</span>}
        <button type="button" className="inline-choice small" aria-expanded={opened} aria-controls={id} onClick={() => setChosen(!opened)}>
          {t("Compare")}
        </button>
      </p>
      {o.open && p.alone && main}
      <RefusalText error={settle.error} />
      <div id={id} hidden={!opened}>
        {opened && (
          <div className="overlap-more">
            <p className="overlap-facts muted small">
              {x.holder && <Who id={x.holder} />}
              {x.files > 0 && <span>{plural(x.files, { one: "{n} file changed so far", other: "{n} files changed so far" })}</span>}
              <span>
                {t("Noticed")} <Time at={o.since} />
              </span>
            </p>
            {x.progress && <p>{t("Done there so far: {what}", { what: x.progress })}</p>}
            {x.pulls.length > 0 && (
              <p className="overlap-facts">
                {x.pulls.map((s) => (
                  <Reference key={s} subject={s} />
                ))}
              </p>
            )}
            {o.code.length > 0 && (
              <>
                <p>{t("Both change the same code:")}</p>
                <ul className="overlap-code">
                  {o.code.map((c) => (
                    <li key={`${c.repo} ${c.path} ${c.from}`}>
                      <code>{c.path}</code> <span className="muted small">{lines(c)}</span>
                    </li>
                  ))}
                </ul>
              </>
            )}
            {o.alike != null && (
              <p>
                <Tag>{t("Suggestion")}</Tag> {t("It seems to ask for the same thing. This is a guess from the titles.")}
              </p>
            )}
            {!(o.open && p.alone) && main}
            {o.open && o.can_settle && !x.done && (
              <div className="overlap-facts">
                {mine && theirs && button(t("Link them"), <Link2 aria-hidden="true" />, answer("link"))}
                {(mine || theirs) && button(t("Put one off"), <Clock aria-hidden="true" />, () => setWaiting(true))}
              </div>
            )}
          </div>
        )}
      </div>
      {waiting && <PutOff of={o} onClose={() => setWaiting(false)} />}
    </li>
  );
}

/** So many are shown before someone asks for the rest. */
const FEW = 3;
/**
 * Nothing at all where nothing overlaps. `only` leaves out those that somebody settled, or the
 * others, for a page that has each in a place of its own.
 */
export function Overlapping(p: { about: string; only?: "open" | "settled" }) {
  const all = useRead("overlaps.list", { about: p.about }).data;
  const { full } = usePrefs();
  const [every, setEvery] = useState(false);
  const items = (all?.items ?? []).filter((o) => !p.only || o.open === (p.only === "open"));
  const hidden = p.only === "open" ? 0 : (all?.hidden ?? 0);
  if (items.length === 0 && hidden === 0) return null;
  // What changes the same code comes first: that is where work is lost.
  const sorted = items.toSorted((a, b) => Number(b.code.length > 0) - Number(a.code.length > 0));
  const shown = full || every || items.length <= FEW + 1 ? sorted : sorted.slice(0, FEW);
  return (
    <Section title={t("Others work on the same")}>
      {items.length > 0 && (
        <ul className="overlaps names-only">
          {shown.map((o) => (
            <One key={`${o.id} ${o.this}`} of={o} alone={items.length === 1} />
          ))}
        </ul>
      )}
      {shown.length < items.length && (
        <p>
          <button type="button" className="inline-choice" onClick={() => setEvery(true)}>
            {plural(items.length - shown.length, { one: "{n} more", other: "{n} more" })}
          </button>
        </p>
      )}
      {hidden > 0 && <p className="muted">{plural(hidden, { one: "Other work overlaps with this, in a place that you cannot see.", other: "{n} other pieces of work overlap with this, in places that you cannot see." })}</p>}
    </Section>
  );
}
