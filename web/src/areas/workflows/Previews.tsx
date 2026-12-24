// Running copies of changes that people can try (CI-14), and terminals in the environment of a
// step (CI-17).
import { ExternalLink, SquareTerminal } from "lucide-react";
import { type ReactNode, Suspense, lazy } from "react";
import { useNavigate, useParams } from "react-router";
import { previewUrl, useAll, useRead } from "../../api/client";
import type { Door, StepRun } from "../../api/ops.gen";
import { rich, t } from "../../text";
import { Act, By, CheckField, EvidenceOf, Facts, FormButton, Loaded, Notice, ObjectPage, Reference, Row, Rows, Section, SelectField, Side, Tag, Time } from "../../ui";
import { Log } from "./Log";
import { Commit, PlaceName, Told, itemName, useWhere } from "./common";
import { DoorMark } from "./marks";

const Terminal = lazy(() => import("./Terminal"));

const OpenIt = (p: { door: Door; primary?: boolean }) => (
  <a className={p.primary ? "button primary" : "button"} href={previewUrl(p.door.id)} target="_blank" rel="noreferrer">
    <ExternalLink aria-hidden="true" />
    {t("Open preview")}
  </a>
);

/** Asks for a terminal where a step ran, for whoever may do that. */
export function OpenTerminal(p: { step: StepRun }) {
  const go = useNavigate();
  const { run, at, item } = p.step;
  return (
    <div className="workflows-fact-actions">
      <FormButton
        op="runs.open_terminal"
        icon={<SquareTerminal aria-hidden="true" />}
        input={(form) => ({ run, at, item, minutes: Number(form.get("minutes")), command_first: form.get("first") !== null })}
        onDone={(d) => void go(`/workflows/preview/${d.id}`)}
      >
        <p>{t("You get the same image, code, files and services as this step, on a machine of its own. The step's secrets are not there. What is typed and shown is kept in a log.")}</p>
        <CheckField name="first" label={t("Run the step's command first")} hint={t("Then you find what it left behind.")} defaultChecked={p.step.state === "failed"} />
        <SelectField
          name="minutes"
          label={t("Keep it open for")}
          defaultValue="30"
          options={[
            { value: "30", name: t("30 minutes") },
            { value: "60", name: t("1 hour") },
            { value: "240", name: t("4 hours") },
          ]}
        />
      </FormButton>
    </div>
  );
}

export function Previews() {
  const place = useWhere();
  const read = useAll("previews.list", place ? { place } : {});
  return (
    <Loaded
      read={read}
      empty={(r) =>
        r.items.length === 0 && (
          <Notice title={t("No previews yet")}>
            <p>{t("A preview is a running copy of a change that people can open and try. Give a workflow a step with preview and the port that your program serves on.")}</p>
          </Notice>
        )
      }
    >
      {(r) => (
        <Rows label={t("Previews")}>
          {r.items.map((d) => (
            <Row
              key={d.id}
              to={`/workflows/preview/${d.id}`}
              title={d.name}
              lead={<span className="workflows-lead"><DoorMark door={d} /></span>}
              meta={
                <span className="run-meta">
                  {d.kind === "terminal" && <Tag>{t("Terminal")}</Tag>}
                  {d.contents && <Commit id={d.contents.commit} />}
                  {d.branch && <bdi className="mono">{d.branch}</bdi>}
                  {!place && <PlaceName scope={d.place} />}
                  {d.opened_by.member && <By of={d.opened_by} />}
                  <Time at={d.created_at} />
                </span>
              }
            />
          ))}
        </Rows>
      )}
    </Loaded>
  );
}

export function OnePreview() {
  const { id = "" } = useParams();
  const read = useRead("previews.get", { preview: id });
  return (
    <Loaded read={read}>
      {(d) => {
        const terminal = d.kind === "terminal";
        const facts: [string, ReactNode][] = [
          ...(d.taken_from ? [[t("Machine of"), <By key="m" of={{ member: d.taken_from }} />] as [string, ReactNode]] : []),
          [t("Made from"), <Reference key="f" subject={`run:${d.from}`} plain />],
          ...(d.each ? [[t("Part"), <bdi key="i">{itemName(d.each)}</bdi>] as [string, ReactNode]] : []),
          [t("Where"), <PlaceName key="p" scope={d.place} />],
          ...(d.contents ? [[t("Commit"), <Commit key="c" id={d.contents.commit} />] as [string, ReactNode]] : []),
          ...(d.branch ? [[t("Branch"), <bdi key="b" className="mono">{d.branch}</bdi>] as [string, ReactNode]] : []),
          ...(d.opened_by.member ? [[t("Asked by"), <By key="w" of={d.opened_by} />] as [string, ReactNode]] : []),
          [t("Created"), <Time key="t" at={d.created_at} />],
          ...(d.state === "open" && d.until ? [[t("Closes"), <Time key="u" at={d.until} />] as [string, ReactNode]] : []),
          ...(d.closed_at ? [[t("Closed"), <Time key="x" at={d.closed_at} />] as [string, ReactNode]] : []),
        ];
        return (
          <ObjectPage
            key={d.id}
            subject={`${d.kind}:${d.id}`}
            title={d.name}
            crumbs={[
              { name: t("Workflows"), to: "/workflows/runs" },
              { name: t("Previews"), to: "/workflows/previews" },
            ]}
            status={<DoorMark door={d} />}
            facts={
              <>
                {terminal && <Tag>{t("Terminal")}</Tag>}
                {d.contents && <Commit id={d.contents.commit} />}
              </>
            }
            actions={
              <>
                {d.state === "open" && !terminal && <OpenIt door={d} primary />}
                {d.state === "closed" && d.taken_from ? null : d.state === "closed" ? (
                  <Act op="previews.start_again" input={{ preview: d.id }} primary {...(terminal ? { label: t("Open it again") } : {})} />
                ) : (
                  <Act op="previews.close" input={{ preview: d.id }} {...(terminal ? { label: d.taken_from ? t("Hand the machine back") : t("Close terminal") } : {})} />
                )}
              </>
            }
            side={
              <Side title={terminal ? t("About this terminal") : t("About this preview")}>
                <Facts facts={facts} />
              </Side>
            }
          >
            {d.note && (
              <p className="run-note" data-state={d.state}>
                <Told text={d.note} />
              </p>
            )}
            {d.state === "starting" && <p className="muted">{d.taken_from ? t("The agent's machine lets you in within a few seconds.") : terminal ? t("A machine is getting the step's environment ready.") : t("A machine is getting it ready. It can be opened as soon as it answers.")}</p>}
            {d.state === "open" && terminal && (
              <Suspense fallback={<p className="muted">{t("Connecting to the machine.")}</p>}>
                <Terminal key={d.run} id={d.id} name={d.name} />
              </Suspense>
            )}
            {d.state === "open" && !terminal && (
              <p>
                {d.until
                  ? rich("Whoever can see this page can open it and try the change. It closes {when}, or as soon as a newer version takes its place.", { when: <Time at={d.until} /> })
                  : t("Whoever can see this page can open it and try the change.")}
              </p>
            )}
            {!terminal && <EvidenceOf subject={`preview:${d.id}`} />}
            {!(terminal && d.state === "open") && d.run && (
              <Section title={terminal ? t("What was typed and shown") : t("What it writes")}>
                <Log key={d.run} run={d.run} at={d.at} item={d.taken_from ? d.item : 0} attempt={d.attempt ?? 1} live={d.state !== "closed"} failed={false} label={t("Log of {step}", { step: d.name })} />
              </Section>
            )}
          </ObjectPage>
        );
      }}
    </Loaded>
  );
}
