// A repository as a whole: its name, who can read it, copies of it, its archive and its end.
import { Archive, ArchiveRestore, GitFork, GitPullRequest, Trash2 } from "lucide-react";
import { useState } from "react";
import { Link, useNavigate } from "react-router";
import { useRead } from "../../api/client";
import type { RepoView, VisibilityName } from "../../api/ops.gen";
import { plural, rich, t } from "../../text";
import { Act, By, CheckField, FormButton, Loaded, Notice, Page, PlaceAccess, Row, Rows, Section, SelectField, StatusMark, SteerButton, Steered, TextField, Time } from "../../ui";
import { Mirrors } from "./Mirrors";
import { Transfer } from "./Transfer";
import { RepoPage, Visibility } from "./parts";
import { Labels, NewRepository } from "./Template";
import { visibilities } from "./visibilities";
import * as links from "./links";

const asOptions = (all: [VisibilityName, string][]) => all.map(([value, name]) => ({ value, name }));

/** What the change means for this repository, before it is made. */
function Means(p: { repo: RepoView; to: VisibilityName }) {
  const read = useRead("code.if_visibility", { repo: p.repo.id, visibility: p.to });
  return (
    <Loaded read={read}>
      {(c) => (
        <ul className="plain means" aria-live="polite">
          {c.opens && (
            <li>
              <StatusMark mark="warn" tone="wait">
                {p.to === "public" ? t("Anyone can read all of it: code with its whole history, pull requests, evidence, check results, and tickets not marked private.") : t("Every member can read all of it: code with its whole history, pull requests, evidence and check results.")}
              </StatusMark>
            </li>
          )}
          {c.opens && (
            <li>
              <StatusMark mark="warn" tone="wait">{t("What others copy while it is open stays with them, even if you close it again.")}</StatusMark>
            </li>
          )}
          {c.opens && c.credentials > 0 && (
            <li>
              <StatusMark mark="warn" tone="bad">
                {plural(c.credentials, { one: "{n} credential is in its history. Replace it first.", other: "{n} credentials are in its history. Replace them first." })} <Link to={`${links.home(p.repo.name)}/security`}>{t("Look at them")}</Link>
              </StatusMark>
            </li>
          )}
          {c.closes && (
            <li>
              <StatusMark mark="warn" tone="wait">
                {p.to === "private" ? plural(c.invited, { one: "Only owners, administrators and the {n} member or team invited can still read it.", other: "Only owners, administrators and the {n} members and teams invited can still read it." }) : t("Only members of the organization can still read it.")}
              </StatusMark>
            </li>
          )}
          {c.closes && c.forks > 0 && (
            <li>
              <StatusMark mark="warn" tone="wait">{plural(c.forks, { one: "{n} fork stays as open as it is now.", other: "{n} forks stay as open as they are now." })}</StatusMark>
            </li>
          )}
          {!c.opens && !c.closes && <li className="muted">{t("This is how it is now.")}</li>}
        </ul>
      )}
    </Loaded>
  );
}

function ChangeVisibility(p: { repo: RepoView }) {
  const { repo } = p;
  const others = visibilities.filter(([v]) => v !== repo.visibility);
  const [to, setTo] = useState<VisibilityName>(others[0]?.[0] ?? "private");
  return (
    <FormButton op="code.set_visibility" lasting={t("This takes effect at once. You can change it again later.")} editing={`repo:${repo.id}`} input={(form) => ({ repo: repo.id, visibility: to, confirm: String(form.get("confirm")) })}>
      <SelectField name="visibility" label={t("Who can read it")} defaultValue={to} options={asOptions(others)} onChange={(v) => setTo(v as VisibilityName)} />
      <Means repo={repo} to={to} />
      <TextField name="confirm" label={t("Name of the repository")} hint={t("Type {name} to confirm.", { name: repo.name })} required />
    </FormButton>
  );
}

