// Lists of pull requests, and proposing a new one.
import { ChevronDown, Plus } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Link, Route, Routes, useLocation, useNavigate, useParams, useSearchParams } from "react-router";
import { useAll, useRead } from "../../api/client";
import type { Listed, Ops } from "../../api/ops.gen";
import { number, plural, rich, t } from "../../text";
import { By, CheckField, Form, Loaded, Menu, More, Notice, Page, Picker, Reference, Section, SelectField, Tabs, TextField, ThingsField, Time, useGlance } from "../../ui";
import { OnePull } from "./Pull";
import { Conflicts } from "./Conflicts";
import { PullRows, PullsByWait, home } from "./state";
import { type Pile, piles, useSitting } from "./Sitting";
import { Together } from "./Together";
import "./pulls.css";

type Asked = Ops["pulls.list"]["input"];
const views = {
  open: { name: t("Open"), empty: t("Nobody has proposed a change that is still open. Push a branch, then open a pull request for it.") },
  review: { name: t("For you to review"), empty: t("Nothing waits for you. Changes that someone asks you to review appear here, and those of your agents that only a person can let go.") },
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

/** What waits for someone's review: first what needs a careful look, and last what is quickly read. In each, whoever waited longest comes first. */
function Waiting(p: { repo: string | null; empty: ReactNode }) {
  const { read, known, by, all } = useSitting(p.repo);
  return (
    <Loaded read={read}>
      {() => {
        if (all.length === 0) return p.empty;
        // Until it is certain what each needs, nothing is shown that would move a moment later.
        if (!known) return null;
        const several = by.careful.length + by.small.length > 0;
        if (all.length < 4 || !several) return <PullRows label={t("Pull requests")} items={all} waiting />;
        const repo = new Set(all.map((x) => x.repo_name)).size > 1;
        return (Object.keys(piles) as Pile[]).map(
          (pile) =>
            by[pile].length > 0 && (
              <section key={pile} className="grouped">
                <header>
                  <h2>{piles[pile]}</h2>
                  <span className="muted">{number(by[pile].length)}</span>
                  {pile === "small" && by.small.length > 1 && (
                    <Link className="button pulls-together" to={`/pulls/review/together${p.repo ? `?repo=${encodeURIComponent(p.repo)}` : ""}`}>
                      {t("Review together")}
                    </Link>
                  )}
                </header>
                <PullRows label={piles[pile]} items={by[pile]} repo={repo} waiting />
              </section>
            ),
        );
      }}
    </Loaded>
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
            {items.length > 0 ? <PullsByWait label={t("Pull requests")} items={items} /> : p.first && !r.next && p.empty}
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
  const repos = useAll("code.repositories", {}).data?.items ?? [];
  const here = repos.find((r) => r.id === repo || r.name === repo);
  const asked: Asked = {
    ...(repo ? { repo } : {}),
    ...(view === "finished" ? { finished: true } : {}),
    ...(view === "yours" ? { author: me ?? "" } : {}),
  };
  const at = (v: string) => `/pulls/${v}${repo ? `?repo=${encodeURIComponent(repo)}` : ""}`;
  const empty = (
    <Notice title={t("Nothing here")}>
      <p>{views[view].empty}</p>
    </Notice>
  );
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
                  <bdi>{here?.name ?? t("All repositories")}</bdi> <ChevronDown aria-hidden="true" />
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
      {view === "review" ? <Waiting repo={repo} empty={empty} /> : (me || view !== "yours") && <Some key={JSON.stringify(asked)} asked={asked} first empty={empty} />}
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

/** Whoever made one commit said there what it is, so that is what the title begins as. */
function Proposal(p: { repo: string | undefined; from: string; into: string; children: (title: string, closes: string[]) => ReactNode }) {
  // A branch can be named after its ticket, as in k3f9a-round-prices.
  const named = /(?:^|\/)((?=\d*[a-z])[0-9a-z]{5,12})-[^/]*$/.exec(p.from)?.[1];
  const ticket = useGlance(named ? `ticket:${named}` : "");
  const read = useRead("code.compare", { repo: p.repo ?? "", from: p.into, to: p.from }, p.repo !== undefined && p.from !== p.into);
  // Only the first answer is waited for, also when it is that there is no such ticket. It is asked for
  // again whenever something happens, and what someone has typed in the form would be gone.
  if ([read, ticket].some((x) => x.isLoading && !x.isFetched)) return null;
  const commits = read.data?.commits ?? [];
  return p.children((commits.length === 1 ? commits[0]?.title : ticket.data?.title) ?? "", named && ticket.data ? [`ticket:${named}`] : []);
}

/** Branches that nobody proposed yet, the newest first. One of them is nearly always the one that is meant. */
function Unproposed(p: { repo: { id: string }; into: string; onPick: (branch: string) => void }) {
  const branches = useAll("code.branches", { repo: p.repo.id });
  const proposed = useRead("pulls.branches", { repo: p.repo.id }).data;
  if (!branches.data || !proposed) return null;
  const had = new Set(proposed.items.filter((x) => !x.moved_on).map((x) => x.name));
  const waiting = branches.data.items
    .filter((b) => !b.default && b.name !== p.into && !had.has(b.name))
    .sort((a, b) => b.moved_at - a.moved_at)
    .slice(0, 8);
  if (waiting.length === 0)
    return (
      <Notice title={t("Which branch has the change?")}>
        <p>{t("Choose it above. If it is not there, push it first.")}</p>
      </Notice>
    );
  return (
    <Section title={t("Branches without a pull request")}>
      <ul className="branches-waiting">
        {waiting.map((b) => (
          <li key={b.name}>
            <button type="button" onClick={() => p.onPick(b.name)}>
              <bdi className="mono">{b.name}</bdi>
              <By of={b.moved_by} />
              <span className="muted">
                <Time at={b.moved_at} style="age" />
              </span>
            </button>
          </li>
        ))}
      </ul>
    </Section>
  );
}

function New() {
  const go = useNavigate();
  const [query, setQuery] = useSearchParams();
  // What was already said about the change, when it was made on screen.
  const { state } = useLocation();
  const [said] = useState(() => (state ?? {}) as { title?: string; why?: string });
  const [asked, fork] = [query.get("repo"), query.get("from")];
  const repos = useAll("code.repositories", {});
  // Asked for by name, as reading the whole list can take longer.
  const named = useRead("code.repository", { repo: asked ?? "" }, asked !== null);
  const other = useRead("code.repository", { repo: fork ?? "" }, fork !== null);
  if (asked !== null && !named.data) return <Loaded read={named}>{() => null}</Loaded>;
  if (fork !== null && other.isPending) return <Loaded read={other}>{() => null}</Loaded>;
  return (
    <Loaded read={repos}>
      {(all) => {
        const repo = asked === null ? all.items[0] : named.data;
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
        const copy = fork !== null && other.data?.id !== repo.id ? other.data : undefined;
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
                    choices={all.items.map((r) => ({ name: r.name, chosen: r.id === repo.id, run: () => setQuery({ repo: r.name }) }))}
                  />
                )}
                <Branches key={`${(copy ?? repo).id}-from`} repo={(copy ?? repo).id} label={t("Branch with the change")} at={from} not={copy ? undefined : into} onPick={(branch) => set({ repo: repo.name, branch })} />
                <Branches key={`${repo.id}-into`} repo={repo.id} label={t("Goes into")} at={into} onPick={(into) => set({ repo: repo.name, into })} />
              </div>
              {fork !== null && !other.data ? (
                <Notice title={t("That copy cannot be seen")}>
                  <p>{t("It does not exist, or you have no access to it. Ask whoever made it, or choose a branch of this repository above.")}</p>
                </Notice>
              ) : !from ? (
                <Unproposed repo={repo} into={into} onPick={(branch) => set({ repo: repo.name, branch })} />
              ) : (
                <>
                  {!copy && <Brings repo={repo.name} from={from} into={into} />}
                  <Proposal repo={copy ? undefined : repo.name} from={from} into={into}>
                  {(title, closes) => <Form
                    op="pulls.create"
                    submit={t("Open pull request")}
                    input={(form) => ({
                      repo: repo.id,
                      branch: from,
                      ...(copy ? { from_repo: copy.id } : {}),
                      into,
                      title: String(form.get("title")),
                      ...told(form),
                      closes: form.getAll("closes").map((x) => String(x).slice("ticket:".length)),
                      draft: form.get("draft") === "on",
                    })}
                    onDone={(d) => void go(home(d.pull.id))}
                  >
                    <TextField name="title" label={t("Title")} defaultValue={said.title ?? title} required autoFocus maxLength={300} />
                    <Description repo={repo.id} into={into} why={said.why ?? ""} />
                    <ThingsField name="closes" label={t("Tickets it finishes")} hint={t("They are done when this merges.")} kinds={["ticket"]} defaultValue={closes} />
                    <CheckField name="draft" label={t("It is a draft")} hint={t("Nobody is asked to review it yet.")} />
                  </Form>}
                  </Proposal>
                </>
              )}
            </div>
          </Page>
        );
      }}
    </Loaded>
  );
}
const partOf = "part:";
/** The description out of the form, with a heading for each part that the repository asks for. */
function told(form: FormData): { description: string; template?: string } {
  const parts = [...form].flatMap(([k, v]) => (k.startsWith(partOf) && String(v).trim() ? [`## ${k.slice(partOf.length)}\n\n${String(v).trim()}`] : []));
  const template = form.get("template");
  return { description: [String(form.get("description") ?? "").trim(), ...parts].filter(Boolean).join("\n\n"), ...(template ? { template: String(template) } : {}) };
}
/** What the pull request says: in the parts that the repository asks for, if it has a template. */
function Description(p: { repo: string; into: string; why: string }) {
  const read = useRead("pulls.templates", { repo: p.repo, into: p.into });
  const [chosen, choose] = useState<string>();
  return (
    <Loaded read={read}>
      {(all) => {
        const now = all.find((x) => x.name === chosen) ?? all[0];
        if (!now) return <TextField name="description" label={t("What was asked, and what this changes")} hint={t("In plain words, for whoever has to judge it. Leave it empty only if a ticket below says it.")} defaultValue={p.why} rows={6} />;
        return (
          <>
            {all.length > 1 ? <SelectField name="template" label={t("What kind of change it is")} hint={now.about} options={all.map((x) => ({ value: x.name, name: x.title }))} onChange={choose} /> : now.about && <p className="muted">{now.about}</p>}
            {now.parts.map((x, n) => (
              <TextField key={`${now.name}/${x.name}`} name={partOf + x.name} label={x.name} tell={x.hint} required={x.required} defaultValue={n === 0 ? p.why : ""} rows={3} />
            ))}
            {now.parts.length === 0 && <TextField name="description" label={t("What was asked, and what this changes")} defaultValue={p.why} rows={6} />}
          </>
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
      <Route path="review/together" element={<Together />} />
      <Route path=":view/conflicts" element={<Conflicts />} />
      <Route path=":view/:tab" element={<OnePull />} />
      <Route path="*" element={<List view="open" />} />
    </Routes>
  );
}
