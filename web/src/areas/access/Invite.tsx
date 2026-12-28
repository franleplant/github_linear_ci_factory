// Inviting someone, from the members' page or from wherever a person is known already.
import { UserPlus } from "lucide-react";
import { useState } from "react";
import { useSearchParams } from "react-router";
import { org } from "../../api/client";
import type { LevelName, RoleName } from "../../api/ops.gen";
import { t } from "../../text";
import { Copyable, Dialog, FormButton, SelectField, TextField, levelOptions, longSecret, toast, useSecret, useTeams } from "../../ui";
import { roleOptions } from "./roles";

/** `email` is that of someone who is known already, such as from an import. */
export function Invite(p: { email?: string; name?: string; team?: string }) {
  const [params] = useSearchParams();
  const teams = useTeams();
  // Whoever is in no team finds little. With only one there is nothing to choose.
  const team = p.team ?? (teams.size === 1 ? [...teams.keys()][0] : undefined) ?? "";
  const { secret, hash, next } = useSecret(longSecret);
  const [link, setLink] = useState("");
  const [how, setHow] = useState("email");
  return (
    <>
      <FormButton
        op="access.invite"
        {...(p.email ? { label: t("Invite {name}", { name: p.name ?? p.email }), short: t("Invite") } : { label: t("Invite someone"), primary: true, icon: <UserPlus aria-hidden="true" />, begun: params.has("invite") })}
        submit={how === "email" ? t("Send invitation") : t("Create link")}
        input={(form) => {
          const team = String(form.get("team"));
          return {
            ...(how === "email" ? { email: String(form.get("email")).trim() } : { hash }),
            role: String(form.get("role")) as RoleName,
            ...(team ? { place: `team:${team}`, level: String(form.get("level")) as LevelName } : {}),
          };
        }}
        onDone={(v) => {
          if (!v.hash) {
            toast({ text: t("The invitation is sent"), to: "/members/invitations", label: t("Invitations") });
            return;
          }
          setLink(`${location.origin}/join/${org()}#${secret}`);
          next();
        }}
      >
        {!p.email && (
          <fieldset className="choices">
          <legend>{t("How they get it")}</legend>
          {[
            ["email", t("By email")],
            ["link", t("A link you pass on")],
          ].map(([value, name]) => (
            <label key={value}>
              <input type="radio" name="how" checked={how === value} onChange={() => setHow(value ?? "email")} />
              {name}
            </label>
          ))}
        </fieldset>
        )}
        {how === "email" ? (
          <TextField name="email" label={t("Email address")} hint={t("Only whoever has this address can accept.")} type="email" required autoFocus defaultValue={p.email ?? ""} />
        ) : (
          <p className="hint">{t("Whoever has the link can join, until it is used once or a week has passed. Pass it on in private.")}</p>
        )}
        <SelectField name="role" label={t("Role")} hint={t("A guest sees only what they are invited to.")} options={roleOptions} />
        <SelectField key={team} name="team" defaultValue={team} label={t("Team")} hint={t("They are in it at once, with its channels and its code. With Read, or as a guest, they only get access to it.")} options={[{ value: "", name: t("None for now") }, ...[...teams].map(([value, name]) => ({ value, name }))]} />
        <SelectField name="level" label={t("What they can do there")} options={levelOptions()} defaultValue="write" />
      </FormButton>
      <Dialog open={link !== ""} label={t("Your invitation link")} onClose={() => setLink("")}>
        <div className="dialog-body">
          <Copyable label={t("Link")} tell={t("It is not shown again. If it gets lost, withdraw the invitation and make another.")} value={link} />
        </div>
      </Dialog>
    </>
  );
}

