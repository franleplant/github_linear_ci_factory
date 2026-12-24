// A team whose people are those of a group of the identity provider (ACC-15). Whoever links it sees
// first who joins and leaves, and who gains and loses access to what.
import { useState } from "react";
import { useRead, useWouldAnswer } from "../../api/client";
import type { Ops } from "../../api/ops.gen";
import { plural, rich, t } from "../../text";
import { Act, FormButton, Picker, RefusalText, Who } from "../../ui";
import { Reach, Why } from "./Moving";

function People(p: { title: string; all: string[] }) {
  if (p.all.length === 0) return null;
  return (
    <section>
      <h3>{p.title}</h3>
      <ul className="stacked">
        {p.all.slice(0, 50).map((id) => (
          <li key={id}>
            <Who id={id} />
          </li>
        ))}
      </ul>
      {p.all.length > 50 && <p className="muted">{plural(p.all.length - 50, { one: "and {n} more", other: "and {n} more" })}</p>}
    </section>
  );
}

function WhatChanges(p: { input: Ops["access.follow_group"]["input"] }) {
  const would = useWouldAnswer("access.follow_group", p.input, true);
  if (would.error) return <RefusalText error={would.error} />;
  if (!would.data) return <p className="muted">{t("Working out who gains and who loses access")}</p>;
  return (
    <Reach said={would.data}>
      <People title={t("Join the team")} all={would.data.joins} />
      <People title={t("Leave the team")} all={would.data.leaves} />
    </Reach>
  );
}

/** Only there if the provider has told of any groups. */
export function FollowGroup(p: { team: string; follows: string | undefined }) {
  const groups = useRead("access.groups", { team: p.team });
  const [group, setGroup] = useState("");
  const others = (groups.data ?? []).filter((g) => g.id !== p.follows);
  if (others.length === 0) return null;
  return (
    <FormButton
      op="access.follow_group"
      label={p.follows ? t("Follow another group") : t("Follow a group")}
      submit={t("Follow it")}
      input={(form) => ({ team: p.team, group: String(form.get("group")), why: String(form.get("why")) })}
      onDone={() => setGroup("")}
    >
      <p>{t("The people in the team are then those in the group, now and whenever the identity provider changes it. Agents in the team stay.")}</p>
      <Picker name="group" label={t("Group of the identity provider")} required options={others.map((g) => ({ value: g.id, name: g.name, note: plural(g.people, { one: "{n} person", other: "{n} people" }) }))} onPick={setGroup} />
      {group && <WhatChanges input={{ team: p.team, group }} />}
      <Why />
    </FormButton>
  );
}

export function Followed(p: { team: string; group: { name: string }; manage: boolean }) {
  return (
    <div className="actions">
      <p className="muted">{rich("The people in this team are those in the group {group} of the identity provider. They are added and removed there.", { group: <bdi className="strong">{p.group.name}</bdi> })}</p>
      {p.manage && <Act op="access.follow_group" input={{ team: p.team }} label={t("Stop following it")} asks={t("Everyone in the team stays. From then on, people are added and removed here.")} />}
    </div>
  );
}
