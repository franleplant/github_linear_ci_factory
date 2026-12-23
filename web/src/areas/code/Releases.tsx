// Versions of a repository that were released, with notes, files, and what is in them.
import { Download, PackagePlus, Paperclip, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Link, useLocation } from "react-router";
import { Refused, call, fileUrl, upload, useRead } from "../../api/client";
import type { File as Kept, Release, RepoView } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Act, By, CheckField, EvidenceOf, FormButton, Loaded, Notice, Reference, RefusalText, Said, Tag, TextField, Time } from "../../ui";
import { size } from "./Files";
import { RepoPage, short } from "./parts";
import * as links from "./links";

type Attached = Pick<Kept, "id" | "name" | "size">;

/** The notes, which can be begun from what was merged since the last release. */
function Notes(p: { repo: RepoView; notes: string }) {
  const [state, setState] = useState<{ notes: string; round: number; busy?: boolean; error?: Refused; since?: string | null }>({ notes: p.notes, round: 0 });
  const box = useRef<HTMLDivElement>(null);
  const draft = async () => {
    const form = box.current?.closest("form");
    if (!form) return;
    const data = new FormData(form);
    setState((s) => ({ notes: String(data.get("notes")), round: s.round, busy: true }));
    try {
      const d = await call("code.draft_notes", { repo: p.repo.id, tag: String(data.get("tag")).trim() || "next", at: String(data.get("at") ?? "").trim() || null });
      setState((s) => ({ notes: [s.notes.trim(), d.notes].filter(Boolean).join("\n\n"), round: s.round + 1, since: d.since ?? null }));
    } catch (e) {
      setState((s) => ({ notes: s.notes, round: s.round, ...(e instanceof Refused ? { error: e } : {}) }));
    }
  };
  return (
    <div ref={box} className="release-notes">
      <TextField key={state.round} name="notes" label={t("Notes")} hint={t("What is new for those who use it. Markdown works here.")} rows={8} defaultValue={state.notes} />
      <span className="actions">
        <button type="button" className="button" aria-busy={state.busy} onClick={() => void draft()}>
          {t("Add what changed")}
        </button>
        {state.since !== undefined && <span className="muted small" role="status">{state.since ? t("Added what changed since {tag}. Edit it as you like.", { tag: state.since }) : t("Added what changed. Edit it as you like.")}</span>}
      </span>
      <RefusalText error={state.error ?? null} />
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
function Fields(p: { repo: RepoView; release?: Release }) {
  const r = p.release;
  return (
    <>
      {r?.published_at ? <input type="hidden" name="tag" value={r.tag} /> : <TextField name="tag" label={t("Tag")} hint={t("Such as v1.2. It is made if there is none yet.")} defaultValue={r?.tag ?? ""} required mono autoFocus />}
      {!r && <TextField name="at" label={t("Branch or commit")} hint={t("Not needed if the tag exists")} defaultValue={p.repo.default_branch} mono />}
      <TextField name="title" label={t("Title")} hint={t("The tag, if left empty")} defaultValue={r && r.title !== r.tag ? r.title : ""} />
      <Notes repo={p.repo} notes={r?.notes ?? ""} />
      <Attach files={r?.files ?? []} />
      <CheckField name="early" label={t("Early version")} hint={t("For trying out, before others rely on it.")} defaultChecked={r?.early ?? false} />
    </>
  );
}

function OneRelease(p: { repo: RepoView; release: Release; latest: boolean }) {
  const { repo, release: r } = p;
  const writes = repo.access === "write" || repo.access === "manage";
  const which = { repo: repo.id, release: r.id };
  // Someone came for exactly this one, before the list was there.
  const { hash } = useLocation();
  const section = useRef<HTMLElement>(null);
  // Judging every pull request of every release takes long, so only when someone looks.
  const [open, setOpen] = useState(false);
  useEffect(() => {
    if (hash.slice(1) === r.id) section.current?.scrollIntoView();
  }, [hash, r.id]);
  return (
    <section ref={section} id={r.id} className="release">
      <header>
        <h2>
          <span dir="auto">{r.title}</span> {!r.published_at && <Tag tone="wait">{t("Draft")}</Tag>} {r.early && <Tag>{t("Early version")}</Tag>} {p.latest && <Tag tone="good">{t("Latest")}</Tag>}
        </h2>
        {writes && (
          <span className="actions">
            {!r.published_at && (
              <Act op="code.edit_release" primary input={{ ...which, tag: r.tag, title: r.title, notes: r.notes, early: r.early, files: r.files.map((f) => f.id), publish: true }} label={t("Publish")} />
            )}
            <FormButton op="code.edit_release" editing={`release:${repo.id}/${r.id}`} label={t("Edit")} submit={t("Save release")} input={(form) => ({ ...which, ...text(form) })}>
              <Fields repo={repo} release={r} />
            </FormButton>
            <Act op="code.delete_release" input={which} label={t("Delete")} />
          </span>
        )}
      </header>
      <p className="muted small release-facts">
        <Link className="mono" to={links.files(repo.name, "", r.published_at ? r.tag : (r.commit ?? undefined))}>
          {r.tag}
        </Link>
        {r.commit && (
          <Link className="mono" to={links.commit(repo.name, r.commit)}>
            {short(r.commit)}
          </Link>
        )}
        <By of={r.made_by} />
        <Time at={r.published_at ?? r.made_at} />
      </p>
      {r.notes && <Said text={r.notes} />}
      {r.pulls.length > 0 && (
        <details onToggle={(e) => setOpen(e.currentTarget.open)}>
          <summary>{plural(r.pulls.length, { one: "{n} pull request, with its evidence", other: "{n} pull requests, each with its evidence" })}</summary>
          <ul className="release-pulls">
            {r.pulls.map((x) => (
              <li key={x.subject}>
                <Reference subject={x.subject} />{" "}
                {x.tickets.map((s) => (
                  <Reference key={s} subject={s} plain />
                ))}
              </li>
            ))}
          </ul>
          {open && <EvidenceOf subject={`release:${repo.id}/${r.id}`} />}
        </details>
      )}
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
    </section>
  );
}

export function Releases(p: { repo: RepoView }) {
  const { repo } = p;
  const read = useRead("code.releases", { repo: repo.id });
  const writes = (repo.access === "write" || repo.access === "manage") && !repo.empty;
  return (
    <RepoPage
      repo={repo}
      at="releases"
      actions={
        writes && (
          <FormButton op="code.create_release" primary icon={<PackagePlus aria-hidden="true" />} submit={t("Save release")} input={(form) => ({ repo: repo.id, ...text(form), at: String(form.get("at")).trim() || null, draft: form.get("draft") === "on" })}>
            <Fields repo={repo} />
            <CheckField name="draft" label={t("Save as a draft")} hint={t("Only those who can write see it, until you publish it.")} />
          </FormButton>
        )
      }
    >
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
        {(r) => {
          const latest = r.items.find((x) => x.published_at && !x.early)?.id;
          return (
            <div className="rules">
              {r.items.map((x) => (
                <OneRelease key={x.id} repo={repo} release={x} latest={x.id === latest} />
              ))}
            </div>
          );
        }}
      </Loaded>
    </RepoPage>
  );
}
