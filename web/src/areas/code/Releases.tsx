// Versions of a repository that were released, with notes, files, and what is in them.
import { Download, PackagePlus, Paperclip, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Link, useLocation } from "react-router";
import { Refused, call, fileUrl, upload, useRead } from "../../api/client";
import type { File as Kept, Included, Ops, Release, RepoView } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Act, Asked, By, CheckField, EvidenceOf, FormButton, Loaded, Menu, Notice, Part, RefusalText, Said, Tag, TextField, Time, Waiting, toast, usePrefs } from "../../ui";
import { size } from "./Files";
import { Changes, Critical, Unreleased } from "./InRelease";
import { RepoPage } from "./parts";
import * as links from "./links";

type Attached = Pick<Kept, "id" | "name" | "size">;

type Drafted = Ops["code.draft_notes"]["output"];
type Begun = { tag: string; notes: string; since?: string | null; pulls?: Included[]; round: number; busy?: boolean; error?: Refused };

/**
 * The tag and the notes. Both can be written from what merged since the last version, which a new
 * release begins with. What someone typed is never written over.
 */
function useBegun(repo: RepoView, first: Drafted | undefined) {
  const [begun, setBegun] = useState<Begun>({ tag: first?.next ?? "", notes: first?.notes ?? "", since: first?.since ?? null, pulls: first?.pulls ?? [], round: 0 });
  // What was written here, so that it can tell whether someone changed it.
  const own = useRef({ tag: begun.tag, notes: begun.notes });
  const write = async (form: HTMLFormElement) => {
    const now = () => {
      const data = new FormData(form);
      return { tag: String(data.get("tag") ?? "").trim(), notes: String(data.get("notes") ?? "") };
    };
    const { tag } = now();
    setBegun((s) => ({ ...s, ...now(), busy: true }));
    try {
      const data = new FormData(form);
      const d = await call("code.draft_notes", { repo: repo.id, tag: tag === own.current.tag ? "" : tag, at: String(data.get("at") ?? "").trim() || null, early: data.get("early") === "on" });
      const typed = now();
      const next = typed.tag === own.current.tag ? (d.next ?? "") : typed.tag;
      const notes = typed.notes.trim() === own.current.notes.trim() ? d.notes : [typed.notes.trim(), d.notes].filter(Boolean).join("\n\n");
      own.current = { tag: next === typed.tag && typed.tag !== own.current.tag ? own.current.tag : next, notes: d.notes };
      setBegun((s) => ({ tag: next, notes, since: d.since ?? null, pulls: d.pulls ?? [], round: s.round + 1 }));
    } catch (e) {
      setBegun((s) => ({ ...s, ...now(), busy: false, ...(e instanceof Refused ? { error: e } : {}) }));
    }
  };
  return { begun, write, isOwn: (notes: string) => notes.trim() === own.current.notes.trim() };
}
function Notes(p: { begun: Begun; onWrite: (form: HTMLFormElement) => void }) {
  const { begun } = p;
  const box = useRef<HTMLDivElement>(null);
  const write = () => {
    const form = box.current?.closest("form");
    if (form) p.onWrite(form);
  };
  return (
    <div ref={box} className="release-notes">
      <TextField key={begun.round} name="notes" label={t("Notes")} hint={t("What is new for those who use it. Markdown works here.")} rows={10} defaultValue={begun.notes} />
      <span className="actions">
        <button type="button" className="button" aria-busy={begun.busy} onClick={write}>
          {t("Write what changed")}
        </button>
        {begun.since && <span className="muted small" role="status">{t("This has what changed since {tag}. Edit it as you like.", { tag: begun.since })}</span>}
      </span>
      <RefusalText error={begun.error ?? null} />
    </div>
  );
}

function Attach(p: { files: Attached[] }) {
  const [files, setFiles] = useState(p.files);
  const [state, setState] = useState<{ busy?: boolean; error?: Refused }>({});
  const input = useRef<HTMLInputElement>(null);
  const pick = async (list: FileList | null) => {
    setState({ busy: true });
    try {
      for (const f of [...(list ?? [])]) {
        const kept = await upload(f);
        setFiles((now) => [...now, kept]);
      }
      setState({});
    } catch (e) {
      setState(e instanceof Refused ? { error: e } : {});
    }
    if (input.current) input.current.value = "";
  };
  return (
    <div className="field">
      <span className="label">{t("Files to download")}</span>
      {files.map((f) => (
        <span key={f.id} className="attached">
          <input type="hidden" name="file" value={f.id} />
          <span dir="auto">{f.name}</span> <span className="muted small">{size(f.size)}</span>
          <button type="button" className="icon-button" aria-label={t("Take out {name}", { name: f.name })} onClick={() => setFiles((now) => now.filter((x) => x.id !== f.id))}>
            <X aria-hidden="true" />
          </button>
        </span>
      ))}
      <input ref={input} type="file" multiple hidden onChange={(e) => void pick(e.target.files)} />
      <button type="button" className="button" aria-busy={state.busy} onClick={() => input.current?.click()}>
        <Paperclip aria-hidden="true" />
        {t("Add files")}
      </button>
      <RefusalText error={state.error ?? null} />
    </div>
  );
}

