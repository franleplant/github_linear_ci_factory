// Reviews of who and what has access (ACC-16): when they happen, what waits for whoever manages it,
// and what was answered, for an auditor.
import { Download } from "lucide-react";
import { useState } from "react";
import { type Refused, call, org, useAct, useRead } from "../../api/client";
import type { AccessReview, Ops, ReviewEntry, ReviewOutcome, ReviewShow, ReviewedAccess, ReviewedKind } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Act, By, CheckField, Facts, FormButton, Loaded, More, Notice, Page, Reference, RefusalText, Row, Rows, Section, SelectField, StatusMark, Tag, TextField, Time, Who, levels, toast, useMembers } from "../../ui";

const kinds: Record<ReviewedKind, string> = {
  people: t("People"),
  guests: t("Guests"),
  agents: t("Agents"),
  tokens: t("Access tokens"),
  connections: t("Connections"),
  secrets: t("Secrets"),
};
const one: Record<ReviewedKind, string> = {
  people: t("Person"),
  guests: t("Guest"),
  agents: t("Agent"),
  tokens: t("Access token"),
  connections: t("Connection"),
  secrets: t("Secret"),
};
const every = [
  { value: "0", name: t("Only when someone starts one") },
  { value: "30", name: t("Every 30 days") },
  { value: "90", name: t("Every 90 days") },
  { value: "180", name: t("Every 180 days") },
  { value: "365", name: t("Every 365 days") },
];
const all = Object.keys(kinds) as ReviewedKind[];
const days = (n: number) => plural(n, { one: "{n} day", other: "{n} days" });
const answered = (r: AccessReview) => r.kept + r.ended;

function ChangeRules(p: { rules: Ops["access.review_rules"]["output"] }) {
  const r = p.rules;
  const now = String(r.every_days);
  const options = every.some((o) => o.value === now) ? every : [...every, { value: now, name: t("Every {time}", { time: days(r.every_days) }) }];
  return (
    <FormButton
      op="access.set_review_rules"
      editing="organization"
      label={t("Change")}
      submit={t("Save")}
      input={(form) => ({
        every_days: Number(form.get("every")),
        days: Number(form.get("days")),
        kinds: all.filter((k) => form.get(k) === "on"),
        ends: form.get("ends") === "on",
        reason: String(form.get("reason")),
      })}
    >
      <SelectField name="every" label={t("How often")} options={options} defaultValue={now} />
      <TextField name="days" label={t("Days to answer")} type="number" required defaultValue={String(r.days)} />
      <fieldset className="choices">
        <legend>{t("What is reviewed")}</legend>
        {all.map((k) => (
          <CheckField key={k} name={k} label={kinds[k]} defaultChecked={r.kinds.includes(k)} />
        ))}
      </fieldset>
      <CheckField name="ends" label={t("What nobody confirms in time ends")} hint={t("Otherwise it goes on and is only listed. The last owner never loses access this way.")} defaultChecked={r.ends} />
      <TextField name="reason" label={t("Why")} hint={t("It is shown with the rule.")} required maxLength={500} defaultValue={r.reason} />
    </FormButton>
  );
}

function RulesNow() {
  const read = useRead("access.review_rules", {});
  return (
    <Loaded read={read}>
      {(r) => (
        <Section title={t("When access is reviewed")} actions={<ChangeRules rules={r} />}>
          <Facts
            facts={[
              [t("How often"), every.find((o) => o.value === String(r.every_days))?.name ?? t("Every {time}", { time: days(r.every_days) })],
              [t("Time to answer"), days(r.days)],
              [t("What is reviewed"), r.kinds.length === all.length ? t("Everything that gives access") : r.kinds.map((k) => kinds[k]).join(", ")],
              [t("What nobody confirms"), r.ends ? t("Ends when the time is over") : t("Goes on, and is listed")],
              ...(r.reason ? ([[t("Why"), <bdi key="why">{r.reason}</bdi>]] as [string, React.ReactNode][]) : []),
              ...(r.by ? ([[t("Set by"), <By key="by" of={r.by} />]] as [string, React.ReactNode][]) : []),
            ]}
          />
        </Section>
      )}
    </Loaded>
  );
}

