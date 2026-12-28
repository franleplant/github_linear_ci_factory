// Who can do what in a place, and giving it. Every area with places of its own shows this same
// part, so that access is read and changed the same way for a team, a repository and a channel.
import { type ReactNode, useState } from "react";
import { type Refused, useAct, useAll, useRead, useStart } from "../api/client";
import type { LevelName, Subject, Taken, VisibilityName } from "../api/ops.gen";
import { number, rich, t } from "../text";
import { Act } from "./act";
import { Dialog } from "./dialog";
import { Form, FormButton, type Option, Picker, SelectField, TextField } from "./form";
import { Row, Rows } from "./list";
import { Section } from "./page";
import { PlacePublishing } from "./publishing";
import { Loaded, RefusalText } from "./states";
import { Time } from "./time";
import { toast } from "./toast";
import { Avatar, By, Who, useMembers } from "./who";

export const levels: Record<LevelName, string> = { none: t("No access"), read: t("Read"), write: t("Write"), manage: t("Manage") };
/** A guest reads or writes, and never manages (ACC-13). */
export const levelOptions = (from: LevelName = "read", guest = false): Option[] =>
  (["none", "read", "write", "manage"] as const).slice(from === "none" ? 0 : 1, guest ? 3 : 4).map((l) => ({ value: l, name: levels[l] }));

export const visibilities: Record<VisibilityName, string> = {
  public: t("Everyone can read it, also outside the organization."),
  organization: t("Every member of the organization can read it. Guests cannot."),
  private: t("Only those listed here can read it, with owners and administrators."),
  sealed: t("Only those listed here can read it. Owners and administrators cannot."),
};

const order: LevelName[] = ["none", "read", "write", "manage"];
const isMember = (s: Subject): s is { member: string } => "member" in s;
export const keyOf = (s: Subject): string => (isMember(s) ? `member:${s.member}` : `team:${s.team}`);
/** The member or team that was picked with `useSubjects`. */
export function subjectFrom(key: string): Subject {
  const id = key.slice(key.indexOf(":") + 1);
  return key.startsWith("team:") ? { team: id } : { member: id };
}

/** Teams by handle. */
export function useTeams(): Map<string, string> {
  const teams = useAll("access.teams", {});
  return new Map(teams.data?.items.map((x) => [x.scope.slice("team:".length), x.name]));
}
/** People, agents and teams to choose from. Their values become a `Subject` with `subjectFrom`. */
export function useSubjects(what: { agents?: boolean; teams?: boolean } = {}): Option[] {
  const members = useMembers();
  const teams = useTeams();
  return [
    ...(what.teams === false ? [] : [...teams].map(([handle, name]) => ({ value: `team:${handle}`, name, note: t("Team") }))),
    ...[...members.values()]
      .filter((m) => what.agents !== false || m.kind === "person")
      .map((m) => ({ value: `member:${m.id}`, name: m.name, ...(m.kind === "agent" ? { note: t("Agent") } : {}) })),
  ];
}

/** A member or team, by name. */
export function SubjectName(p: { subject: Subject }) {
  const teams = useTeams();
  if (isMember(p.subject)) return <Who id={p.subject.member} />;
  return <bdi>{t("{name} team", { name: teams.get(p.subject.team) ?? p.subject.team })}</bdi>;
}

/** Changes a level where it is shown. For less than before it asks why. */
export function LevelSelect(p: { place: string; to: Subject; name: string; level: LevelName; guest?: boolean }) {
  // More can be undone below, and less is asked first.
  const give = useAct("access.give");
  const start = useStart();
  const [less, setLess] = useState<LevelName>();
  const said = (level: LevelName, undo?: () => void) => toast({ text: t("{name} now has: {level}", { name: p.name, level: levels[level] }), ...(undo && { undo }) });
  const choose = (level: LevelName) => {
    if (order.indexOf(level) < order.indexOf(p.level)) setLess(level);
    else {
      const before = { place: p.place, to: p.to, level: p.level };
      const back = () => start("access.give", before).catch((e: Refused) => toast({ text: e.refusal.message, problem: true }));
      give.mutate({ place: p.place, to: p.to, level }, { onSuccess: () => said(level, () => void back()) });
    }
  };
  return (
    <span className="act">
      <select
        className="inline-select"
        aria-label={t("Access of {name}", { name: p.name })}
        value={less ?? (give.isPending ? give.variables.level : p.level)}
        disabled={give.isPending}
        onChange={(e) => choose(e.target.value as LevelName)}
      >
        {levelOptions("none", p.guest).map((o) => (
          <option key={o.value} value={o.value}>
            {o.name}
          </option>
        ))}
      </select>
      <RefusalText error={give.error} />
      <Dialog open={less !== undefined} label={t("Take access away")} onClose={() => setLess(undefined)}>
        {less && (
          <Form
            op="access.give"
            submit={t("Take access away")}
            lasting={t("This takes effect at once. Whoever manages this can give it back.")}
            input={(form) => ({ place: p.place, to: p.to, level: less, why: String(form.get("why")) })}
            onCancel={() => setLess(undefined)}
            onDone={() => {
              setLess(undefined);
              said(less);
            }}
          >
            <p>{t("{name} has: {before}. From now on: {after}.", { name: p.name, before: levels[p.level], after: levels[less] })}</p>
            <TextField name="why" label={t("Why")} tell={t("Whoever loses access is shown this and your name.")} maxLength={500} autoFocus />
          </Form>
        )}
      </Dialog>
    </span>
  );
}

