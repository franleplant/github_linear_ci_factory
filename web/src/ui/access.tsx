// Who can do what in a place, and giving it. Every area with places of its own shows this same
// part, so that access is read and changed the same way for a team, a repository and a channel.
import type { ReactNode } from "react";
import { useAct, useRead } from "../api/client";
import type { LevelName, Subject, VisibilityName } from "../api/ops.gen";
import { t } from "../text";
import { FormButton, type Option, Picker, SelectField } from "./form";
import { Row, Rows } from "./list";
import { Section } from "./page";
import { PlacePublishing } from "./publishing";
import { Loaded, RefusalText } from "./states";
import { toast } from "./toast";
import { Avatar, Who, useMembers } from "./who";

export const levels: Record<LevelName, string> = { none: t("No access"), read: t("Read"), write: t("Write"), manage: t("Manage") };
export const levelOptions = (from: LevelName = "read"): Option[] =>
  (["none", "read", "write", "manage"] as const).slice(from === "none" ? 0 : 1).map((l) => ({ value: l, name: levels[l] }));

export const visibilities: Record<VisibilityName, string> = {
  public: t("Everyone can read it, also outside the organization."),
  organization: t("Every member of the organization can read it. Guests cannot."),
  private: t("Only those listed here can read it, with owners and administrators."),
  sealed: t("Only those listed here can read it. Owners and administrators cannot."),
};

const isMember = (s: Subject): s is { member: string } => "member" in s;
export const keyOf = (s: Subject): string => (isMember(s) ? `member:${s.member}` : `team:${s.team}`);
/** The member or team that was picked with `useSubjects`. */
export function subjectFrom(key: string): Subject {
  const id = key.slice(key.indexOf(":") + 1);
  return key.startsWith("team:") ? { team: id } : { member: id };
}

/** Teams by handle. */
export function useTeams(): Map<string, string> {
  const teams = useRead("access.teams", {});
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

/** Changes a level where it is shown. */
export function LevelSelect(p: { place: string; to: Subject; name: string; level: LevelName }) {
  const give = useAct("access.give");
  return (
    <span className="act">
      <select
        className="inline-select"
        aria-label={t("Access of {name}", { name: p.name })}
        value={give.isPending ? give.variables.level : p.level}
        disabled={give.isPending}
        onChange={(e) => {
          const level = e.target.value as LevelName;
          give.mutate({ place: p.place, to: p.to, level }, { onSuccess: () => toast({ text: t("{name} now has: {level}", { name: p.name, level: levels[level] }) }) });
        }}
      >
        {levelOptions("none").map((o) => (
          <option key={o.value} value={o.value}>
            {o.name}
          </option>
        ))}
      </select>
      <RefusalText error={give.error} />
    </span>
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
export function PlaceAccess(p: { place: string; actions?: ReactNode }) {
  const read = useRead("access.place", { place: p.place });
  const members = useMembers();
  const teams = useTeams();
  const restricted = read.data?.place.visibility === "private" || read.data?.place.visibility === "sealed";
  return (
    <>
    <Section
      title={t("Access")}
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
        {({ place, given, can_manage }) => (
          <>
            <p className="muted">{visibilities[place.visibility]}</p>
            {given.length > 0 && (
              <Rows label={t("Given access")}>
                {given.map((g) => {
                  const name = isMember(g.subject) ? (members.get(g.subject.member)?.name ?? t("Someone")) : t("{name} team", { name: teams.get(g.subject.team) ?? g.subject.team });
                  const to = isMember(g.subject) ? `/members/m/${g.subject.member}` : `/members/t/${g.subject.team}`;
                  return (
                    <Row
                      key={keyOf(g.subject)}
                      to={to}
                      title={name}
                      lead={<Avatar member={isMember(g.subject) ? members.get(g.subject.member) : { id: g.subject.team, name, kind: "person" }} />}
                      {...(can_manage ? { actions: <LevelSelect place={p.place} to={g.subject} name={name} level={g.level} /> } : { meta: levels[g.level] })}
                    />
                  );
                })}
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
