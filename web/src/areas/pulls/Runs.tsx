// Checks, on exactly what would land.
import { useRead } from "../../api/client";
import { t } from "../../text";
import { Act, Loaded, Notice, Reference, Row, Rows, Section, StatusMark, Tag, Time } from "../../ui";
import { HandOver, Requests } from "./Requests";
import { isFinished } from "./state";
import type { Detail } from "./types";

const states = {
  waiting: ["paused", "wait", t("Has not settled yet")],
  passed: ["done", "good", t("Passed")],
  failed: ["failed", "bad", t("Failed")],
} as const;

export function Runs(p: { detail: Detail }) {
  const { pull: x } = p.detail;
  const read = useRead("pulls.checks", { pull: x.id });
  return (
    <>
      <Section title={t("Checks")} actions={!isFinished(x) && <Act op="pulls.try_merge" input={{ pull: x.id }} />}>
        <p className="muted">
          {x.landed
            ? t("On exactly the files that merged.")
            : t("On exactly the files that {branch} would have after merging this. When either side changes, they run again.", { branch: x.into })}
        </p>
        <Loaded
          read={read}
          empty={(c) =>
            c.checks.length === 0 && (
              <Notice title={t("No checks")}>
                <p>{c.tree ? t("No check has run on this, and no rule of the branch asks for one.") : t("The two branches do not go together, so there is nothing to run checks on. Settle the conflicts first.")}</p>
              </Notice>
            )
          }
        >
          {(c) => (
            <Rows label={t("Checks")}>
              {c.checks.map((k) => {
                const [mark, tone, name] = states[k.state];
                return (
                  <Row
                    key={k.check}
                    title={k.check}
                    meta={
                      <span className="pull-meta">
                        {k.required && <Tag>{t("Required")}</Tag>}
                        {k.run && <Reference subject={`run:${k.run}`} plain />}
                        {k.at != null && <Time at={k.at} />}
                      </span>
                    }
                    status={
                      <StatusMark mark={mark} tone={tone}>
                        {name}
                      </StatusMark>
                    }
                    actions={k.state === "failed" && !isFinished(x) && <HandOver pull={x.id} about={{ check: k.check }} />}
                  />
                );
              })}
            </Rows>
          )}
        </Loaded>
      </Section>
      <Requests pull={x.id} />
    </>
  );
}