const text = (form: FormData) => ({
  tag: String(form.get("tag")).trim(),
  title: String(form.get("title")),
  notes: String(form.get("notes")),
  early: form.get("early") === "on",
  files: form.getAll("file").map(String),
});
function Edited(p: { repo: RepoView; release: Release }) {
  const r = p.release;
  const { begun, write } = useBegun(p.repo, undefined);
  return (
    <>
      {r.published_at ? <input type="hidden" name="tag" value={r.tag} /> : <TextField name="tag" label={t("Tag")} defaultValue={r.tag} required mono autoFocus />}
      <TextField name="title" label={t("Title")} hint={t("The tag, if left empty")} defaultValue={r.title !== r.tag ? r.title : ""} />
      <Notes begun={begun.round > 0 || begun.busy || begun.error ? begun : { ...begun, notes: r.notes }} onWrite={(form) => void write(form)} />
      <Attach files={r.files} />
      <CheckField name="early" label={t("Early version")} hint={t("For trying out, before others rely on it.")} defaultChecked={r.early} />
    </>
  );
}
/** A new one begins with what waits for it, so that publishing is one look and one press. */
function Fields(p: { repo: RepoView; first: Drafted | undefined; onDraft: (on: boolean) => void }) {
  const { first } = p;
  const { begun, write } = useBegun(p.repo, first);
  const [from, setFrom] = useState(p.repo.default_branch);
  const [early, setEarly] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const again = () => {
    const form = box.current?.closest("form");
    if (form) void write(form);
  };
  return (
    <>
      <TextField key={`tag ${begun.round}`} name="tag" label={t("Tag")} hint={first?.since ? t("The last one was {tag}.", { tag: begun.since ?? first.since }) : t("Such as v1.2. It is made if there is none yet.")} defaultValue={begun.tag} required mono autoFocus={begun.round === 0} />
      <TextField name="title" label={t("Title")} hint={t("The tag, if left empty")} />
      <Notes begun={begun} onWrite={(form) => void write(form)} />
      <Attach files={[]} />
      <Critical of={begun.pulls ?? []} />
      <CheckField name="draft" label={t("Save as a draft")} hint={t("Only those who can write see it, until you publish it.")} onChange={p.onDraft} />
      <Part title={t("Where from")} now={early ? t("{branch}, as an early version", { branch: from }) : from}>
        <div ref={box} className="stacked" onBlur={(e) => e.target instanceof HTMLInputElement && e.target.name === "at" && e.target.value.trim() !== from && (setFrom(e.target.value.trim()), again())}>
          <TextField name="at" label={t("Branch or commit")} hint={t("Not needed if the tag exists")} defaultValue={p.repo.default_branch} mono />
          <CheckField name="early" label={t("Early version")} hint={t("For trying out, before others rely on it.")} onChange={(on) => (setEarly(on), again())} />
        </div>
      </Part>
    </>
  );
}
/** Asks when the form opens. What the page behind it shows can be a moment old. */
function Fresh(p: { repo: RepoView; onDraft: (on: boolean) => void }) {
  const [first, setFirst] = useState<{ is?: Drafted }>();
  const id = p.repo.id;
  useEffect(() => {
    let here = true;
    // Without it the form begins empty, and whoever fills it in is told what is wrong.
    void call("code.draft_notes", { repo: id, tag: "", at: null })
      .then((is) => here && setFirst({ is }))
      .catch(() => here && setFirst({}));
    return () => {
      here = false;
    };
  }, [id]);
  return first ? <Fields repo={p.repo} first={first.is} onDraft={p.onDraft} /> : <Waiting />;
}
function NewRelease(p: { repo: RepoView }) {
  const { repo } = p;
  const [draft, setDraft] = useState(false);
  return (
    <FormButton
      op="code.create_release"
      primary
      icon={<PackagePlus aria-hidden="true" />}
      submit={draft ? t("Save draft") : t("Publish")}
      onDone={(r) => toast({ text: r.published_at ? t("{tag} is published", { tag: r.tag }) : t("Draft saved") })}
      input={(form) => ({ repo: repo.id, ...text(form), at: String(form.get("at")).trim() || null, draft: form.get("draft") === "on" })}
    >
      <Fresh repo={repo} onDraft={setDraft} />
    </FormButton>
  );
}