function HowFar(p: { review: AccessReview }) {
  const r = p.review;
  if (!r.over)
    return (
      <StatusMark mark="paused" tone="wait">
        {t("{n} of {total} answered", { n: answered(r), total: r.total })}
      </StatusMark>
    );
  if (r.unanswered === 0)
    return (
      <StatusMark mark="done" tone="good">
        {t("All answered")}
      </StatusMark>
    );
  return (
    <StatusMark mark="warn" tone="bad">
      {plural(r.unanswered, { one: "{n} not answered", other: "{n} not answered" })}
    </StatusMark>
  );
}

export function Reviews() {
  const me = useRead("access.me", {});
  const read = useRead("access.reviews", {});
  const manages = me.data?.role === "owner" || me.data?.role === "admin";
  const open = read.data?.items.some((x) => !x.review.over);
  return (
    <>
      <p className="muted">{t("In a review, whoever manages it confirms or ends each person, guest, agent, access token, connection and secret.")}</p>
      {manages && <RulesNow />}
      <Section title={t("Reviews")} actions={manages && read.data && !open && <Act op="access.start_review" input={{}} primary />}>
        <Loaded
          read={read}
          empty={(v) => v.items.length === 0 && <Notice title={t("No review waits for you")}>{manages && <p>{t("Start one to see who has access and does not use it.")}</p>}</Notice>}
        >
          {(page) => (
            <Rows label={t("Reviews")}>
              {page.items.map(({ review: r, yours }) => (
                <Row
                  key={r.id}
                  to={`/organization/reviews/${r.id}`}
                  title={r.kinds.length === all.length ? t("Everything that gives access") : r.kinds.map((k) => kinds[k]).join(", ")}
                  status={<HowFar review={r} />}
                  meta={
                    <>
                      {yours > 0 && (
                        <>
                          <Tag tone="wait">{plural(yours, { one: "{n} waits for you", other: "{n} wait for you" })}</Tag>{" "}
                        </>
                      )}
                      <Time at={r.over ?? r.started} />
                    </>
                  }
                />
              ))}
            </Rows>
          )}
        </Loaded>
      </Section>
    </>
  );
}

const outcomes: Record<ReviewOutcome, Parameters<typeof StatusMark>[0]> = {
  kept: { mark: "done", tone: "good", children: t("Keeps access") },
  ended: { mark: "crossed", tone: "bad", children: t("Ended") },
  lapsed: { mark: "crossed", tone: "bad", children: t("Ended, because nobody confirmed it") },
  unanswered: { mark: "warn", tone: "bad", children: t("Nobody confirmed it") },
  gone: { mark: "done", children: t("Was gone already") },
};

function Name(p: { thing: ReviewedAccess }) {
  const { id, name, of, place } = p.thing;
  if (of && id === `member:${of}`) return <Who id={of} />;
  return (
    <>
      <bdi className="strong">{name}</bdi>
      {of && <Who id={of} />}
      {place && !id.startsWith(place) && <Reference subject={place} />}
    </>
  );
}

const FIRST = 4;
function Reaches(p: { thing: ReviewedAccess }) {
  const [more, setMore] = useState(false);
  const { reaches } = p.thing;
  if (reaches.length === 0) return <span>{t("Reaches nothing by itself")}</span>;
  return (
    <>
      <span>{t("Reaches")}</span>
      {reaches.slice(0, more ? undefined : FIRST).map((r) => (
        <span key={`${r.place} ${r.level}`}>
          {r.place === "org" ? t("the organization") : <Reference subject={r.place} plain />} <span className="muted">({levels[r.level]})</span>
        </span>
      ))}
      {!more && reaches.length > FIRST && (
        <button type="button" className="button" onClick={() => setMore(true)}>
          {plural(reaches.length - FIRST, { one: "{n} more place", other: "{n} more places" })}
        </button>
      )}
    </>
  );
}

