// What may be spent, and what was (G16).
import { useAll, useRead } from "../../api/client";
import type { Budget } from "../../api/ops.gen";
import { rich, t } from "../../text";
import { FormButton, Loaded, Notice, Reference, TextField, Time } from "../../ui";
import { PlaceField, PlaceName, dollars, useWhere } from "./common";
import { Money } from "./Run";
import { Short } from "./Short";

const Fields = (p: { budget?: Budget }) => (
  <>
    <TextField name="dollars" label={t("Dollars")} type="number" required autoFocus {...(p.budget ? { defaultValue: String((p.budget.limit - (p.budget.extra ?? 0)) / 1e6) } : {})} />
    <TextField name="days" label={t("Days until it starts again from nothing")} type="number" required defaultValue={String((p.budget?.period ?? 30 * 86_400_000) / 86_400_000)} />
  </>
);
const amounts = (form: FormData) => ({ dollars: Number(form.get("dollars")), days: Number(form.get("days")) || 30 });

export function Budgets() {
  const place = useWhere();
  const read = useAll("budgets.list", place ? { place } : {});
  // Nobody can name a limit without knowing what is usual.
  const lately = useRead("usage.costs", { days: 30, ...(place ? { place } : {}) }).data?.all;
  const spent = lately && <p className="muted">{t("In the last 30 days {amount} was spent.", { amount: dollars(lately.models + lately.machines) })}</p>;
  const add = (
    <FormButton op="budgets.set" editing={undefined} input={(form) => ({ budget: String(form.get("place")), ...amounts(form) })}>
      <PlaceField hint={t("Every run in it draws on it. One workflow gets its own on its page.")} />
      <Fields />
      {spent}
    </FormButton>
  );
  return (
    <Loaded
      read={read}
      empty={(r) =>
        r.items.length === 0 && (
          <Notice title={t("Nobody has set a budget")}>
            <p>{t("Each run has a limit of its own already. A budget also limits what all runs of a place cost together. Work that does not fit is paused, not lost.")}</p>
            {spent}
            {add}
          </Notice>
        )
      }
    >
      {(r) => (
        <>
          <ul className="budgets" aria-label={t("Budgets")}>
            {r.items.map((b) => (
              <li key={b.id}>
                <div>
                  <strong>{b.id.startsWith("workflow:") ? <Reference subject={b.id} plain /> : <PlaceName scope={b.id} />}</strong>
                  {b.period && <span className="muted small">{rich("Starts again {when}", { when: <Time at={b.since + b.period} /> })}</span>}
                </div>
                <Money money={b} />
                {(b.extra ?? 0) > 0 && <span className="muted small">{t("{amount} of it is only for now", { amount: dollars(b.extra ?? 0) })}</span>}
                <FormButton op="budgets.set" editing={`budget:${b.id}`} label={t("Change")} input={(form) => ({ budget: b.id, ...amounts(form) })}>
                  <Fields budget={b} />
                </FormButton>
                {(b.told === "up" || (b.first ?? []).length > 0) && <Short budget={b.id} />}
              </li>
            ))}
          </ul>
          <div>{add}</div>
        </>
      )}
    </Loaded>
  );
}
