// Another agent like one that works well: the same instructions, tools, places, limits and skills under a new
// name. Whoever adds one to a team that has some already does not describe it from nothing.
import { useState } from "react";
import { useNavigate } from "react-router";
import { useRead } from "../../api/client";
import { t } from "../../text";
import { FormButton, SelectField, TextField } from "../../ui";

/** "Drawer 2" after "Drawer", and "Drawer 3" after "Drawer 2". The first that nobody has. */
function nextName(name: string, taken: string[]): string {
  const base = name.replace(/ \d+$/, "");
  for (let n = 2; ; n++) if (!taken.includes(`${base} ${n}`)) return `${base} ${n}`;
}

export function Another(p: { /** Chosen in the form, if left out. */ like?: { id: string; name: string } }) {
  const go = useNavigate();
  const agents = (useRead("agents.list", {}).data?.items ?? []).filter((a) => !a.outside);
  const [chosen, setChosen] = useState("");
  const like = p.like ?? agents.map((a) => a.member).find((m) => m.id === chosen) ?? agents[0]?.member;
  if (!like) return null;
  const names = agents.map((a) => a.member.name);
  return (
    <FormButton op="agents.another" label={p.like ? t("Add another like it") : t("Like one that is there")} submit={t("Add")} input={(form) => ({ agent: like.id, name: String(form.get("name")).trim() })} onDone={(x) => void go(`/agents/a/${x.agent.id}`)}>
      {!p.like && <SelectField name="like" label={t("Like")} onChange={setChosen} defaultValue={like.id} options={agents.map((a) => ({ value: a.member.id, name: a.member.name }))} />}
      <TextField key={like.id} name="name" label={t("Name")} required maxLength={60} defaultValue={nextName(like.name, names)} autoFocus={p.like !== undefined} />
      <p className="muted">{t("It gets the same instructions, tools, places, limits and skills. What the other one remembers stays with that one.")}</p>
    </FormButton>
  );
}
