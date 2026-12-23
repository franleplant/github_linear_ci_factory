// Values that steps need and nobody can read back (WF-17).
import { KeyRound } from "lucide-react";
import { useRead } from "../../api/client";
import type { Secret } from "../../api/ops.gen";
import { list, t } from "../../text";
import { Act, By, FormButton, Loaded, Notice, Reference, Tag, TextField, Time } from "../../ui";
import { PlaceField, PlaceName, useWhere } from "./common";

const Trusts = () => <p className="hint">{t("Everyone who can change the code that runs with it, including scripts that a step calls, is trusted with it.")}</p>;
const listOf = (form: FormData, name: string) =>
  String(form.get(name) ?? "")
    .split(/[\s,]+/)
    .filter(Boolean);

function One(p: { secret: Secret; place: boolean }) {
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
        <Act op="secrets.remove" input={which} />
      </span>
    </li>
  );
}

export function Secrets() {
  const place = useWhere();
  const read = useRead("secrets.list", place ? { place } : {});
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
              <One key={s.id} secret={s} place={!place} />
            ))}
          </ul>
          <div>{add}</div>
        </>
      )}
    </Loaded>
  );
}
