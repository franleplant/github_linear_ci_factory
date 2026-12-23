// Lists of pull requests, and proposing a new one.
import { ChevronDown, Plus } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Link, Route, Routes, useNavigate, useParams, useSearchParams } from "react-router";
import { useRead } from "../../api/client";
import type { Listed, Ops } from "../../api/ops.gen";
import { plural, rich, t } from "../../text";
import { CheckField, Form, Loaded, Menu, More, Notice, Page, Picker, Reference, Tabs, TextField } from "../../ui";
import { OnePull } from "./Pull";
import { Conflicts } from "./Conflicts";
import { PullRows, home } from "./state";
import "./pulls.css";

type Asked = Ops["pulls.list"]["input"];
const views = {
  open: { name: t("Open"), empty: t("Nobody has proposed a change that is still open. Push a branch, then open a pull request for it.") },
  review: { name: t("For you to review"), empty: t("Nobody waits for your review. Those who ask you for one appear here.") },
  yours: { name: t("Yours"), empty: t("You have no open pull requests. Push a branch, then open one for it.") },
  finished: { name: t("Finished"), empty: t("Nothing has merged or been closed yet.") },
};
type View = keyof typeof views;

function NewButton() {
  return (
    <Link className="button primary" to="/pulls/new">
      <Plus aria-hidden="true" />
      {t("New pull request")}
    </Link>
  );
}

/** One page of a list, and the next once it is asked for. */
function Some(p: { asked: Asked; first?: boolean; empty: ReactNode; keep?: (x: Listed) => boolean; onEmpty?: ReactNode }) {
  const read = useRead("pulls.list", p.asked);
  const [more, setMore] = useState(false);
  return (
    <Loaded read={read}>
      {(r) => {
        const items = p.keep ? r.items.filter(p.keep) : r.items;
        return (
          <>
            {items.length > 0 ? <PullRows label={t("Pull requests")} items={items} /> : p.first && !r.next && p.empty}
            {r.next && (more ? <Some asked={{ ...p.asked, after: r.next }} empty={null} {...(p.keep ? { keep: p.keep } : {})} /> : <More next={r.next} onMore={() => setMore(true)} />)}
          </>
        );
      }}
    </Loaded>
  );
}

function List(p: { view: View }) {
  const { view } = p;
  const [query, setQuery] = useSearchParams();
  const repo = query.get("repo");
  const me = useRead("access.me", {}).data?.id;
  const repos = useRead("code.repositories", {}).data?.items ?? [];
  const here = repos.find((r) => r.id === repo || r.name === repo);
  const asked: Asked = {
    ...(repo ? { repo } : {}),
    ...(view === "finished" ? { finished: true } : {}),
    ...(view === "yours" ? { author: me ?? "" } : {}),
    ...(view === "review" ? { reviewer: { member: me ?? "" } } : {}),
  };
  const at = (v: string) => `/pulls/${v}${repo ? `?repo=${encodeURIComponent(repo)}` : ""}`;
  return (
    <Page
      title={t("Pull requests")}
      actions={
        <>
          {repos.length > 1 && (
            <Menu
              label={t("Choose a repository")}
              button={
                <>
                  {here?.name ?? t("All repositories")} <ChevronDown aria-hidden="true" />
                </>
              }
              choices={[
                { name: t("All repositories"), chosen: !repo, run: () => setQuery({}) },
                ...repos.map((r) => ({ name: r.name, chosen: r === here, run: () => setQuery({ repo: r.name }) })),
              ]}
            />
          )}
          <NewButton />
        </>
      }
      tabs={<Tabs label={t("Which pull requests")} at={at(view)} tabs={(Object.keys(views) as View[]).map((v) => ({ to: at(v), name: views[v].name }))} />}
    >
      {(me || view === "open" || view === "finished") && (
        <Some
          key={JSON.stringify(asked)}
          asked={asked}
          first
          empty={
            <Notice title={t("Nothing here")}>
              <p>{views[view].empty}</p>
            </Notice>
          }
        />
      )}
    </Page>
  );
}

/** What the branch would bring, before anyone else is asked to look at it. */
function Brings(p: { repo: string; from: string; into: string }) {
  const read = useRead("code.compare", { repo: p.repo, from: p.into, to: p.from }, p.from !== p.into);
  const c = read.data;
  if (p.from === p.into) return <p className="muted">{t("Choose two different branches.")}</p>;
  if (!c) return null;
  if (c.ahead === 0) return <p className="muted">{t("{into} already has every commit of this branch.", { into: p.into })}</p>;
  return (
    <p className="muted">
      {plural(c.ahead, { one: "Brings {n} commit", other: "Brings {n} commits" })}, {plural(c.changes.total, { one: "which changes {n} file.", other: "which change {n} files." })}{" "}
      <Link to={`/code/${encodeURIComponent(p.repo)}/compare?${new URLSearchParams({ from: p.into, to: p.from })}`}>{t("Look at them")}</Link>
    </p>
  );
}

