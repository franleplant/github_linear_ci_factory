// Places to work: a running environment on a branch, with a terminal, for whoever opened it (CI-20).
import { Download, Laptop } from "lucide-react";
import { type ReactNode, Suspense, lazy } from "react";
import { useNavigate, useParams } from "react-router";
import { unpushedUrl, useAll, useRead } from "../../api/client";
import type { Door } from "../../api/ops.gen";
import { list, plural, rich, t } from "../../text";
import { Act, By, CodeSnippet, Facts, Loaded, Notice, ObjectPage, Reference, Row, Rows, Section, Side, Time, Who } from "../../ui";
import { Log } from "./Log";
import { Commit, PlaceName, Told, Untrusted, useWhere } from "./common";
import { DoorMark } from "./marks";

const Terminal = lazy(() => import("./Terminal"));

/** Opens a workbench of one's own on this branch, or goes to the one that is there. */
export function OpenWorkbench(p: { repo: string; branch: string; label?: string; primary?: boolean }) {
  const go = useNavigate();
  return (
    <Act
      op="workbenches.open"
      input={{ repo: p.repo, branch: p.branch }}
      icon={Laptop}
      {...(p.label ? { label: p.label } : {})}
      {...(p.primary ? { primary: true } : {})}
      onDone={(d) => void go(`/workflows/workbench/${d.id}`)}
    />
  );
}

/** Until when what was not pushed is there, for one that is closed. */
const Kept = (p: { door: Door }) =>
  p.door.workbench?.kept_until ? rich(p.door.workbench.saved_at ? "What was not pushed is kept until {when}." : "Nothing was left to push. It is removed {when}.", { when: <Time at={p.door.workbench.kept_until} /> }) : null;

export function Workbenches() {
  const place = useWhere();
  const read = useAll("workbenches.list", place ? { place } : {});
  return (
    <Loaded
      read={read}
      empty={(r) =>
        r.items.length === 0 && (
          <Notice title={t("No workbenches yet")}>
            <p>{t("A workbench is a running environment on a branch, with the repository's dependencies ready and a terminal. Open one from the files of a repository.")}</p>
          </Notice>
        )
      }
    >
      {(r) => (
        <Rows label={t("Workbenches")}>
          {r.items.map((d) => (
            <Row
              key={d.id}
              to={`/workflows/workbench/${d.id}`}
              title={d.name}
              lead={<span className="workflows-lead"><DoorMark door={d} /></span>}
              meta={
                <span className="run-meta">
                  {!place && <PlaceName scope={d.place} />}
                  <By of={d.opened_by} />
                  {d.state === "closed" ? <bdi><Kept door={d} /></bdi> : d.workbench && <bdi>{rich("Last used {when}", { when: <Time at={d.workbench.used_at} /> })}</bdi>}
                </span>
              }
            />
          ))}
        </Rows>
      )}
    </Loaded>
  );
}

/** How to get in with an editor on one's own computer. The settings are the same for every workbench. */
function OwnEditor(p: { id: string }) {
  const host = `${p.id}.workbench`;
  return (
    <Section title={t("Use your own editor")}>
      <p>{t("It gets in over SSH, as you. Do this once on your computer, where the command line program is signed in:")}</p>
      <CodeSnippet language="sh" text="plumbline connect --setup >> ~/.ssh/config" />
      <p>
        <a className="button" href={`vscode://vscode-remote/ssh-remote+${host}/work`}>
          <Laptop aria-hidden="true" />
          {t("Open in VS Code")}
        </a>
      </p>
      <p>{t("Any other editor or program that speaks SSH uses this name. The files are in /work.")}</p>
      <CodeSnippet language="sh" text={`ssh ${host}`} />
      <p className="muted small">{t("While an editor is connected, the workbench counts as used. Close the editor when you stop working.")}</p>
    </Section>
  );
}

