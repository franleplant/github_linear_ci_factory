// What an agent keeps from one task to the next, to read, correct, accept and remove (FAC-18).
import { Check, Trash2 } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { Ops } from "../../api/ops.gen";
import { t } from "../../text";
import { Act, By, FormButton, Notice, Said, Section, Tag, TextField, Time, Who } from "../../ui";

type Entry = Ops["agents.memory"]["output"]["items"][number];

function One(p: { agent: string; e: Entry }) {
  const { e } = p;
  const which = { agent: p.agent, memory: e.id };
  return (
    <li>
      <Said text={e.text} />
      <p className="small muted">
        {e.from.length > 0 ? t("Learned from {places}", { places: e.from.join(", ") }) : t("Learned from its task alone")} · <Time at={e.at} />{" "}
        {e.run && <Link to={`/agents/run/${e.run}`}>{t("See the work")}</Link>}
        {e.corrected_by && (
          <>
            {" "}
            {t("Corrected by")} <By of={e.corrected_by} />
          </>
        )}
        {e.accepted && (
          <>
            {" "}
            {t("Accepted by")} <Who id={e.accepted.member} />
          </>
        )}
      </p>
      {e.held_back && (
        <p className="small">
          <Tag>{t("From outside")}</Tag> {t("Used only in work that is not trusted either, until a person accepts it.")}
        </p>
      )}
      <div className="actions">
        {e.held_back && e.can_change && <Act op="agents.accept_memory" input={which} label={t("Accept")} icon={Check} />}
        {e.can_change && (
          <FormButton op="agents.correct_memory" editing={`member:${which.agent}`} label={t("Correct")} submit={t("Save")} input={(form) => ({ ...which, text: String(form.get("text")) })}>
            <TextField name="text" label={t("What it should remember")} rows={4} defaultValue={e.text} required autoFocus />
          </FormButton>
        )}
        <Act op="agents.forget" input={which} label={t("Forget this")} icon={Trash2} compact />
      </div>
    </li>
  );
}

export function Memory(p: { agent: string; name: string; on: boolean }) {
  const [search, setSearch] = useState("");
  const [after, setAfter] = useState(0);
  const x = useRead("agents.memory", { agent: p.agent, ...(search ? { search } : {}), ...(after ? { after } : {}) }).data;
  const nothing = x?.items.length === 0;
  if (!x || (!p.on && nothing && !search)) return null;
  const clearable = x.items.length > 0 && x.items.every((e) => e.can_change) && !search;
  return (
    <Section title={t("Memory")} folded actions={clearable && <Act op="agents.forget" input={{ agent: p.agent }} label={t("Forget everything")} />}>
      <p className="small muted">{t("What it keeps from one task to the next. You see what came from places that you can read, and it uses each thing only for people who can read where that came from.")}</p>
      {!p.on && <Notice title={t("Its memory is off")}>{t("It keeps nothing new and uses none of this. Turn it on by editing the agent.")}</Notice>}
      {(!nothing || search) && (
        <span className="field">
          <input
            type="search"
            aria-label={t("Search its memory")}
            placeholder={t("Search its memory")}
            value={search}
            onChange={(e) => {
              setSearch(e.target.value);
              setAfter(0);
            }}
          />
        </span>
      )}
      {nothing ? (
        <p className="muted">{search ? t("Nothing it remembers has these words.") : t("{name} remembers nothing yet that you can see.", { name: p.name })}</p>
      ) : (
        <ul className="agents-memory" aria-label={t("What it remembers")}>
          {x.items.map((e) => (
            <One key={e.id} agent={p.agent} e={e} />
          ))}
        </ul>
      )}
      <div className="actions">
        {after > 0 && (
          <button type="button" className="button" onClick={() => setAfter(0)}>
            {t("Latest")}
          </button>
        )}
        {x.next != null && (
          <button type="button" className="button" onClick={() => setAfter(x.next ?? 0)}>
            {t("Earlier")}
          </button>
        )}
      </div>
    </Section>
  );
}
