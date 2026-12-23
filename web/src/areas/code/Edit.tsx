// Changing files without a clone (CODE-6). Every change is one commit, on the branch someone is
// looking at or on a new one.
import { Upload } from "lucide-react";
import { type ReactNode, Suspense, lazy, useEffect, useMemo, useRef, useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { Refused, upload, useRead } from "../../api/client";
import type { FileEdit, Ops, RepoView } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Dialog, Form, Loaded, Notice, RefusalText, Said, TextField, toast } from "../../ui";
import { ForkButton } from "./Settings";
import { PathLinks, RepoPage, useAt } from "./parts";
import * as links from "./links";

const CodeEditor = lazy(() => import("../../ui/editor").then((m) => ({ default: m.CodeEditor })));

export const canWrite = (repo: RepoView): boolean => (repo.access === "write" || repo.access === "manage") && repo.state === "active";

/** The branch someone is looking at. Undefined at a tag or commit, where nothing can be changed. */
export function useBranch(repo: RepoView, at: string | undefined) {
  const name = at ?? repo.default_branch;
  // The first page begins with the name itself, if there is such a branch.
  const read = useRead("code.branches", { repo: repo.id, starting: name }, canWrite(repo) && !repo.empty);
  // What another host decides is only looked at here.
  return read.data?.items.find((b) => b.name === name && !b.decided_by);
}
type Branch = NonNullable<ReturnType<typeof useBranch>>;

const base = (path: string): string => path.split("/").pop() ?? path;
const slug = (text: string): string =>
  text
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, "-")
    .replace(/^-|-$/g, "");

/** Says what the change is for and where it goes, and makes the commit. */
function SaveForm(p: { repo: RepoView; branch: Branch; from: string; changes: () => FileEdit[]; title: string; ready?: boolean; onCancel?: () => void; onSaved: (made: Ops["code.edit"]["output"]) => void }) {
  const go = useNavigate();
  const said = useRef({ title: "", why: "" });
  const { repo, branch } = p;
  return (
    <Form
      op="code.edit"
      editing={`repo:${repo.id}`}
      submit={t("Save as a commit")}
      input={(form) => {
        const title = String(form.get("title")).trim() || p.title;
        const why = String(form.get("why")).trim();
        said.current = { title, why };
        const to = String(form.get("branch")).trim();
        return { repo: repo.id, branch: branch.name, from: p.from, message: why ? `${title}\n\n${why}` : title, changes: p.changes(), ...(to && to !== branch.name ? { new_branch: to } : {}) };
      }}
      {...(p.onCancel ? { onCancel: p.onCancel } : {})}
      onDone={(made) => {
        p.onSaved(made);
        if (made.branch === branch.name) return toast({ text: t("Saved to {branch}", { branch: made.branch }) });
        toast({ text: t("Saved to the new branch {branch}", { branch: made.branch }) });
        // What was said here is where the pull request starts from.
        void go(links.propose(repo, made.branch, branch.name), { state: said.current });
      }}
    >
      <TextField name="title" label={t("What this changes")} defaultValue={p.title} required maxLength={200} />
      <TextField name="why" label={t("Why")} rows={3} />
      <TextField
        name="branch"
        label={t("Branch")}
        mono
        required
        defaultValue={branch.protected ? slug(p.title) : branch.name}
        hint={branch.protected ? t("Rules protect {branch}, so this goes on a new branch. You can then propose it as a pull request.", { branch: branch.name }) : t("Write another name to put this on a new branch, leave {branch} as it is, and propose the change as a pull request.", { branch: branch.name })}
      />
    </Form>
  );
}

type Draft = { text: string; path: string };
/** Keeps what was typed when the page is closed or left. */
function useDraft(key: string, start: Draft) {
  const found = useMemo<Draft | undefined>(() => {
    try {
      const d = JSON.parse(localStorage.getItem(key) ?? "null") as Draft | null;
      return d && (d.text !== start.text || d.path !== start.path) ? d : undefined;
    } catch {
      return undefined;
    }
  }, [key]);
  const [draft, setDraft] = useState(found ?? start);
  const changed = draft.text !== start.text || draft.path !== start.path;
  const saved = useRef(false);
  useEffect(() => {
    if (saved.current) return;
    if (changed) localStorage.setItem(key, JSON.stringify(draft));
    else localStorage.removeItem(key);
  }, [key, draft, changed]);
  const forget = () => {
    saved.current = true;
    localStorage.removeItem(key);
  };
  return { draft, setDraft, changed, forget, found: found !== undefined };
}

