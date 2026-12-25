// Other work in progress that overlaps with a ticket, a pull request or a run (TKT-25). It stops
// nobody: those involved say once how both go on.
import { ArrowRightLeft, Clock, Link2 } from "lucide-react";
import { type ReactNode, useState } from "react";
import { useAct, useRead } from "../../api/client";
import type { OverlapOut, SameCode, SettledHow } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { By, Dialog, Form, Reference, RefusalText, Section, SelectField, StatusMark, Tag, TextField, Time, Who, usePrefs } from "../../ui";
import "./tickets.css";

const how: Record<SettledHow, string> = {
  go_on: t("Both go on"),
  link: t("The tickets are linked, and both go on"),
  put_off: t("One of them waits"),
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

function One(p: { of: OverlapOut }) {
  const { of: o } = p;
  const settle = useAct("overlaps.settle");
  const { full } = usePrefs();
  const [waiting, setWaiting] = useState(false);
  const x = o.other;
  const tickets = [o.this, x.subject].every((s) => ticketOf(s));
  const answer = (how: SettledHow) => () => settle.mutate({ overlap: o.id, how });
  const button = (name: string, icon: ReactNode, run: () => void) => (
    <button type="button" className="button" disabled={settle.isPending} onClick={run}>
      {icon}
      {name}
    </button>
  );
  const paths = [...new Set(o.code.map((c) => c.path))];
  return (
    <li>
      <p className="overlap-facts">
        <Reference subject={x.subject} />
        {o.settled && !o.open ? (
          <span className="overlap-facts small">
            <StatusMark mark="done" tone="good">
              {how[o.settled.how]}
            </StatusMark>
            <By of={o.settled.by} /> <Time at={o.settled.at} />
          </span>
        ) : (
          <span className="muted small">
            {paths.length > 0 ? plural(paths.length, { one: "Both change {path}", other: "Both change {path} and more" }, { path: paths[0] ?? "" }) : o.alike != null && t("Seems to ask for the same, by its title")}
          </span>
        )}
      </p>
      <details open={full}>
        <summary>{o.open && o.can_settle ? t("Compare, and say how both go on") : t("Compare")}</summary>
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
          {!(o.settled && !o.open) && o.can_settle && (
            <div className="overlap-facts">
              {button(t("Both go on"), <ArrowRightLeft aria-hidden="true" />, answer("go_on"))}
              {tickets && button(t("Link them"), <Link2 aria-hidden="true" />, answer("link"))}
              {(ticketOf(o.this) || ticketOf(x.subject)) && button(t("Put one off"), <Clock aria-hidden="true" />, () => setWaiting(true))}
            </div>
          )}
          <RefusalText error={settle.error} />
        </div>
      </details>
      {waiting && <PutOff of={o} onClose={() => setWaiting(false)} />}
    </li>
  );
}

/** Nothing at all where nothing overlaps. */
export function Overlapping(p: { about: string }) {
  const all = useRead("overlaps.list", { about: p.about }).data;
  if (!all || (all.items.length === 0 && all.hidden === 0)) return null;
  return (
    <Section title={t("Others work on the same")}>
      <ul className="overlaps">
        {all.items.map((o) => (
          <One key={`${o.id} ${o.this}`} of={o} />
        ))}
      </ul>
      {all.hidden > 0 && <p className="muted">{plural(all.hidden, { one: "Other work overlaps with this, in a place that you cannot see.", other: "{n} other pieces of work overlap with this, in places that you cannot see." })}</p>}
    </Section>
  );
}