function New() {
  const go = useNavigate();
  const [query, setQuery] = useSearchParams();
  const repos = useRead("code.repositories", {});
  return (
    <Loaded read={repos}>
      {(all) => {
        const repo = all.items.find((r) => r.name === query.get("repo") || r.id === query.get("repo")) ?? all.items[0];
        const set = (change: Record<string, string>) => setQuery({ ...Object.fromEntries(query), ...change });
        if (!repo)
          return (
            <Page title={t("New pull request")} crumbs={[{ name: t("Pull requests"), to: "/pulls" }]}>
              <Notice title={t("No repository yet")}>
                <p>{t("A pull request proposes a change to code. Create a repository first, and push to it.")}</p>
                <Link className="button" to="/code">
                  {t("Go to code")}
                </Link>
              </Notice>
            </Page>
          );
        // `from` names a copy of the repository that has the branch: /pulls/new?repo=shop&from=my-shop&branch=fix
        const copy = all.items.find((r) => r !== repo && (r.name === query.get("from") || r.id === query.get("from")));
        const [from, into] = [query.get("branch"), query.get("into") ?? repo.default_branch];
        return (
          <Page title={t("New pull request")} crumbs={[{ name: t("Pull requests"), to: "/pulls" }]}>
            <div className="new-pull">
                {copy && (
                  <p>
                    {rich("From {copy}", { copy: <Reference subject={`repo:${copy.id}`} /> })}{" "}
                    <button type="button" className="button quiet" onClick={() => setQuery({ repo: repo.name })}>
                      {t("Choose a branch of {name} instead", { name: repo.name })}
                    </button>
                  </p>
                )}
              <div className="from-to">
                {all.items.length > 1 && (
                  <Menu
                    label={t("Choose a repository")}
                    button={
                      <>
                        <bdi>{repo.name}</bdi> <ChevronDown aria-hidden="true" />
                      </>
                    }
                    choices={all.items.map((r) => ({ name: r.name, chosen: r === repo, run: () => setQuery({ repo: r.name }) }))}
                  />
                )}
                <Branches key={`${(copy ?? repo).id}-from`} repo={(copy ?? repo).id} label={t("Branch with the change")} at={from} not={copy ? undefined : into} onPick={(branch) => set({ repo: repo.name, branch })} />
                <Branches key={`${repo.id}-into`} repo={repo.id} label={t("Goes into")} at={into} onPick={(into) => set({ repo: repo.name, into })} />
              </div>
              {query.get("from") && !copy && query.get("from") !== repo.name && query.get("from") !== repo.id ? (
                <Notice title={t("That copy cannot be seen")}>
                  <p>{t("It does not exist, or you have no access to it. Ask whoever made it, or choose a branch of this repository above.")}</p>
                </Notice>
              ) : !from ? (
                <Notice title={t("Which branch has the change?")}>
                  <p>{t("Choose it above. If it is not there, push it first.")}</p>
                </Notice>
              ) : (
                <>
                  {!copy && <Brings repo={repo.name} from={from} into={into} />}
                  <Form
                    op="pulls.create"
                    submit={t("Open pull request")}
                    input={(form) => ({
                      repo: repo.id,
                      branch: from,
                      ...(copy ? { from_repo: copy.id } : {}),
                      into,
                      title: String(form.get("title")),
                      description: String(form.get("description")),
                      closes: String(form.get("closes")).split(/[\s,#]+/).filter(Boolean),
                      draft: form.get("draft") === "on",
                    })}
                    onDone={(d) => void go(home(d.pull.id))}
                  >
                    <TextField name="title" label={t("Title")} required autoFocus maxLength={300} />
                    <TextField name="description" label={t("What was asked, and what this changes")} hint={t("In plain words, for whoever has to judge it. A ticket that says so is enough.")} rows={6} />
                    <TextField name="closes" label={t("Tickets it finishes")} hint={t("Their identifiers, such as k3f9x. They are done when this merges.")} mono />
                    <CheckField name="draft" label={t("It is a draft")} hint={t("Nobody is asked to review it yet.")} />
                  </Form>
                </>
              )}
            </div>
          </Page>
        );
      }}
    </Loaded>
  );
}
function Branches(p: { repo: string; label: string; at: string | null; not?: string | undefined; onPick: (name: string) => void }) {
  const read = useRead("code.find_version", { repo: p.repo, text: "" });
  const found = read.data?.branches ?? [];
  return (
    <div data-chosen={p.at != null}>
      {/* What is typed before the branches are there would find nothing. */}
      <Picker label={p.label} busy={read.isPending} placeholder={p.at == null ? t("Type to find") : t("{branch} (type to change)", { branch: p.at })} options={found.filter((b) => b !== p.not).map((b) => ({ value: b, name: b }))} onPick={p.onPick} />
    </div>
  );
}

function Named() {
  const { view = "" } = useParams();
  return view in views ? <List key={view} view={view as View} /> : <OnePull />;
}

export function Pulls() {
  return (
    <Routes>
      <Route path="new" element={<New />} />
      <Route path=":view" element={<Named />} />
      <Route path=":view/conflicts" element={<Conflicts />} />
      <Route path=":view/:tab" element={<OnePull />} />
      <Route path="*" element={<List view="open" />} />
    </Routes>
  );
}