function Editing(p: { repo: RepoView; branch: Branch; path: string; from: string; text: string; isNew: boolean }) {
  const { repo, branch } = p;
  const go = useNavigate();
  const [round, setRound] = useState(0);
  // What the editor started from stays, also when the branch moves on while someone types.
  const [start] = useState(() => ({ from: p.from, text: p.text }));
  const first: Draft = { text: start.text, path: p.path };
  const { draft, setDraft, changed, forget, found } = useDraft(`draft:${repo.id}/${branch.name}/${p.isNew ? "+" : ""}${p.path}`, first);
  const [back, setBack] = useState(found);
  const [page, setPage] = useState(false);
  const path = draft.path.trim().replace(/^\/+/, "");
  const name = base(path);
  const title = p.isNew ? t("Add {name}", { name: name || t("a file") }) : path !== p.path ? t("Move {name}", { name: base(p.path) }) : t("Change {name}", { name });
  const changes = (): FileEdit[] => {
    if (p.isNew) return [{ do: "add", path, text: draft.text }];
    const out: FileEdit[] = [];
    if (path !== p.path) out.push({ do: "move", path: p.path, to: path });
    if (draft.text !== start.text) out.push({ do: "write", path, text: draft.text });
    return out;
  };
  const isMarkdown = /\.(md|markdown|mdx)$/i.test(name);
  return (
    <div className="editing">
      <div className="field">
        <label htmlFor="path">{t("Path")}</label>
        <input id="path" className="mono" dir="ltr" value={draft.path} autoFocus={p.isNew} autoComplete="off" spellCheck={false} onChange={(e) => setDraft({ ...draft, path: e.target.value })} aria-describedby="path-hint" />
        <p className="hint" id="path-hint">
          {t("Change it to move or rename the file. A slash makes a folder.")}
        </p>
      </div>
      {back && (
        <div className="notice boxed" role="status">
          <p>{t("This is what you typed here before and did not save.")}</p>
          <button
            type="button"
            className="button"
            onClick={() => {
              setDraft(first);
              setBack(false);
              setRound(round + 1);
            }}
          >
            {t("Start from the saved version")}
          </button>
        </div>
      )}
      {isMarkdown && (
        <div className="code-choose" role="group" aria-label={t("Show")}>
          <button type="button" className="button" aria-pressed={!page} onClick={() => setPage(false)}>
            {t("Text")}
          </button>
          <button type="button" className="button" aria-pressed={page} onClick={() => setPage(true)}>
            {t("As a page")}
          </button>
        </div>
      )}
      {page && isMarkdown && (
        <div className="sheet">
          <Said text={draft.text} />
        </div>
      )}
      <div hidden={page && isMarkdown}>
        <Suspense fallback={<div className="editor waiting" data-state="loading" />}>
          <CodeEditor key={round} text={draft.text} path={path} label={t("Text of {name}", { name: name || t("the file") })} onChange={(text) => setDraft((d) => ({ ...d, text }))} />
        </Suspense>
      </div>
      {changed ? (
        <SaveForm
          key={title}
          repo={repo}
          branch={branch}
          from={start.from}
          title={title}
          changes={changes}
          onSaved={(made) => {
            forget();
            if (made.branch === branch.name) void go(links.files(repo.name, path, branch.name === repo.default_branch ? undefined : branch.name));
          }}
        />
      ) : (
        <p className="muted small">{t("Nothing is changed yet.")}</p>
      )}
    </div>
  );
}

