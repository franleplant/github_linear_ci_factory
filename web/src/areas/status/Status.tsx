// Whether each part of the service works, and what waits while one does not (ADM-12).
import { useStatus } from "../../api/client";
import type { Ops, PartState } from "../../api/ops.gen";
import { fromServer, plural, t } from "../../text";
import { Loaded, Notice, Page, Section, StatusMark, Time } from "../../ui";

const states: Record<PartState, { mark: "done" | "failed" | "warn"; tone: "good" | "bad" | "wait"; name: string }> = {
  working: { mark: "done", tone: "good", name: t("Works") },
  failing: { mark: "failed", tone: "bad", name: t("Does not work") },
  stuck: { mark: "warn", tone: "wait", name: t("Has not answered for a long time") },
};

type Part = Ops["status.get"]["output"]["parts"][number];
function Parts(p: { parts: Part[]; label: string }) {
  if (p.parts.length === 0) return null;
  return (
    <ul className="service-parts" aria-label={p.label}>
      {p.parts.map((x) => (
        <li key={x.name}>
          <StatusMark mark={states[x.state].mark} tone={states[x.state].tone}>
            {fromServer(x.name)}
          </StatusMark>
          {x.state !== "working" && (
            <span className="muted small">
              {states[x.state].name}. {fromServer(x.holds_up)} {x.last_worked ? <>{t("It last worked")} <Time at={x.last_worked} />.</> : t("It has not worked since the service started.")}
            </span>
          )}
        </li>
      ))}
    </ul>
  );
}

/** What does not work is what someone comes for, so what works is counted and waits behind that. */
export function Status() {
  const read = useStatus();
  return (
    <Page title={t("Status")}>
      {/* What it said last says nothing about now. */}
      {read.error && read.data && (
        <Notice title={t("Plumbline does not answer")} state="error">
          <p>{read.error.message}</p>
        </Notice>
      )}
      <Loaded read={read}>
        {(s) => (
          <Section title={s.all_working ? t("Everything works") : t("Some parts do not work")}>
            <Parts parts={s.parts.filter((p) => p.state !== "working")} label={t("Parts that do not work")} />
            <details>
              <summary>{plural(s.parts.filter((p) => p.state === "working").length, { one: "{n} part works", other: "{n} parts work" })}</summary>
              <Parts parts={s.parts.filter((p) => p.state === "working")} label={t("Parts that work")} />
            </details>
            <p className="muted small">{t("This page looks again by itself. Nothing is lost while a part does not work: what waits goes on later.")}</p>
          </Section>
        )}
      </Loaded>
    </Page>
  );
}
