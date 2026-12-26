// Who was asked to review, what they said, and who else could (PR-7).
import { useAct, useAll, useRead } from "../../api/client";
import type { Review, Subject } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Act, Menu, Picker, RefusalText, Side, StatusMark, Who, useMembers } from "../../ui";
import { Party, isFinished, isMember, same, verdicts } from "./state";
import type { Detail } from "./types";

/** Those who only wrote something, such as an agent that looks at every change. */
export function remarked(reviews: Review[]): Map<string, Review> {
  return new Map(reviews.filter((r) => r.verdict === "comment" && !r.set_aside).map((r) => [r.by.member, r]));
}

/** What each reviewer thinks now: their last review that was more than a comment. */
export function latest(reviews: Review[]): Map<string, Review> {
  const now = new Map<string, Review>();
  for (const r of reviews) if (r.verdict !== "comment" && !r.set_aside) now.set(r.by.member, r);
  return now;
}

/** Who else could review it: those who own or know its files, and everyone who can be asked. */
function useOthers(p: { detail: Detail; me: string | undefined }, may: boolean) {
  const { pull: x } = p.detail;
  const ask = useAct("pulls.ask_review");
  const members = useMembers();
  const teams = useAll("access.teams", {}, may).data?.items ?? [];
  const suggested = (useRead("pulls.suggest_reviewers", { pull: x.id }, may && x.state !== "draft").data?.reviewers ?? [])
    .filter((s) => s.member !== p.me && !x.reviewers.some(({ who }) => isMember(who) && who.member === s.member))
    .slice(0, 3);
  const options = [
    ...[...members.values()].filter((m) => m.active && m.id !== x.author.member).map((m) => ({ value: `member:${m.id}`, name: m.name, ...(m.kind === "agent" ? { note: t("Agent") } : {}) })),
    ...teams.map((g) => ({ value: g.scope, name: g.name, note: t("Team") })),
  ];
  const request = (value: string) => {
    const [kind, ...id] = value.split(":");
    ask.mutate({ pull: x.id, who: [kind === "team" ? { team: id.join(":") } : { member: id.join(":") }] });
  };
  return { ask, suggested, options, request };
}

/** Asks one of them right where it says that a review is missing. Those who know the files come first. */
export function AskReview(p: { detail: Detail; me: string | undefined }) {
  const { ask, suggested, options, request } = useOthers(p, true);
  const knows = suggested.map((s) => `member:${s.member}`);
  const known = knows.flatMap((v) => options.filter((o) => o.value === v).map((o) => ({ ...o, note: t("Knows these files") })));
  const all = [...known, ...options.filter((o) => !knows.includes(o.value))];
  return (
    <>
      <Menu label={t("Ask for a review")} button={t("Ask for a review")} choices={all.map((o) => ({ name: o.name, ...("note" in o && o.note ? { note: o.note } : {}), run: () => request(o.value) }))} />
      <RefusalText error={ask.error} />
    </>
  );
}

export function Reviewers(p: { detail: Detail; me: string | undefined }) {
  const { pull: x, reviews, access } = p.detail;
  const open = !isFinished(x);
  const may = open && (access === "write" || access === "manage" || x.author.member === p.me);
  const now = latest(reviews);
  const seen = new Map([...remarked(reviews), ...now]);
  const asked = x.reviewers.map((r) => r.who);
  // Those who came by themselves count as much.
  const others: Subject[] = [...seen.keys()].filter((m) => !asked.some((a) => isMember(a) && a.member === m)).map((member) => ({ member }));
  const { ask, suggested, options, request } = useOthers(p, may);
  return (
    <Side title={t("Reviewers")}>
      {asked.length + others.length === 0 && <p className="muted">{open ? t("Nobody was asked yet.") : t("Nobody reviewed it.")}</p>}
      <ul className="reviewers">
        {[...asked, ...others].map((who) => {
          // Whoever was asked is waited for until they say what they think of it.
          const r = isMember(who) ? (asked.includes(who) ? now : seen).get(who.member) : undefined;
          const v = r && verdicts[r.verdict];
          const team = x.reviewers.find((a) => same(a.who, who))?.team;
          return (
            <li key={JSON.stringify(who)}>
              <Party who={who} />
              {v ? (
                <StatusMark mark={r.head === x.head ? v.mark : "dashed"} {...(v.tone && r.head === x.head ? { tone: v.tone } : {})}>
                  {r.head === x.head ? v.name : t("{verdict}, for version {n}", { verdict: v.name, n: r.version })}
                </StatusMark>
              ) : (
                <StatusMark mark="paused" tone="wait">
                  {t("Waiting")}
                </StatusMark>
              )}
              {team && (
                <span className="muted">
                  {t("for")} <Party who={{ team }} />
                </span>
              )}
              {x.owners_asked?.some((o) => same(o, who) || (team && same(o, { team }))) && <span className="muted">{t("owns some of these files")}</span>}
              {may && asked.includes(who) && !r && <Act op="pulls.ask_review" input={{ pull: x.id, who: [who], take_back: true }} label={t("Take back")} />}
              {may && r && r.head !== x.head && <Act op="pulls.ask_review" input={{ pull: x.id, who: [who] }} label={t("Ask to look again")} />}
            </li>
          );
        })}
      </ul>
      {may && (
        <>
          {suggested.length > 0 && (
            <div className="pulls-suggested">
              <h3>{t("They own or know these files")}</h3>
              <ul className="reviewers">
                {suggested.map((s) => (
                    <li key={s.member}>
                      <Who id={s.member} />
                      <span className="muted">
                        {s.owns > 0 && plural(s.owns, { one: "Owns {n} of them.", other: "Owns {n} of them." })}{" "}
                        {s.knows > 0 && plural(s.knows, { one: "Worked on them once.", other: "Worked on them {n} times." })}{" "}
                        {s.waiting > 0 ? plural(s.waiting, { one: "{n} review waits for them.", other: "{n} reviews wait for them." }) : t("No reviews wait for them.")}
                      </span>
                      <Act op="pulls.ask_review" input={{ pull: x.id, who: [{ member: s.member }] }} label={t("Ask")} />
                    </li>
                ))}
              </ul>
            </div>
          )}
          <Picker
            label={t("Ask someone")}
            options={options}
            busy={ask.isPending}
            onPick={request}
          />
          <RefusalText error={ask.error} />
        </>
      )}
    </Side>
  );
}