function Entry(p: { entry: ReviewEntry; open: boolean; chosen: boolean; onChoose: (on: boolean) => void }) {
  const { entry: e } = p;
  const x = e.thing;
  // Only for keeping, which changes nothing that could be undone. Ending goes through Act.
  const keep = useAct("access.answer_review");
  const input = { review: e.review, things: [x.id] };
  return (
    <li className="review-entry">
      {p.open && !e.outcome && <input type="checkbox" aria-label={t("Choose {name}", { name: x.name })} checked={p.chosen} onChange={(c) => p.onChoose(c.currentTarget.checked)} />}
      <div className="review-what">
        <p className="review-line">
          <Name thing={x} />
          {/* Beside an agent's name it says that already. */}
          {x.kind !== "agents" && <Tag>{one[x.kind]}</Tag>}
          {x.last_used ? (
            <span>
              {t("Last used")} <Time at={x.last_used} />
            </span>
          ) : (
            <Tag tone="wait">{t("Not used")}</Tag>
          )}
        </p>
        <p className="review-line muted small">
          <Reaches thing={x} />
        </p>
        {(x.from || x.since) && (
          <p className="review-line muted small">
            {t("Added")} {x.since && <Time at={x.since} />} {x.from && <Who id={x.from} />}
          </p>
        )}
        {e.alone && <p className="muted small">{t("There is nobody else who could confirm this, so it is up to them.")}</p>}
        <RefusalText error={keep.error} />
      </div>
      {e.outcome ? (
        <div className="review-end small">
          <StatusMark {...outcomes[e.outcome]} />
          {e.by && <By of={e.by} />}
          {e.at && <Time at={e.at} />}
          {e.why && <bdi>{e.why}</bdi>}
        </div>
      ) : (
        p.open && (
          <div className="review-end">
            <button type="button" className="button" aria-busy={keep.isPending} disabled={keep.isPending} onClick={() => keep.mutate({ ...input, keep: true })}>
              {t("Keep")}
              <bdi className="unseen">{x.name}</bdi>
            </button>
            <Act op="access.answer_review" input={{ ...input, keep: false }} label={t("End")} of={x.name} asks={t("Its access ends at once.")} why={(why) => ({ ...input, keep: false, why })} />
          </div>
        )
      )}
    </li>
  );
}

