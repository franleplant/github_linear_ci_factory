// Whether each part of the service works, and what waits while one does not (ADM-12).
import { useStatus } from "../../api/client";
import type { PartState } from "../../api/ops.gen";
import { fromServer, t } from "../../text";
import { Loaded, Notice, Page, Section, StatusMark, Time } from "../../ui";

const states: Record<PartState, { mark: "done" | "failed" | "warn"; tone: "good" | "bad" | "wait"; name: string }> = {
  working: { mark: "done", tone: "good", name: t("Works") },
  failing: { mark: "failed", tone: "bad", name: t("Does not work") },
  stuck: { mark: "warn", tone: "wait", name: t("Has not answered for a long time") },
};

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
            <ul className="service-parts" aria-label={t("Parts of the service")}>
              {s.parts.map((p) => (
                <li key={p.name}>
                  <StatusMark mark={states[p.state].mark} tone={states[p.state].tone}>
                    {fromServer(p.name)}
                  </StatusMark>
                  <span className="muted small">
                    {p.state === "working" ? (
                      states.working.name
                    ) : (
                      <>
                        {states[p.state].name}. {fromServer(p.holds_up)} {p.last_worked ? <>{t("It last worked")} <Time at={p.last_worked} />.</> : t("It has not worked since the service started.")}
                      </>
                    )}
                  </span>
                </li>
              ))}
            </ul>
            <p className="muted small">{t("This page looks again by itself. Nothing is lost while a part does not work: what waits goes on later.")}</p>
          </Section>
        )}
      </Loaded>
    </Page>
  );
}