/** A copy of one's own. */
export function ForkButton(p: { repo: RepoView; /** The page of the copy to go on with, by its name. */ then?: (name: string) => string }) {
  const { repo } = p;
  const go = useNavigate();
  const open = visibilities.slice(0, visibilities.findIndex(([v]) => v === repo.visibility) + 1);
  return (
    <FormButton
      op="code.fork"
      label={t("Fork")}
      icon={<GitFork aria-hidden="true" />}
      submit={t("Fork repository")}
      input={(form) => ({ repo: repo.id, name: String(form.get("name")).trim() || null, visibility: String(form.get("visibility")) as VisibilityName })}
      onDone={(r) => void go((p.then ?? links.home)(r.name))}
    >
      <p className="muted">{t("You get a copy with all branches and tags. Change it as you like, and propose changes back with a pull request.")}</p>
      <TextField name="name" label={t("Name of your copy")} hint={t("The name of this repository with yours after it, if you leave this empty.")} maxLength={100} autoFocus />
      <SelectField name="visibility" label={t("Who can read it")} defaultValue={repo.visibility} options={asOptions(open)} />
    </FormButton>
  );
}

/** Where a copy comes from, and what is new there. */
export function Forked(p: { repo: RepoView; branch: string }) {
  const { repo, branch } = p;
  const original = repo.forked_from ?? "";
  const read = useRead("code.compare_fork", { repo: repo.id, branch }, original !== "");
  if (!original) return null;
  const { behind = 0, ahead = 0 } = read.data ?? {};
  const writes = (repo.access === "write" || repo.access === "manage") && repo.state === "active";
  return (
    <div className="where forked">
      <span className="muted">
        <GitFork aria-hidden="true" /> {rich("A copy of {repository}", { repository: <Link key="repo" to={links.home(original)}><bdi>{original}</bdi></Link> })}
      </span>
      {read.data && (
        <span className="muted">
          {behind === 0 && ahead === 0 ? t("This branch is the same in both") : [behind > 0 && plural(behind, { one: "{n} commit behind", other: "{n} commits behind" }), ahead > 0 && plural(ahead, { one: "{n} commit of its own", other: "{n} commits of its own" })].filter(Boolean).join(", ")}
        </span>
      )}
      {behind > 0 && writes && <Act op="code.sync_fork" input={{ repo: repo.id, branch }} done={t("Up to date with {repository}", { repository: original })} />}
      {ahead > 0 && writes && (
        <Link className="button" to={links.propose(repo, branch)}>
          <GitPullRequest aria-hidden="true" />
          {t("Propose to {repository}", { repository: original })}
        </Link>
      )}
    </div>
  );
}

function Forks(p: { repo: RepoView }) {
  const read = useRead("code.forks", { repo: p.repo.id });
  return (
    <section>
      <header>
        <h2>{t("Forks")}</h2>
      </header>
      <Loaded read={read} empty={(all) => all.length === 0 && <p className="muted">{t("Nobody has made a copy that you can read.")}</p>}>
        {(all) => (
          <Rows label={t("Forks")}>
            {all.map((x) => (
              <Row key={x.id} lead={<GitFork aria-hidden="true" />} title={x.name} to={links.home(x.name)} meta={<bdi>{x.description}</bdi>} status={<Visibility repo={x} />} />
            ))}
          </Rows>
        )}
      </Loaded>
    </section>
  );
}

