// What an agent is given when it starts on a ticket, as the agent gets it (TKT-15).
import { useState } from "react";
import { useParams } from "react-router";
import { useRead } from "../../api/client";
import { number, plural, t } from "../../text";
import { Loaded, Page, Reference, Said, Section } from "../../ui";

const sizes = [4000, 24_000, 100_000];

export function StartingContext() {
  const { id = "" } = useParams();
  const [limit, setLimit] = useState(24_000);
  const read = useRead("tickets.context", { ticket: id, limit });
  const ticket = useRead("tickets.get", { ticket: id }).data?.ticket;
  return (
    <Page
      title={t("What an agent starts with")}
      crumbs={[
        { name: t("Tickets"), to: "/tickets" },
        { name: ticket?.title ?? id, to: `/tickets/t/${id}` },
      ]}
      actions={
        <label className="field limit">
          {t("At most")}
          <select value={limit} onChange={(e) => setLimit(Number(e.target.value))}>
            {sizes.map((n) => (
              <option key={n} value={n}>
                {t("{n} characters", { n: number(n) })}
              </option>
            ))}
          </select>
        </label>
      }
    >
      <Loaded read={read}>
        {(c) => (
          <>
            <p className="muted">{t("An agent chooses how much it can read. The most important comes first, and it is told what did not fit and how to get it. This is {size} characters.", { size: c.size })}</p>
            {c.sections.map((s, i) => (
              <section key={i} className="given">
                <header>
                  <h2 dir="auto">{s.title}</h2>
                  <Reference subject={s.from} plain />
                </header>
                <Said text={s.text} />
              </section>
            ))}
            {c.left_out.length > 0 && (
              <Section title={t("Left out")}>
                <ul className="plain">
                  {c.left_out.map((l, i) => (
                    <li key={i}>
                      <span dir="auto">{l.what}</span>{" "}
                      <span className="muted small">
                        {l.size > 0 && plural(l.size, { one: "{n} character", other: "{n} characters" })} <span className="mono">{l.operation}</span>
                      </span>
                    </li>
                  ))}
                </ul>
              </Section>
            )}
          </>
        )}
      </Loaded>
    </Page>
  );
}