/** A value for a table that opens in a spreadsheet, where a name must not be read as a formula. */
const cell = (text: string): string => `"${(/^[=+\-@\t\r]/.test(text) ? `'${text}` : text).replaceAll('"', '""')}"`;

/** All of a review with what was answered, for an auditor. */
async function download(review: string, names: (id: string) => string): Promise<void> {
  const when = (at?: number | null) => (at ? new Date(at).toISOString() : "");
  const lines = [["kind", "name", "belongs_to", "place", "added_by", "added", "last_used", "reaches", "answer", "answered_by", "answered", "why"]];
  for (let after: string | null | undefined; ; ) {
    const page = await call("access.review", { review, show: "all", ...(after ? { after } : {}) });
    for (const { thing: x, ...e } of page.entries)
      lines.push([
        x.kind,
        x.name,
        x.of ? names(x.of) : "",
        x.place ?? "",
        x.from ? names(x.from) : "",
        when(x.since),
        when(x.last_used),
        x.reaches.map((r) => `${r.place} ${r.level}`).join("; "),
        e.outcome ?? "open",
        e.by?.member ? names(e.by.member) : "",
        when(e.at),
        e.why ?? "",
      ]);
    after = page.next;
    if (!after) break;
  }
  const link = document.createElement("a");
  link.href = URL.createObjectURL(new Blob([lines.map((l) => `${l.map(cell).join(",")}\n`).join("")], { type: "text/csv" }));
  link.download = `${org()}-access-review-${review}.csv`;
  link.click();
  URL.revokeObjectURL(link.href);
}

function Entries(p: { review: string; show: ReviewShow }) {
  const [after, setAfter] = useState<string[]>([]);
  const last = after.at(-1);
  const read = useRead("access.review", { review: p.review, show: p.show, ...(last ? { after: last } : {}) });
  // Only for keeping, which changes nothing that could be undone. Ending goes through Act.
  const keep = useAct("access.answer_review");
  const [chosen, setChosen] = useState<ReadonlySet<string>>(new Set());
  return (
    <Loaded
      read={read}
      empty={(v) => v.entries.length === 0 && <Notice title={p.show === "yours" ? t("Nothing in it waits for you") : t("Everything is answered")} />}
    >
      {(page) => {
        const open = !page.review.over;
        const here = page.entries.filter((e) => !e.outcome && chosen.has(e.thing.id)).map((e) => e.thing.id);
        const input = { review: p.review, things: here };
        return (
          <>
            {here.length > 0 && (
              <div className="actions" role="group" aria-label={t("What you chose")}>
                <span>{plural(here.length, { one: "{n} chosen", other: "{n} chosen" })}</span>
                <button type="button" className="button" aria-busy={keep.isPending} disabled={keep.isPending} onClick={() => keep.mutate({ ...input, keep: true })}>
                  {t("Keep what I chose")}
                </button>
                <Act op="access.answer_review" input={{ ...input, keep: false }} label={t("End what I chose")} asks={t("Their access ends at once.")} why={(why) => ({ ...input, keep: false, why })} />
                <RefusalText error={keep.error} />
              </div>
            )}
            <ul className="review" aria-label={t("What is reviewed")}>
              {page.entries.map((e) => (
                <Entry
                  key={e.thing.id}
                  entry={e}
                  open={open}
                  chosen={chosen.has(e.thing.id)}
                  onChoose={(on) => {
                    const next = new Set(chosen);
                    if (on) next.add(e.thing.id);
                    else next.delete(e.thing.id);
                    setChosen(next);
                  }}
                />
              ))}
            </ul>
            <More next={page.next} busy={read.isFetching} onMore={() => page.next && setAfter([...after, page.next])} />
          </>
        );
      }}
    </Loaded>
  );
}

export function Review(p: { id: string }) {
  const read = useRead("access.review", { review: p.id, show: "yours" });
  const members = useMembers();
  const [picked, setPicked] = useState<ReviewShow | null>(null);
  const [saving, setSaving] = useState(false);
  const names = (id: string) => members.get(id)?.name ?? id;
  return (
    <Page title={t("Access review")} crumbs={[{ name: t("Access reviews"), to: "/organization/reviews" }]}>
      <Loaded read={read}>
        {({ review: r, can_manage, entries }) => {
          const show = picked ?? (r.over || (can_manage && entries.length === 0) ? "all" : "yours");
          const views: [ReviewShow, string][] = [["yours", t("For you")], ...(can_manage ? ([["open", t("Not answered")], ["all", t("Everything")]] as [ReviewShow, string][]) : [])];
          return (
            <>
              <div className="review-line">
                <HowFar review={r} />
                <span className="muted">
                  {r.over ? t("Over") : t("Answer until")} <Time at={r.over ?? r.due} />
                </span>
                {!r.over && <span className="muted">{r.ends ? t("What nobody confirms by then ends.") : t("What nobody confirms by then goes on, and is listed.")}</span>}
              </div>
              {can_manage && (
                <div className="actions">
                  <div role="group" aria-label={t("Which entries")} className="actions">
                    {views.map(([value, name]) => (
                      <button key={value} type="button" className="button" aria-pressed={show === value} onClick={() => setPicked(value)}>
                        {name}
                      </button>
                    ))}
                  </div>
                  <button
                    type="button"
                    className="button"
                    aria-busy={saving}
                    onClick={() => {
                      setSaving(true);
                      void download(r.id, names)
                        .catch((e: Refused) => toast({ text: e.message, problem: true }))
                        .finally(() => setSaving(false));
                    }}
                  >
                    <Download aria-hidden="true" />
                    {t("Download for an auditor")}
                  </button>
                </div>
              )}
              <Entries key={show} review={r.id} show={show} />
            </>
          );
        }}
      </Loaded>
    </Page>
  );
}
