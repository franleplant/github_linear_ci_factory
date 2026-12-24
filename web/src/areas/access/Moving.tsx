// Putting a team inside another, or taking it out (ACC-15). Whoever does it sees first who gains and
// who loses access to what.
import { type ReactNode, useState } from "react";
import { useWouldAnswer } from "../../api/client";
import type { Ops, ReachChange } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { FormButton, Picker, Reference, RefusalText, TextField, Who, levels, useTeams } from "../../ui";

function Changes(p: { title: string; all: ReachChange[] }) {
  if (p.all.length === 0) return null;
  return (
    <>
      <p className="muted">{p.title}</p>
      <ul className="stacked">
        {p.all.map((c) => (
          <li key={c.member}>
            <Who id={c.member} /> <span className="muted">{t("{before}, then {after}", { before: levels[c.before], after: levels[c.after] })}</span>
          </li>
        ))}
      </ul>
    </>
  );
}

/** Who gains and who loses access to what, as the server worked it out. */
export function Reach(p: { said: Pick<Ops["access.place_team"]["output"], "changes" | "more" | "unseen">; children?: ReactNode }) {
  const { changes, more, unseen } = p.said;
  return (
    <div className="reach" role="status">
      {p.children}
      {changes.length === 0 && unseen === 0 && <p>{t("Nobody's access changes.")}</p>}
      {changes.map((c) => (
        <section key={c.place} aria-label={c.place}>
          <h3>
            <Reference subject={c.place} plain />
          </h3>
          <Changes title={t("Gain access")} all={c.gain} />
          <Changes title={t("Lose access")} all={c.lose} />
        </section>
      ))}
      {more && <p className="muted">{t("There are more changes than fit here.")}</p>}
      {unseen > 0 && <p className="muted">{plural(unseen, { one: "Access also changes at {n} place that you cannot see.", other: "Access also changes at {n} places that you cannot see." })}</p>}
    </div>
  );
}

/** What a move would change, asked of the server. */
function WhatChanges(p: { input: Ops["access.place_team"]["input"] }) {
  const would = useWouldAnswer("access.place_team", p.input, true);
  if (would.error) return <RefusalText error={would.error} />;
  if (!would.data) return <p className="muted">{t("Working out who gains and who loses access")}</p>;
  return <Reach said={would.data} />;
}

export const Why = () => <TextField name="why" label={t("Why")} hint={t("Whoever loses access is shown this and your name.")} maxLength={500} />;

/** Puts a team inside one that is chosen, or one that is chosen inside this team. */
export function MoveTeam(p: { name: string } & ({ team: string; from?: string | null | undefined } | { into: string; held: string[] })) {
  const teams = useTeams();
  const [other, setOther] = useState("");
  const own = "team" in p ? p.team : p.into;
  const left = "team" in p ? [p.from] : p.held;
  const input = (chosen: string) => ("team" in p ? { team: p.team, inside: chosen } : { team: chosen, inside: p.into });
  const leaves = "team" in p && !!p.from;
  return (
    <>
      <FormButton
        op="access.place_team"
        label={"team" in p ? t("Put inside another team") : t("Put a team inside")}
        submit={t("Put it inside")}
        input={(form) => ({ ...input(String(form.get("other"))), ...(leaves ? { why: String(form.get("why")) } : {}) })}
        onDone={() => setOther("")}
      >
        <p>{t("Everyone in the inner team also gets what the outer one was given, now and later.")}</p>
        <Picker name="other" label={"team" in p ? t("Outer team") : t("Inner team")} required options={[...teams].filter(([h]) => h !== own && !left.includes(h)).map(([value, name]) => ({ value, name }))} onPick={setOther} />
        {other && <WhatChanges input={input(other)} />}
        {leaves && <Why />}
      </FormButton>
      {"team" in p && p.from && <TakeOut team={p.team} name={p.name} from={teams.get(p.from) ?? p.from} />}
    </>
  );
}

export function TakeOut(p: { team: string; name: string; from: string }) {
  return (
    <FormButton op="access.place_team" label={t("Take out of {team}", { team: p.from })} submit={t("Take it out")} input={(form) => ({ team: p.team, why: String(form.get("why")) })}>
      <p>{t("{team} no longer gets what {outer} was given. What it was given itself stays.", { team: p.name, outer: p.from })}</p>
      <WhatChanges input={{ team: p.team }} />
      <Why />
    </FormButton>
  );
}
