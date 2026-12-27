// The pipelines of other services in a repository, written as workflows (ADM-5).
import { ArrowRight } from "lucide-react";
import { Link, useNavigate } from "react-router";
import { useAll, useRead } from "../../api/client";
import type { ConvertedPipeline, FileEdit, PipelineFile, PipelineNote, RepoView } from "../../api/ops.gen";
import { fromServer, list, plural, t } from "../../text";
import { Form, Loaded, Notice, Page, Section, StatusMark, TextField } from "../../ui";
import { ChoosePlace, inPlace, useWhere } from "./common";

const FOLDER = ".forge/workflows";

function Notes(p: { notes: PipelineNote[] }) {
  if (p.notes.length === 0)
    return (
      <StatusMark mark="done" tone="good">
        {t("Everything in it was converted")}
      </StatusMark>
    );
  return (
    <>
      <StatusMark mark="warn" tone="wait">
        {plural(p.notes.length, { one: "{n} part to look at", other: "{n} parts to look at" })}
      </StatusMark>
      <ul className="converted-notes">
        {p.notes.map((n, i) => (
          <li key={i}>
            <p>
              <span className="mono" dir="auto">
                {n.part}
              </span>
              {n.line > 0 && <span className="muted small"> {t("Line {n}", { n: n.line })}</span>}
            </p>
            <p>{fromServer(n.why)}</p>
            <p className="muted">{fromServer(n.instead)}</p>
          </li>
        ))}
      </ul>
    </>
  );
}

function One(p: { place: string; of: ConvertedPipeline }) {
  return (
    <article className="converted">
      <header>
        <h3 dir="auto">{p.of.name}</h3>
        <span className="muted small mono">{`${FOLDER}/${p.of.file}`}</span>
      </header>
      <Notes notes={p.of.notes} />
      <details>
        <summary>{t("The workflow as text")}</summary>
        <pre className="output" tabIndex={0}>
          {p.of.text}
        </pre>
      </details>
      <div className="actions">
        <Link className="button quiet" to={inPlace("/workflows/new", p.place)} state={{ text: p.of.text }}>
          {t("Open in the editor")}
        </Link>
      </div>
    </article>
  );
}

/** Two pipelines can lead to the same name, and one of them must not replace the other. */
export function named(files: PipelineFile[]): ConvertedPipeline[] {
  const seen = new Set<string>();
  return files
    .flatMap((f) => f.workflows)
    .map((w) => {
      let file = w.file;
      for (let n = 2; seen.has(file); n++) file = w.file.replace(/\.toml$/, `-${n}.toml`);
      seen.add(file);
      return { ...w, file };
    });
}

function Propose(p: { repo: RepoView; from: string; all: ConvertedPipeline[] }) {
  const go = useNavigate();
  const { repo } = p;
  const changes = p.all.map((w): FileEdit => ({ do: "add", path: `${FOLDER}/${w.file}`, text: w.text }));
  return (
    <Form
      op="code.edit"
      editing={`repo:${repo.id}`}
      submit={plural(p.all.length, { one: "Add {n} workflow on a branch", other: "Add {n} workflows on a branch" })}
      input={(form) => ({
        repo: repo.id,
        branch: repo.default_branch,
        from: p.from,
        new_branch: String(form.get("branch")).trim(),
        message: "Run the pipelines as workflows",
        changes,
      })}
      onDone={(made) => void go(`/pulls/new?${new URLSearchParams({ repo: repo.name, branch: made.branch })}`, { state: { title: t("Test changes here"), why: t("What tested changes before is written as workflows, so that changes are tested here too. The old files stay as they are.") } })}
    >
      <TextField
        name="branch"
        label={t("New branch")}
        mono
        required
        defaultValue="convert-pipelines"
        hint={t("Nothing runs until {branch} has them. What is left to do can be done on the branch, and the old files stay as they are.", { branch: repo.default_branch })}
      />
    </Form>
  );
}

function Found(p: { place: string; id: string }) {
  const repo = useRead("code.repository", { repo: p.id });
  const read = useRead("workflows.convert", { repo: p.id });
  const none = (
    <Notice title={t("No workflows to convert")}>
      <p>{t("This repository has no files in .github/workflows and no .circleci/config.yml.")}</p>
    </Notice>
  );
  return (
    <Loaded read={read} empty={(x) => x.files.length === 0 && none}>
      {(x) => {
        const all = named(x.files);
        let at = 0;
        const may = repo.data && (repo.data.access === "write" || repo.data.access === "manage") && repo.data.state === "active";
        return (
          <>
            {x.files.map((f) => {
              const own = all.slice(at, (at += f.workflows.length));
              return (
                <Section key={f.path} title={f.path}>
                  {f.problem && (
                    <StatusMark mark="failed" tone="bad">
                      {fromServer(f.problem)}
                    </StatusMark>
                  )}
                  {own.map((w) => (
                    <One key={w.file} place={p.place} of={w} />
                  ))}
                </Section>
              );
            })}
            {repo.data && may && x.commit && all.length > 0 && (
              <Section title={t("Put them in the repository")}>
                <Propose repo={repo.data} from={x.commit} all={all} />
              </Section>
            )}
          </>
        );
      }}
    </Loaded>
  );
}

export function ConvertPipelines() {
  const place = useWhere();
  const repos = useAll("code.repositories", {});
  const id = place?.startsWith("repo:") ? place.slice(5) : undefined;
  return (
    <Page title={t("Convert workflows")} crumbs={[{ name: t("Workflows"), to: inPlace("/workflows/all", place) }]} actions={<ChoosePlace />}>
      <p className="muted">{t("What GitHub Actions or CircleCI does for a repository, written as workflows. Each part that cannot be said the same way here is listed, and does nothing or fails until someone looks at it.")}</p>
      {id ? (
        <Found key={id} place={`repo:${id}`} id={id} />
      ) : (
        <Loaded read={repos}>
          {() => (
            <Notice title={t("Choose a repository")}>
              <p>{t("Workflows of another service are read from a repository. Choose one above.")}</p>
            </Notice>
          )}
        </Loaded>
      )}
    </Page>
  );
}

/** Says that a repository has pipelines of another service, for one that has no workflows yet. */
export function Convertible(p: { place: string }) {
  const read = useRead("workflows.convert", { repo: p.place.replace(/^repo:/, "") });
  const files = read.data?.files ?? [];
  if (files.length === 0) return null;
  return (
    <Section title={t("This repository has workflows of another service")}>
      <p>{t("Plumbline can write them as workflows: {files}.", { files: list(files.map((f) => f.path)) })}</p>
      <div className="actions">
        <Link className="button" to={inPlace("/workflows/convert", p.place)}>
          {t("Convert workflows")}
          <ArrowRight aria-hidden="true" />
        </Link>
      </div>
    </Section>
  );
}