function OneRelease(p: { repo: RepoView; release: Release; since: Release | undefined; latest: boolean }) {
  const { repo, release: r } = p;
  const writes = repo.access === "write" || repo.access === "manage";
  const which = { repo: repo.id, release: r.id };
  const { full } = usePrefs();
  // Someone came for exactly this one, before the list was there.
  const { hash } = useLocation();
  const section = useRef<HTMLDetailsElement>(null);
  const isAsked = hash.slice(1) === r.id;
  // Judging every pull request of every release takes long, so only when someone looks.
  const [evidence, setEvidence] = useState(false);
  const [deleting, setDeleting] = useState(false);
  useEffect(() => {
    if (isAsked) section.current?.scrollIntoView();
  }, [isAsked]);
  const count = r.pulls.length + (r.others ?? 0);
  return (
    <details ref={section} id={r.id} className="folded" open={full || isAsked || p.latest || !r.published_at}>
      <summary>
        <h2 className="release-name">
          <span dir="auto">{r.title}</span> {!r.published_at && <Tag tone="wait">{t("Draft")}</Tag>} {r.early && <Tag>{t("Early version")}</Tag>} {p.latest && <Tag tone="good">{t("Latest")}</Tag>}
        </h2>
        <span className="muted small">
          {r.title !== r.tag && <bdi className="mono">{r.tag}</bdi>} <Time at={r.published_at ?? r.made_at} />
        </span>
      </summary>
      <div className="release">
        <div className="release-facts muted small">
          <By of={r.made_by} />
          <Link to={links.files(repo.name, "", r.published_at ? r.tag : (r.commit ?? undefined))}>{t("See the files")}</Link>
          {p.since && r.commit && <Link to={links.compare(repo.name, p.since.tag, r.published_at ? r.tag : r.commit)}>{t("Compare with {tag}", { tag: p.since.tag })}</Link>}
          {writes && (
            <span className="actions">
              {!r.published_at && (
                <Act op="code.edit_release" primary input={{ ...which, tag: r.tag, title: r.title, notes: r.notes, early: r.early, files: r.files.map((f) => f.id), publish: true }} label={t("Publish")} done={t("{tag} is published", { tag: r.tag })} />
              )}
              <FormButton op="code.edit_release" editing={`release:${repo.id}/${r.id}`} label={t("Edit")} submit={t("Save release")} input={(form) => ({ ...which, ...text(form) })}>
                <Edited repo={repo} release={r} />
              </FormButton>
              <Menu label={t("More about {name}", { name: r.title })} choices={[{ name: t("Delete release"), run: () => setDeleting(true) }]} />
            </span>
          )}
        </div>
        {r.notes && <Said text={r.notes} plain />}
        {r.files.length > 0 && (
          <ul className="downloads">
            {r.files.map((f) => (
              <li key={f.id}>
                <a href={fileUrl(f.id)} download={f.name}>
                  <Download aria-hidden="true" />
                  <span dir="auto">{f.name}</span>
                </a>{" "}
                <span className="muted small">{size(f.size)}</span> <span className="muted small mono" title={t("SHA-256, to check that a copy is the same")}>{f.hash.slice(0, 16)}</span>
              </li>
            ))}
          </ul>
        )}
        {count > 0 && (
          // Whoever is about to publish it looks at what is in it.
          <details open={full || !r.published_at} className="release-in">
            <summary>{plural(count, { one: "{n} change in it", other: "{n} changes in it" })}</summary>
            <Changes of={r.pulls} others={r.others ?? 0} />
            {r.pulls.length > 0 && (
              <details onToggle={(e) => setEvidence(e.currentTarget.open)}>
                <summary>{t("Evidence for each")}</summary>
                {evidence && <EvidenceOf subject={`release:${repo.id}/${r.id}`} />}
              </details>
            )}
          </details>
        )}
        {deleting && <Asked op="code.delete_release" input={which} done={t("Release deleted")} onClose={() => setDeleting(false)} />}
      </div>
    </details>
  );
}

export function Releases(p: { repo: RepoView }) {
  const { repo } = p;
  const read = useRead("code.releases", { repo: repo.id });
  const writes = (repo.access === "write" || repo.access === "manage") && !repo.empty;
  return (
    <RepoPage repo={repo} at="releases" actions={writes && <NewRelease repo={repo} />}>
      <Loaded
        read={read}
        empty={(r) =>
          r.items.length === 0 && (
            <Notice title={t("No releases yet")}>
              <p>{t("A release gives a version a name, says what is new in it, and has files to download.")}</p>
            </Notice>
          )
        }
      >
        {(r) => (
          <div className="release-list">
            <Unreleased repo={repo} />
            {r.items.map((x) => (
              <OneRelease key={x.id} repo={repo} release={x} since={r.items.find((o) => o.id === x.since)} latest={x.id === r.latest} />
            ))}
          </div>
        )}
      </Loaded>
    </RepoPage>
  );
}