/** Edits the file at the address, or adds one in the folder at the address. */
export function Edit(p: { repo: RepoView; add?: boolean }) {
  const { "*": path = "" } = useParams();
  const at = useAt();
  const { repo } = p;
  const branch = useBranch(repo, at);
  const file = useRead("code.file", { repo: repo.id, at: at ?? null, path }, !p.add);
  const back = links.files(repo.name, path, at);
  let body: ReactNode;
  if (!canWrite(repo))
    body = (
      <Notice title={t("You can read this repository, not change it")}>
        <p>{t("Make a copy of your own, change that, and propose the change from there. Or ask someone who manages it for write access.")}</p>
        <ForkButton repo={repo} then={(name) => links.view(p.add ? "add" : "edit", name, path, at)} />
      </Notice>
    );
  else if (p.add) body = branch && <Editing repo={repo} branch={branch} path={path ? `${path}/` : ""} from={branch.commit} text="" isNew />;
  else
    body = (
      <Loaded read={file}>
        {(f) =>
          f.text == null ? (
            <Notice title={t("Only text can be edited here")}>
              <p>{t("Upload another version of the file from its folder instead.")}</p>
            </Notice>
          ) : (
            branch && <Editing repo={repo} branch={branch} path={path} from={f.commit} text={f.text} isNew={false} />
          )
        }
      </Loaded>
    );
  return (
    <RepoPage
      repo={repo}
      at="files"
      version={at}
      actions={
        <Link className="button" to={back}>
          {t("Stop editing")}
        </Link>
      }
    >
      <div className="where">
        <PathLinks repo={repo} path={path} at={at} />
      </div>
      {body}
    </RepoPage>
  );
}

/** Asks what for, and deletes a file or folder. */
export function DeleteFile(p: { repo: RepoView; branch: Branch; path: string; from: string; onClose: () => void }) {
  const go = useNavigate();
  const { repo, branch, path } = p;
  const up = path.split("/").slice(0, -1).join("/");
  return (
    <Dialog open label={t("Delete {name}", { name: base(path) })} onClose={p.onClose}>
      <SaveForm
        repo={repo}
        branch={branch}
        from={p.from}
        title={t("Delete {name}", { name: base(path) })}
        changes={() => [{ do: "delete", path }]}
        onCancel={p.onClose}
        onSaved={(made) => {
          p.onClose();
          if (made.branch === branch.name) void go(links.files(repo.name, up, branch.name === repo.default_branch ? undefined : branch.name));
        }}
      />
    </Dialog>
  );
}

/** Adds files from this computer to a folder. Those with a name that is there are replaced. */
export function UploadFiles(p: { repo: RepoView; branch: Branch; folder: string; from: string }) {
  const input = useRef<HTMLInputElement>(null);
  const [state, setState] = useState<{ files?: { id: string; name: string }[]; error?: Refused; busy?: boolean }>({});
  const pick = async (list: FileList | null) => {
    const chosen = [...(list ?? [])];
    if (!chosen.length) return;
    setState({ busy: true });
    try {
      const files = [];
      for (const f of chosen) files.push({ id: (await upload(f)).id, name: f.name });
      setState({ files });
    } catch (e) {
      setState(e instanceof Refused ? { error: e } : {});
    }
    if (input.current) input.current.value = "";
  };
  const { files } = state;
  const title = files?.length === 1 ? t("Upload {name}", { name: files[0]?.name ?? "" }) : plural(files?.length ?? 0, { one: "Upload {n} file", other: "Upload {n} files" });
  return (
    <>
      <input ref={input} type="file" multiple hidden onChange={(e) => void pick(e.target.files)} />
      <button type="button" className="button" aria-busy={state.busy} onClick={() => input.current?.click()}>
        <Upload aria-hidden="true" />
        {t("Upload files")}
      </button>
      <RefusalText error={state.error ?? null} />
      <Dialog open={files !== undefined} label={title} onClose={() => setState({})}>
        <SaveForm
          repo={p.repo}
          branch={p.branch}
          from={p.from}
          title={title}
          changes={() => (files ?? []).map((f) => ({ do: "upload", path: p.folder ? `${p.folder}/${f.name}` : f.name, file: f.id }))}
          onCancel={() => setState({})}
          onSaved={() => setState({})}
        />
      </Dialog>
    </>
  );
}
