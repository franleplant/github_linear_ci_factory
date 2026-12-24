// Values that steps need and nobody can read back (WF-17).
import { KeyRound } from "lucide-react";
import { useAll } from "../../api/client";
import type { Secret, WorkbenchSecret } from "../../api/ops.gen";
import { list, rich, t } from "../../text";
import { Act, By, CheckField, FormButton, Loaded, Notice, Picker, Reference, SelectField, Tag, TextField, Time, Who, useSubjects } from "../../ui";
import { PlaceField, PlaceName, usePlaces, useWhere } from "./common";

const Trusts = () => <p className="hint">{t("Everyone who can change the code that runs with it, including scripts that a step calls, is trusted with it.")}</p>;
const listOf = (form: FormData, name: string) =>
  String(form.get(name) ?? "")
    .split(/[\s,]+/)
    .filter(Boolean);

const repoOf = (place: string) => place.slice("repo:".length);

/** Lets one person have it in their workbenches, who can then read it (CI-20). */
function Entrust(p: { secret: Secret }) {
  const people = useSubjects({ teams: false, agents: false });
  const repos = usePlaces().filter((x) => x.scope.startsWith("repo:"));
  const of = p.secret.place;
  return (
    <FormButton
      op="workbenches.allow_secret"
      editing={undefined}
      label={t("Allow in workbenches")}
      input={(form) => ({
        repo: of === "org" ? String(form.get("repo")) : repoOf(of),
        member: String(form.get("member")).slice("member:".length),
        secret: p.secret.name,
        they_can_read_it: form.get("read") !== null,
      })}
    >
      <p>{t("A workbench has no secrets, unless you allow one for the person who opens it. It gets it the next time it is opened.")}</p>
      <Picker name="member" label={t("Person")} options={people} required />
      {of === "org" && <SelectField name="repo" label={t("Repository")} options={repos.map((x) => ({ value: repoOf(x.scope), name: x.name }))} />}
      <CheckField name="read" label={t("This person will be able to read the value and keep it")} hint={t("So will every program that runs in the workbench. Taking the secret away later does not make anyone forget it.")} />
    </FormButton>
  );
}

function One(p: { secret: Secret; place: boolean; workbenches: WorkbenchSecret[] }) {
  const s = p.secret;
  const which = { place: s.place, name: s.name, ...(s.target ? { target: s.target } : {}) };
  return (
    <li className="secret">
      <div>
        <strong className="mono">{s.name}</strong>
        <span className="muted small run-meta">
          {p.place && <PlaceName scope={s.place} />}
          {s.target && <Tag>{t("Only for deployments to {target}", { target: s.target })}</Tag>}
          {s.branches.length > 0 && <Tag>{t("Only on {branches}", { branches: list(s.branches) })}</Tag>}
          {s.only_for.map((x) => (x.includes(":") ? <Reference key={x} subject={x} plain /> : null))}
        </span>
        <span className="muted small run-meta">
          <span>
            <By of={s.set_by} /> <Time at={s.set_at} />
          </span>
          <span>{s.used_at ? t("Used") : t("Never used")}</span>
          {s.used_at && <Time at={s.used_at} />}
        </span>
      </div>
      <span className="workflows-fact-actions">
        {/* Nothing can be overwritten unseen, because nobody sees the value before. */}
        <FormButton op="secrets.set" editing={undefined} label={t("Replace value")} input={(form) => ({ ...which, value: String(form.get("value")), branches: s.branches, only_for: s.only_for })}>
          <TextField name="value" label={t("New value")} type="password" autoComplete="new-password" required autoFocus />
          <Trusts />
        </FormButton>
        {!s.target && !s.place.startsWith("team:") && <Entrust secret={s} />}
        <Act op="secrets.remove" input={which} />
      </span>
      {p.workbenches.length > 0 && (
        <ul className="workflows-readers" aria-label={t("Who can read {name} in workbenches", { name: s.name })}>
          {p.workbenches.map((e) => (
            <li key={`${e.place} ${e.member}`}>
              <span>
                {rich("{who} can read it in their workbenches in {place}.", { who: <Who id={e.member} />, place: <PlaceName scope={e.place} /> })}{" "}
                {!e.holds && t("Not until it is allowed again, because what workbenches there are like has changed.")}
              </span>
              <Act op="workbenches.take_secret" input={{ repo: repoOf(e.place), member: e.member, secret: e.name }} label={t("Take away")} />
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}

export function Secrets() {
  const place = useWhere();
  const read = useAll("secrets.list", place ? { place } : {});
  const inWorkbenches = useAll("workbenches.secrets", place?.startsWith("repo:") ? { place } : {}).data?.items ?? [];
  const add = (
    <FormButton
      op="secrets.set"
      editing={undefined}
      label={t("New secret")}
      input={(form) => ({
        place: String(form.get("place")),
        name: String(form.get("name")),
        value: String(form.get("value")),
        branches: listOf(form, "branches"),
        ...(form.get("target") ? { target: String(form.get("target")) } : {}),
      })}
    >
      <PlaceField hint={t("Workflows of this place, and of places in it, can name it.")} />
      <TextField name="name" label={t("Name")} hint={t("Steps get it as an environment variable with this name.")} mono required autoFocus />
      <TextField name="value" label={t("Value")} hint={t("Nobody can read it back, you neither.")} type="password" autoComplete="new-password" required />
      <TextField name="branches" label={t("Only on these branches")} hint={t("Such as main or release/*. Any, if left empty.")} mono />
      <TextField name="target" label={t("Only for deployments to")} hint={t("A target of this place. It is then given only to deployments that were allowed.")} mono />
      <Trusts />
    </FormButton>
  );
  return (
    <Loaded
      read={read}
      empty={(r) =>
        r.items.length === 0 && (
          <Notice title={t("No secrets here")} icon={KeyRound}>
            <p>{t("Keep passwords and keys here instead of in code. A workflow has to name each one that it uses, and each use is recorded.")}</p>
            {add}
          </Notice>
        )
      }
    >
      {(r) => (
        <>
          <ul className="secrets" aria-label={t("Secrets")}>
            {r.items.map((s) => (
              <One key={s.id} secret={s} place={!place} workbenches={inWorkbenches.filter((e) => e.secret === s.id)} />
            ))}
          </ul>
          <div>{add}</div>
        </>
      )}
    </Loaded>
  );
}