export function OneWorkbench() {
  const { id = "" } = useParams();
  const go = useNavigate();
  const me = useRead("access.me", {}).data?.id;
  const read = useRead("previews.get", { preview: id });
  return (
    <Loaded read={read}>
      {(d) => {
        const w = d.workbench;
        const mine = d.opened_by.member === me;
        const agents = d.opened_by.run != null;
        const { repo = "" } = d.contents ?? {};
        const branch = d.branch ?? "";
        const facts: [string, ReactNode][] = [
          [t("Repository"), <PlaceName key="p" scope={d.place} />],
          [t("Branch"), <bdi key="b" className="mono">{branch}</bdi>],
          ...(d.contents ? [[t("Began at"), <Commit key="c" id={d.contents.commit} />] as [string, ReactNode]] : []),
          [t("Opened by"), <By key="w" of={d.opened_by} />],
          ...(d.opened_at ? [[t("Opened"), <Time key="o" at={d.opened_at} />] as [string, ReactNode]] : []),
          ...(w?.secrets?.length ? [[t("Secrets in it"), <bdi key="k" className="mono">{list(w.secrets)}</bdi>] as [string, ReactNode]] : []),
          ...(w?.saved_at ? [[t("Last kept"), <Time key="s" at={w.saved_at} />] as [string, ReactNode]] : []),
          ...(d.closed_at ? [[t("Closed"), <Time key="x" at={d.closed_at} />] as [string, ReactNode]] : []),
          ...(d.workflow ? [[t("Described by"), <Reference key="f" subject={`workflow:${d.workflow}`} plain />] as [string, ReactNode]] : []),
        ];
        return (
          <ObjectPage
            key={d.id}
            subject={`workbench:${d.id}`}
            title={t("Workbench on {branch}", { branch })}
            crumbs={[
              { name: t("Workflows"), to: "/workflows/runs" },
              { name: t("Workbenches"), to: "/workflows/workbenches" },
            ]}
            status={<DoorMark door={d} />}
            facts={
              <>
                <PlaceName scope={d.place} />
                {w?.untrusted && !w.reads_only && <Untrusted />}
              </>
            }
            actions={
              <>
                {d.state === "closed" && mine && <OpenWorkbench repo={repo} branch={branch} label={t("Open it again")} primary />}
                {d.state === "closed" && <Act op="workbenches.remove" input={{ workbench: d.id }} onDone={() => void go("/workflows/workbenches")} />}
                {(d.state === "open" || d.state === "starting") && <Act op="previews.close" input={{ preview: d.id }} label={t("Close workbench")} />}
              </>
            }
            side={
              <Side title={t("About this workbench")}>
                <Facts facts={facts} />
              </Side>
            }
          >
            {d.state === "closed" && (
              <p>
                {d.note && <><Told text={d.note} /> </>}
                <Kept door={d} />
              </p>
            )}
            {d.state === "starting" && <p className="muted">{t("A machine is getting the branch and its dependencies ready.")}</p>}
            {d.state === "stopping" && <p className="muted">{t("It is stopping. Its machine sends what was not pushed first.")}</p>}
            {agents && d.state !== "closed" && (
              <p>
                {rich("{agent} works here, as a part of {run}. It closes when that ends.", {
                  agent: <Who id={d.opened_by.member} />,
                  run: <Reference subject={`run:${d.opened_by.run}`} />,
                })}
              </p>
            )}
            {d.state === "open" && !mine && !agents && <p>{t("Only whoever opened it gets into it. You can open one of your own on the same branch.")}</p>}
            {d.state === "open" && mine && (
              <>
                <Suspense fallback={<p className="muted">{t("Connecting to the machine.")}</p>}>
                  <Terminal key={d.run} id={d.id} name={branch} alone />
                </Suspense>
                {w && (
                  <p className="small">
                    {w.reads_only
                      ? t("You can read this repository and not change it, so nothing can be pushed from here. You can take what you made out below.")
                      : w.untrusted
                      ? t("Something from outside that nobody accepted is on this branch, and programs in a workbench can do what you do. So nothing can be pushed from here. You can take it out below, look at it, and push it yourself.")
                      : t("Push to {branch} with git push. No other branch can be pushed from here.", { branch })}
                  </p>
                )}
                {w && d.until && (
                  <p className="muted small">
                    {rich("It stops when nobody uses it for {minutes}, and {when} at the latest. What you did not push is then kept for {days}, except files that Git ignores.", {
                      minutes: plural(w.idle, { one: "{n} minute", other: "{n} minutes" }),
                      when: <Time at={d.until} />,
                      days: plural(w.keep, { one: "{n} day", other: "{n} days" }),
                    })}
                  </p>
                )}
              </>
            )}
            {d.state === "open" && mine && <OwnEditor id={d.id} />}
            {mine && w?.saved_at != null && (
              <Section title={t("Take out what is not pushed")}>
                <p>{t("You can go on with it on your own computer. The file has your commits, and your files as they were when they were last kept.")}</p>
                <p>
                  <a className="button" href={unpushedUrl(d.id)} download>
                    <Download aria-hidden="true" />
                    {t("Download it")}
                  </a>
                </p>
                <p>{t("In a copy of the repository, this puts the files there for you to look at, commit and push:")}</p>
                <CodeSnippet language="sh" text={`git fetch origin\ngit fetch ~/Downloads/${branch.replaceAll("/", "-")}.bundle refs/unpushed\ngit restore --source FETCH_HEAD --staged --worktree :/`} />
              </Section>
            )}
            {(agents || d.state !== "open") && d.run && (
              <Section title={agents ? t("What was done here") : t("How it was made ready")}>
                <Log key={d.run} run={d.run} at={d.at} item={0} attempt={1} live={d.state !== "closed"} failed={false} label={t("Log of {step}", { step: branch })} />
              </Section>
            )}
          </ObjectPage>
        );
      }}
    </Loaded>
  );
}
