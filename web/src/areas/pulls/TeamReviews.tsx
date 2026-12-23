// How a team shares the reviews it is asked for (PR-7).
import { useRead } from "../../api/client";
import { plural, rich, t } from "../../text";
import { CheckField, FormButton, Section, SelectField, Who, useNames } from "../../ui";

export function TeamReviews(p: { team: string; members: string[]; manage: boolean }) {
  const now = useRead("pulls.team_reviews", { team: p.team }).data;
  const name = useNames();
  if (!now) return null;
  const { each, skip } = now;
  const away = skip.filter((m) => p.members.includes(m));
  const counts = [1, 2, 3, 4, 5].filter((n) => n <= Math.max(p.members.length, each, 1));
  return (
    <Section
      title={t("Reviews")}
      actions={
        p.manage && (
          <FormButton
            op="pulls.set_team_reviews"
            submit={t("Save")}
            editing={`team:${p.team}`}
            input={(form) => ({ team: p.team, each: Number(form.get("each")), skip: p.members.filter((m) => form.get(`skip-${m}`) === "on") })}
          >
            <SelectField
              name="each"
              label={t("When the team is asked for a review")}
              defaultValue={String(each)}
              options={[
                { value: "0", name: t("Ask everyone, and whoever has time does it") },
                ...counts.map((n) => ({ value: String(n), name: plural(n, { one: "Hand it to {n} member with the fewest waiting", other: "Hand it to {n} members with the fewest waiting" }) })),
              ]}
            />
            <fieldset className="choices">
              <legend>{t("Leave out for now")}</legend>
              {p.members.map((m) => (
                <CheckField key={m} name={`skip-${m}`} label={name(m)} defaultChecked={skip.includes(m)} />
              ))}
            </fieldset>
          </FormButton>
        )
      }
    >
      <p>{each === 0 ? t("A review asked of the team waits for whoever takes it.") : plural(each, { one: "Each review goes to {n} member, whoever has the fewest waiting.", other: "Each review goes to {n} members, those who have the fewest waiting." })}</p>
      {away.length > 0 && <p className="linked">{rich("Left out for now: {who}", { who: away.map((m) => <Who key={m} id={m} />) })}</p>}
    </Section>
  );
}