export function Settings(p: { repo: RepoView }) {
  const { repo } = p;
  const go = useNavigate();
  const manages = repo.access === "manage";
  const isActive = repo.state === "active";
  return (
    <RepoPage repo={repo} at="settings">
      <div className="rules">
        <section>
          <header>
            <h2>{t("Name and branches")}</h2>
            {manages && isActive && (
              <span className="actions">
                <FormButton
                  op="code.edit_repository"
                  editing={`repo:${repo.id}`}
                  label={t("Edit")}
                  submit={t("Save")}
                  input={(form) => ({ repo: repo.id, name: String(form.get("name")).trim(), description: String(form.get("description")), default_branch: String(form.get("default_branch")).trim(), delete_merged: form.has("delete_merged") })}
                  onDone={(r) => void go(`${links.home(r.name)}/settings`, { replace: true })}
                >
                  <TextField name="name" label={t("Name")} hint={t("Links and Git addresses with the old name keep working.")} required defaultValue={repo.name} maxLength={100} />
                  <TextField name="description" label={t("Description")} defaultValue={repo.description} maxLength={500} />
                  <TextField name="default_branch" label={t("Default branch")} hint={t("What people see first, and where owners, critical code and workflows are read from.")} required mono defaultValue={repo.default_branch} />
                  <CheckField name="delete_merged" label={t("Delete branches once they merged")} hint={t("Protected branches stay, and so does what something open goes into. The commits stay with the pull request.")} defaultChecked={repo.delete_merged ?? false} />
                </FormButton>
              </span>
            )}
          </header>
          <dl className="owned">
            <dt>{t("Name")}</dt>
            <dd>
              <bdi>{repo.name}</bdi>
            </dd>
            <dt>{t("Description")}</dt>
            <dd>{repo.description ? <bdi>{repo.description}</bdi> : <span className="muted">{t("None")}</span>}</dd>
            <dt>{t("Default branch")}</dt>
            <dd className="mono">{repo.default_branch}</dd>
            <dt>{t("Branches that merged")}</dt>
            <dd>{repo.delete_merged ? t("Deleted by themselves") : t("Kept until someone deletes them")}</dd>
          </dl>
        </section>
        <Section title={t("Agent work")} actions={<SteerButton of={`repo:${repo.id}`} />}>
          <p className="muted">{t("Pause, stop or reprioritize everything that agents do in this repository.")}</p>
          <Steered of={`repo:${repo.id}`} />
        </Section>
        <PlaceAccess place={`repo:${repo.id}`} actions={manages && isActive && <ChangeVisibility key={repo.visibility} repo={repo} />} />
        <Mirrors repo={repo} />
        <Labels repo={repo} />
        {!repo.empty && !repo.fix_of && (
          <Section title={t("Use as a template")} actions={<NewRepository from={repo} />}>
            <p className="muted">{t("A new repository can begin with the files, rules, workflows and labels of this one, and without its history.")}</p>
          </Section>
        )}
        <Forks repo={repo} />
        {manages && <Transfer repo={repo} />}
        {manages && (
          <section>
            <header>
              <h2>{t("Archive and delete")}</h2>
              <span className="actions">
                {isActive ? <Act op="code.archive" input={{ repo: repo.id }} label={t("Archive")} icon={Archive} done={t("Archived. It can be read, and not changed.")} /> : <Act op="code.unarchive" input={{ repo: repo.id }} label={t("Open again")} icon={ArchiveRestore} done={t("Open again. It can be changed.")} />}
                <FormButton op="code.delete" label={t("Delete")} submit={t("Delete repository")} icon={<Trash2 aria-hidden="true" />} lasting={t("This takes effect at once. You can restore it for 30 days, and then it is gone for good.")} input={(form) => ({ repo: repo.id, confirm: String(form.get("confirm")) })} onDone={() => void go("/code/~deleted")}>
                  <p>{t("Nobody can open it any more, nor its pull requests, tickets and releases.")}</p>
                  <TextField name="confirm" label={t("Name of the repository")} hint={t("Type {name} to confirm.", { name: repo.name })} required autoFocus />
                </FormButton>
              </span>
            </header>
            <p className="muted">{t("An archived repository can be read and not changed. A deleted one can be restored for 30 days.")}</p>
          </section>
        )}
      </div>
    </RepoPage>
  );
}

/** What was deleted and can still come back. */
export function DeletedPage() {
  const read = useRead("code.deleted", {});
  const go = useNavigate();
  return (
    <Page title={t("Deleted repositories")} crumbs={[{ name: t("Code"), to: "/code" }]}>
      <Loaded
        read={read}
        empty={(all) =>
          all.length === 0 && (
            <Notice title={t("Nothing to restore")} icon={Trash2}>
              <p>{t("Repositories that you managed show up here for 30 days after they are deleted.")}</p>
            </Notice>
          )
        }
      >
        {(all) => (
          <Rows label={t("Deleted repositories")}>
            {all.map((x) => (
              <Row
                key={x.repo}
                lead={<Trash2 aria-hidden="true" />}
                title={x.name}
                to=""
                meta={rich("Deleted by {name} {when}. Gone for good {until}.", { name: <By key="name" of={x.by} />, when: <Time key="when" at={x.at} />, until: <Time key="until" at={x.until} /> })}
                actions={<Act op="code.restore" input={{ repo: x.repo }} label={t("Restore")} done={t("{name} is back", { name: x.name })} onDone={(r) => void go(links.home(r.name))} />}
              />
            ))}
          </Rows>
        )}
      </Loaded>
    </Page>
  );
}
