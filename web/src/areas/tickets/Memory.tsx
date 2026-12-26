// Lasting facts about a team's work, which agents start with (TKT-16).
import { Brain, Search } from "lucide-react";
import { useDeferredValue, useState } from "react";
import { useParams } from "react-router";
import { useRead } from "../../api/client";
import type { Found } from "../../api/ops.gen";
import { plural, rich, t } from "../../text";
import { Act, By, FormButton, Loaded, Notice, Page, Reference, Said, Tag, TextField, Time } from "../../ui";

/** One fact, wherever someone found it. */
export function OneRemembered() {
  const { id = "" } = useParams();
  const read = useRead("memory.get", { fact: id });
  return (
    <Loaded read={read}>
      {(x) => (
        <Page title={x.word ? t("What “{word}” means", { word: x.word }) : t("Saved fact")} crumbs={[{ name: t("Tickets"), to: "/tickets" }, ...(x.place.startsWith("team:") ? [{ name: t("Memory"), to: `/tickets/${x.place.slice(5)}/memory` }] : [])]}>
          <p className="muted">{x.retired ? t("Agents no longer get this.") : t("Agents that start on work that this fits get it with their task.")}</p>
          <ul className="memory">
            <OneFact fact={x} />
          </ul>
        </Page>
      )}
    </Loaded>
  );
}

export function Remember(p: { team: string }) {
  return (
    <FormButton
      op="memory.save"
      primary
      icon={<Brain aria-hidden="true" />}
      input={(form) => ({ place: `team:${p.team}`, text: String(form.get("text")), source: String(form.get("source") ?? "").trim() || null })}
    >
      <TextField name="text" label={t("What holds")} hint={t("One fact, such as: the test database must be reset by hand.")} required autoFocus rows={3} />
      <TextField name="source" label={t("Where you learned it")} hint={t("Such as ticket:k3f9.")} />
    </FormButton>
  );
}

function OneFact(p: { fact: Found }) {
  const x = p.fact;
  const which = { fact: x.id };
  const { retired } = x;
  return (
    <li id={x.id}>
      {x.word && <strong dir="auto">{x.word}</strong>}
      <Said text={x.text} />
      {retired && (
        <div className="muted small">
          <p>{rich("{who} said {when} that it no longer holds:", { who: <By key="who" of={retired.by} />, when: <Time key="when" at={retired.at} /> })}</p>
          <Said text={retired.reason} />
        </div>
      )}
      <p className="ticket-meta muted small">
        <By of={x.by} />
        <span>{rich("confirmed {when}", { when: <Time key="when" at={x.confirmed_at} /> })}</span>
        {x.source && <Reference subject={x.source} plain />}
        {x.untrusted && <Tag tone="wait">{t("From outside, not accepted")}</Tag>}
      </p>
      <div className="fact-actions">
        {retired ? (
          <Act op="memory.restore" input={which} />
        ) : (
          <>
            {x.untrusted && <Act op="memory.accept" input={which} />}
            <Act op="memory.confirm" input={which} done={t("Confirmed")} />
            <FormButton op="memory.correct" editing={`memory:${x.id}`} label={t("Correct")} input={(form) => ({ fact: x.id, text: String(form.get("text")) })}>
              <TextField name="text" label={t("What holds")} required autoFocus rows={3} defaultValue={x.text} />
            </FormButton>
            <FormButton op="memory.retire" label={t("Retire")} input={(form) => ({ fact: x.id, reason: String(form.get("reason")) })}>
              <TextField name="reason" label={t("Why it no longer holds")} required autoFocus rows={2} />
            </FormButton>
          </>
        )}
      </div>
      {x.earlier.length > 0 && (
        <details>
          <summary>{plural(x.earlier.length, { one: "Said something else before", other: "Said something else before, {n} times" })}</summary>
          <ul className="plain">
            {x.earlier.map((e) => (
              <li key={e.at}>
                <Said text={e.text} />
                <p className="muted small">
                  <By of={e.by} /> <Time at={e.at} />
                </p>
              </li>
            ))}
          </ul>
        </details>
      )}
    </li>
  );
}

export function Memory(p: { team: string }) {
  const [text, setText] = useState("");
  const [retired, setRetired] = useState(false);
  const wanted = useDeferredValue(text.trim());
  const read = useRead("memory.search", { places: [`team:${p.team}`], text: wanted, retired, untrusted: true, limit: 100 });
  return (
    <>
      <search className="memory-search">
        <span className="field with-icon">
          <Search aria-hidden="true" />
          <input type="search" aria-label={t("Search memory")} placeholder={t("Search memory")} value={text} dir="auto" onChange={(e) => setText(e.target.value)} />
        </span>
        <label className="check">
          <input type="checkbox" checked={retired} onChange={(e) => setRetired(e.target.checked)} />
          {t("What no longer holds")}
        </label>
      </search>
      <Loaded read={read}>
        {(r) =>
          r.facts.length ? (
            <ul className="memory" aria-label={t("Memory")}>
              {r.facts.map((x) => (
                <OneFact key={x.id} fact={x} />
              ))}
            </ul>
          ) : wanted ? (
            <Notice title={t("Nothing matches")}>
              <p>{t("Try fewer or other words.")}</p>
            </Notice>
          ) : retired ? (
            <Notice title={t("Nothing was retired")}>
              <p>{t("A fact that stops being true is kept here, with the reason.")}</p>
            </Notice>
          ) : (
            <Notice title={t("Nothing is remembered yet")}>
              <p>{t("Agents and people save what they learn about the work, and every agent that starts on a ticket gets what fits it. Save the first fact.")}</p>
            </Notice>
          )
        }
      </Loaded>
    </>
  );
}