/** Who took access away, when, and why (FAC-28). */
export function TakenAway(p: { taken: Taken }) {
  const { by, at, why, origin, out_of_team } = p.taken;
  const said = { who: by.member ? <By of={by} /> : t("an automatic change"), when: <Time at={at} /> };
  return (
    <p className="muted">
      {out_of_team ? rich("Taken out of the team by {who}, {when}.", said) : rich("Taken away by {who}, {when}.", said)}{" "}
      {why ? <q dir="auto">{why}</q> : origin.untrusted ? t("The reason is left out, because it is untrusted.") : t("No reason was given.")}
    </p>
  );
}

function GiveAccess(p: { place: string }) {
  const subjects = useSubjects();
  return (
    <FormButton op="access.give" input={(form) => ({ place: p.place, to: subjectFrom(String(form.get("to"))), level: String(form.get("level")) as LevelName })}>
      <Picker name="to" label={t("Member or team")} required options={subjects} />
      <SelectField name="level" label={t("What they can do")} options={levelOptions()} defaultValue="write" />
    </FormButton>
  );
}

/** Who has access to a place such as `repo:web`. Whoever manages it changes it here. */
export function PlaceAccess(p: { place: string; actions?: ReactNode; /** Only how many were given it, until someone asks. */ folded?: boolean }) {
  const read = useRead("access.place", { place: p.place });
  const members = useMembers();
  const teams = useTeams();
  const nameOf = (s: Subject) => (isMember(s) ? (members.get(s.member)?.name ?? t("Someone")) : t("{name} team", { name: teams.get(s.team) ?? s.team }));
  const restricted = read.data?.place.visibility === "private" || read.data?.place.visibility === "sealed";
  return (
    <>
    <Section
      title={t("Access")}
      folded={p.folded ?? false}
      {...(p.folded && read.data ? { note: number(read.data.given.length) } : {})}
      actions={
        read.data?.can_manage && (
          <div className="actions">
            {p.actions}
            <GiveAccess place={p.place} />
          </div>
        )
      }
    >
      <Loaded read={read}>
        {({ place, given, taken, can_manage }) => (
          <>
            <p className="muted">{visibilities[place.visibility]}</p>
            {given.length > 0 && (
              <Rows label={t("Given access")}>
                {given.map((g) => {
                  const name = nameOf(g.subject);
                  const guest = isMember(g.subject) && members.get(g.subject.member)?.role === "guest";
                  const level = guest && g.level === "manage" ? "write" : g.level;
                  const to = isMember(g.subject) ? `/members/m/${g.subject.member}` : `/members/t/${g.subject.team}`;
                  return (
                    <Row
                      key={keyOf(g.subject)}
                      to={to}
                      title={name}
                      lead={<Avatar member={isMember(g.subject) ? members.get(g.subject.member) : { id: g.subject.team, name, kind: "person" }} />}
                      {...(can_manage ? { actions: <LevelSelect place={p.place} to={g.subject} name={name} level={level} guest={guest} /> } : { meta: levels[level] })}
                    />
                  );
                })}
              </Rows>
            )}
            {taken.length > 0 && <h3>{t("Access taken away")}</h3>}
            {taken.length > 0 && (
              <Rows label={t("Access taken away")}>
                {taken.map((x) => (
                  <Row
                    key={keyOf(x.from)}
                    title={nameOf(x.from)}
                    lead={<Avatar member={isMember(x.from) ? members.get(x.from.member) : { id: x.from.team, name: nameOf(x.from), kind: "person" }} />}
                    meta={<TakenAway taken={x} />}
                    actions={
                      x.out_of_team && !isMember(x.from) ? (
                        <Act op="access.place_team" input={{ team: x.from.team, inside: p.place.slice("team:".length) }} label={t("Give it back")} undo={() => ({ op: "access.place_team", input: { team: isMember(x.from) ? "" : x.from.team, why: x.why ?? "" } })} />
                      ) : x.out_of_team && isMember(x.from) ? (
                        <Act op="access.add_to_team" input={{ team: p.place.slice("team:".length), member: x.from.member }} label={t("Give it back")} undo={() => ({ op: "access.remove_from_team", input: { team: p.place.slice("team:".length), member: isMember(x.from) ? x.from.member : "" } })} />
                      ) : (
                        <Act op="access.give" input={{ place: p.place, to: x.from, level: x.had }} label={t("Give it back")} undo={() => ({ op: "access.give", input: { place: p.place, to: x.from, level: given.find((g) => keyOf(g.subject) === keyOf(x.from))?.level ?? "none", why: x.why ?? "" } })} />
                      )
                    }
                  />
                ))}
              </Rows>
            )}
          </>
        )}
      </Loaded>
    </Section>
    {read.data && <PlacePublishing place={p.place} restricted={restricted} canManage={read.data.can_manage} />}
    </>
  );
}
