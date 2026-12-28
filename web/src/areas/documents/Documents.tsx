// Documents: the list, the page of one, its comments and its history (PLAN-11).
import { Archive, ArchiveRestore, Check, FilePlus, History as Clock, MessageSquare, Pencil, RotateCcw } from "lucide-react";
import { Suspense, lazy, useEffect, useRef, useState } from "react";
import { Link, Route, Routes, useNavigate, useParams, useSearchParams } from "react-router";
import { useAct, useAll, useRead } from "../../api/client";
import type { DocBrief, DocComment, Ops, Sitting } from "../../api/ops.gen";
import { number, plural, rich, t } from "../../text";
import { Act, Anchored, By, Dialog, Form, FormButton, Loaded, Notice, ObjectPage, Page, RefusalText, Row, Rows, Said, Section, SelectField, Side, Tabs, Tag, TextField, Time, WithNames, useMembers } from "../../ui";
import { useTeams } from "../plans/fields";
import { useMe } from "../tickets/state";
import type { Chosen, Jump } from "./Editor";
import { Right, Since, StillChecked, useNews } from "./Trust";
import { headingsOf } from "./headings";
import "./documents.css";

type DocDetail = Ops["documents.get"]["output"];

// It is large, and only needed once a document is open.
const Editor = lazy(() => import("./Editor"));

const teamOf = (place: string): string | undefined => (place.startsWith("team:") ? place.slice(5) : undefined);
const projectOf = (place: string): string | undefined => (place.startsWith("project:") ? place.slice(8) : undefined);

/** `at` is the place it belongs to, if the page already says so. */
export function NewDocument(p: { at?: string; primary?: boolean }) {
  const go = useNavigate();
  const teams = useTeams();
  const projects = useAll("projects.list", {}, !p.at).data?.items ?? [];
  const places = [
    ...teams.map((x) => ({ value: `team:${x.value}`, name: x.name })),
    ...projects.map((x) => ({ value: `project:${x.project.id}`, name: t("{name}, a project", { name: x.project.name }) })),
  ];
  return (
    <FormButton
      op="documents.create"
      primary={p.primary ?? false}
      icon={<FilePlus aria-hidden="true" />}
      submit={t("Create document")}
      input={(form) => {
        const place = p.at ?? String(form.get("place"));
        return { title: String(form.get("title")), team: teamOf(place) ?? null, project: projectOf(place) ?? null };
      }}
      onDone={(d) => void go(`/docs/d/${d.id}`)}
    >
      <TextField name="title" label={t("Title")} required autoFocus maxLength={200} />
      {!p.at && <SelectField name="place" label={t("Belongs to")} hint={t("Whoever can write there can write in it, and whoever can read there can read it.")} options={places} />}
    </FormButton>
  );
}

/** `places` says what each belongs to, where the page does not. */
export function DocumentRows(p: { label: string; documents: DocBrief[]; places?: boolean }) {
  return (
    <Rows label={p.label}>
      {p.documents.map((d) => (
        <Row
          key={d.id}
          to={`/docs/d/${d.id}`}
          title={d.title}
          meta={
            <span className="ticket-meta">
              {p.places && (
                <span>
                  <WithNames text={d.place} />
                </span>
              )}
              {d.open_comments > 0 && <span>{plural(d.open_comments, { one: "1 comment", other: "{n} comments" })}</span>}
              {d.still_checked && <StillChecked />}
              <By of={d.changed_by} />
              <Time at={d.changed_at} style="age" />
            </span>
          }
        />
      ))}
    </Rows>
  );
}

/** More than these are looked through by typing. */
const MANY = 10;

/** What changed first, then what people wrote. What agents wrote by themselves is one line that opens. */
function Sorted(p: { items: DocBrief[] }) {
  const [words, setWords] = useState("");
  const wanted = words.trim().toLowerCase();
  const found = p.items.filter((d) => wanted.split(/\s+/).every((w) => d.title.toLowerCase().includes(w)));
  const changed = found.filter((d) => d.changed_since_read);
  const rest = found.filter((d) => !d.changed_since_read);
  const people = rest.filter((d) => d.by_person);
  const agents = rest.filter((d) => !d.by_person);
  const groups = [
    { name: t("Changed since you read them"), all: changed },
    { name: t("From people"), all: people },
    { name: t("Only from agents"), all: agents },
  ].filter((g) => g.all.length > 0);
  return (
    <>
      {p.items.length > MANY && <TextField type="search" name="words" label={t("Find a document")} placeholder={t("Words of its title")} onChange={setWords} />}
      {wanted && (
        <p className="small">
          <Link to={`/search?${new URLSearchParams({ q: words.trim(), kind: "document" })}`}>{t("Look inside the texts too")}</Link>
        </p>
      )}
      {found.length === 0 && (
        <p className="muted" role="status">
          {t("No title has these words.")}
        </p>
      )}
      {groups.length === 1 && groups[0] ? (
        <DocumentRows label={t("Documents")} documents={groups[0].all} places />
      ) : (
        groups.map((g) => (
          <Section key={`${g.name} ${wanted !== ""}`} title={g.name} note={number(g.all.length)} folded={g.all === agents && !wanted && agents.length > MANY}>
            <DocumentRows label={g.name} documents={g.all} places />
          </Section>
        ))
      )}
    </>
  );
}

function All() {
  const [search] = useSearchParams();
  const archived = search.has("away");
  const read = useAll("documents.list", { archived });
  return (
    <Page
      title={t("Documents")}
      actions={<NewDocument primary />}
      tabs={
        <Tabs
          label={t("Which documents")}
          at={archived ? "/docs?away" : "/docs"}
          tabs={[
            { to: "/docs", name: t("In use") },
            { to: "/docs?away", name: t("Put away") },
          ]}
        />
      }
    >
      <Loaded read={read}>
        {({ items }) =>
          items.length > 0 ? (
            archived ? <DocumentRows label={t("Documents")} documents={items} places /> : <Sorted items={items} />
          ) : archived ? (
            <Notice title={t("Nothing is put away")}>
              <p>{t("A document that is no longer needed can be put away from its page. Links to it still work.")}</p>
            </Notice>
          ) : (
            <Notice title={t("No documents yet")}>
              <p>{t("Write down what should be built and why. Several people can write at once, comment on a passage, and turn it into a ticket.")}</p>
            </Notice>
          )
        }
      </Loaded>
    </Page>
  );
}

function Thread(p: { subject: string; comment: DocComment; here: string | undefined; canSettle: boolean; onOpen: () => void }) {
  const c = p.comment;
  const [answering, setAnswering] = useState(false);
  return (
    <li data-open={p.here !== undefined && p.here === c.id}>
      <Anchored subject={p.subject} part={c.id} label={t("comment")}>
        {c.quote && (
          <button type="button" className="quote" onClick={p.onOpen} title={t("Show it in the text")}>
            <bdi>{c.quote}</bdi>
          </button>
        )}
        <Said text={c.text} lines />
        <p className="muted small by">
          <By of={c.by} /> <Time at={c.at} />
        </p>
        {c.replies.length > 0 && (
          <ul className="replies">
            {c.replies.map((r) => (
              <li key={`${r.at} ${r.by.member} ${r.text}`}>
                <Anchored subject={p.subject} part={`${c.id}.${r.at}`} label={t("reply")}>
                  <Said text={r.text} lines />
                  <p className="muted small by">
                    <By of={r.by} /> <Time at={r.at} />
                  </p>
                </Anchored>
              </li>
            ))}
          </ul>
        )}
        {answering ? (
          <Form op="documents.reply" submit={t("Reply")} input={(form) => ({ comment: c.id, text: String(form.get("text")) })} onDone={() => setAnswering(false)} onCancel={() => setAnswering(false)}>
            <TextField name="text" label={t("Your reply")} rows={3} required autoFocus />
          </Form>
        ) : (
          <p className="actions">
            <button type="button" className="button quiet" onClick={() => setAnswering(true)}>
              {t("Reply")}
            </button>
            {p.canSettle && <Act op="documents.resolve" input={{ comment: c.id, resolved: !c.resolved }} label={c.resolved ? t("Open again") : t("Settle")} icon={c.resolved ? RotateCcw : Check} />}
          </p>
        )}
      </Anchored>
    </li>
  );
}

function Comments(p: { detail: DocDetail; me: string | undefined; open: string | undefined; onOpen: (comment: string) => void; onNew: () => void }) {
  const { document: d, comments } = p.detail;
  const place = new Map(d.marks.map((m) => [m.comment, m.from]));
  // In the order of the text. Those on all of it come last.
  const order = [...comments].sort((a, b) => (place.get(a.id) ?? Number.MAX_SAFE_INTEGER) - (place.get(b.id) ?? Number.MAX_SAFE_INTEGER));
  const settled = order.filter((c) => c.resolved);
  const list = (all: DocComment[]) => (
    <ul className="threads">
      {all.map((c) => (
        <Thread key={c.id} subject={`document:${d.id}`} comment={c} here={p.open} canSettle={p.detail.can_write || c.by.member === p.me} onOpen={() => p.onOpen(c.id)} />
      ))}
    </ul>
  );
  return (
    <Side title={t("Comments")}>
      {comments.length === 0 && <p className="muted small">{t("Select some text to comment on it.")}</p>}
      {list(order.filter((c) => !c.resolved))}
      <button type="button" className="button quiet on-all" onClick={p.onNew}>
        {t("Comment on all of it")}
      </button>
      {settled.length > 0 && (
        <details>
          <summary>{plural(settled.length, { one: "1 settled comment", other: "{n} settled comments" })}</summary>
          {list(settled)}
        </details>
      )}
    </Side>
  );
}

/** The headings of a long text, to go to. A short one is seen whole. */
function Contents(p: { text: string; go: (nth: number) => void }) {
  const all = headingsOf(p.text);
  if (all.length < 3) return null;
  const top = Math.min(...all.map((h) => h.level));
  return (
    <Side title={t("Contents")}>
      <nav aria-label={t("Contents")}>
        <ol className="contents">
          {all.map((h, n) => (
            <li key={h.at} data-level={h.level - top}>
              <button type="button" dir="auto" onClick={() => p.go(n)}>
                {h.name}
              </button>
            </li>
          ))}
        </ol>
      </nav>
    </Side>
  );
}

function OneDocument() {
  const { id = "" } = useParams();
  const read = useRead("documents.get", { document: id });
  return <Loaded read={read}>{(d) => <Shown key={id} d={d} />}</Loaded>;
}

const roomBeside = () => matchMedia("(min-width: 721px)").matches;

function Shown(p: { d: DocDetail }) {
  const { d } = p;
  const x = d.document;
  const id = x.id;
  const me = useMe();
  const person = useMembers().get(me ?? "")?.kind === "person";
  const seen = useNews(d, me);
  const [open, setOpen] = useState<string>();
  const [about, setAbout] = useState<Chosen | "all">();
  const [ticket, setTicket] = useState<Chosen>();
  const jump = useRef<Jump>({});
  const teams = useTeams();
  // How often a comment was looked for from the text, which opens the details, and from its side.
  const [sought, setSought] = useState({ comment: 0, text: 0 });
  const show = (comment: string, what: "comment" | "text") => {
    setOpen(comment);
    setSought((n) => ({ ...n, [what]: n[what] + 1 }));
  };
  const comments = sought.comment;
  useEffect(() => {
    if (!open || !comments) return;
    // Once the details are there, and the text has the focus from the press.
    const timer = setTimeout(() => document.getElementById(open)?.scrollIntoView({ block: roomBeside() ? "nearest" : "center" }), 50);
    return () => clearTimeout(timer);
  }, [comments]);
  useEffect(() => {
    if (open && sought.text) document.querySelector(`[data-comment="${open}"]`)?.scrollIntoView({ block: roomBeside() ? "nearest" : "center" });
  }, [sought.text]);
  const passage = (c: Chosen) => ({ version: c.version, from: c.from, to: c.to });
  const team = teamOf(x.place);
  const project = projectOf(x.place);
  const last = { who: <By key="who" of={x.changed_by} />, when: <Time key="when" at={x.changed_at} /> };
  const waiting = d.comments.filter((c) => !c.resolved);
  const first = waiting[0];
  // Nobody stands for what an agent wrote. A line above the text asks about what changed later.
  const asks = d.can_write && person && !d.by_person && !seen.news && x.text.trim() !== "";
  return (
      <ObjectPage
        subject={`document:${id}`}
        title={x.title}
        crumbs={[{ name: t("Documents"), to: "/docs" }]}
        status={x.archived_at ? <Tag>{t("Put away")}</Tag> : x.checked?.version === x.version && <StillChecked by={x.checked} />}
        actions={asks && <Right document={x} />}
        facts={
          <>
            <Link to={project ? `/plans/p/${project}` : `/tickets/${team}`}>
              <bdi>{d.place_name}</bdi>
            </Link>
            {!seen.news && x.checked?.version !== x.version && <span className="last-change">{x.version === 0 ? rich("Written by {who} {when}", last) : rich("Changed by {who} {when}", last)}</span>}
            <Link to={`/docs/d/${id}/history`} className="to-history">
              <Clock aria-hidden="true" />
              {t("History")}
            </Link>
            {first && (
              <button type="button" className="to-comments" onClick={() => show(first.id, "comment")}>
                <MessageSquare aria-hidden="true" />
                {plural(waiting.length, { one: "1 comment", other: "{n} comments" })}
              </button>
            )}
          </>
        }
        begin={waiting.length > 0 && roomBeside()}
        reveal={comments}
        more={
          d.can_write ? (
            <>
              <FormButton op="documents.edit" editing={`document:${id}`} label={t("Edit title")} icon={<Pencil aria-hidden="true" />} submit={t("Save")} input={(form) => ({ document: id, title: String(form.get("title")) })}>
                <TextField name="title" label={t("Title")} required autoFocus defaultValue={x.title} maxLength={200} />
              </FormButton>
              {person && x.text.trim() !== "" && (x.checked?.version === x.version ? <Act op="documents.check" input={{ document: id, version: x.version, right: false }} label={t("Take back that it is right")} icon={RotateCcw} /> : !asks && !seen.news && <Right document={x} />)}
              <Act op="documents.archive" input={{ document: id, archived: true }} label={t("Put away")} icon={Archive} done={t("The document is put away")} undo={() => ({ op: "documents.archive", input: { document: id, archived: false } })} />
            </>
          ) : (
            x.archived_at && <Act op="documents.archive" input={{ document: id, archived: false }} label={t("Bring back")} icon={ArchiveRestore} />
          )
        }
        side={
          <>
            <Contents text={x.text} go={(nth) => {
                if (jump.current.go) jump.current.go(nth);
                else jump.current.wanted = nth;
              }} />
            <Comments detail={d} me={me} open={open} onOpen={(c) => show(c, "text")} onNew={() => setAbout("all")} />
          </>
        }
      >
        <Since detail={d} news={seen.news} person={person} onRead={seen.read} onDone={seen.done} />
        <Suspense
          fallback={
            // Its text can be read before it can be written in.
            <div data-state="loading">
              <h2 className="unseen">{t("Text")}</h2>
              <Said text={x.text} />
            </div>
          }
        >
          <Editor key={id} jump={jump} detail={d} me={me} open={open} onOpen={(c) => show(c, "comment")} onComment={setAbout} onTicket={setTicket} />
        </Suspense>
        <Dialog open={about !== undefined} label={t("Comment on document")} onClose={() => setAbout(undefined)}>
          {about && (
            <Form
              op="documents.comment"
              submit={t("Comment")}
              input={(form) => ({ document: id, text: String(form.get("text")), ...(about === "all" ? {} : passage(about)) })}
              onDone={(c) => {
                setAbout(undefined);
                setOpen(c.id);
              }}
              onCancel={() => setAbout(undefined)}
            >
              {about !== "all" && <blockquote className="quote"><bdi>{about.quote}</bdi></blockquote>}
              <TextField name="text" label={t("Comment")} rows={4} required autoFocus />
            </Form>
          )}
        </Dialog>
        <Dialog open={ticket !== undefined} label={t("New ticket from passage")} onClose={() => setTicket(undefined)}>
          {ticket && (
            <Form
              op="documents.make_ticket"
              submit={t("Create ticket")}
              input={(form) => ({ document: id, ...passage(ticket), title: String(form.get("title") ?? "").trim() || null, team: String(form.get("team") ?? "") || null })}
              onDone={() => setTicket(undefined)}
              onCancel={() => setTicket(undefined)}
            >
              <blockquote className="quote"><bdi>{ticket.quote}</bdi></blockquote>
              <TextField name="title" label={t("Title")} hint={t("The first line of the passage, if you leave it empty.")} autoFocus maxLength={200} />
              <SelectField key={teams.length} name="team" label={t("Team")} {...(team ? { defaultValue: team } : {})} options={teams} />
            </Form>
          )}
        </Dialog>
      </ObjectPage>
    );
}

/** A line that stayed. A heading looks like one, without its marks. */
function Line(p: { text: string; last: boolean }) {
  const [, name] = /^#{1,3}\s+(.+)$/.exec(p.text) ?? [];
  return (
    <>
      {name ? <strong>{name}</strong> : p.text}
      {!p.last && "\n"}
    </>
  );
}

function Changes(p: { document: string; sitting: Sitting }) {
  const read = useRead("documents.compare", { document: p.document, from: p.sitting.from, to: p.sitting.to });
  return (
    <Loaded read={read}>
      {(runs) => (
        <div className="compared" dir="auto">
          {runs.map((r, n) => {
            const key = `${n} ${r.fate}`;
            if (r.fate === "added") return <ins key={key}>{r.text}</ins>;
            if (r.fate === "removed") return <del key={key}>{r.text}</del>;
            // Long stretches that stayed as they were are folded, with a little on both sides.
            const lines = r.text.split("\n");
            return <span key={key}>{(lines.length > 9 ? [...lines.slice(0, 3), "⋯", ...lines.slice(-3)] : lines).map((l, i) => <Line key={i} text={l} last={i === (lines.length > 9 ? 6 : lines.length - 1)} />)}</span>;
          })}
        </div>
      )}
    </Loaded>
  );
}
function History() {
  const { id = "" } = useParams();
  const go = useNavigate();
  const [search, setSearch] = useSearchParams();
  const doc = useRead("documents.get", { document: id });
  const before = search.get("before");
  const read = useRead("documents.history", { document: id, before: before ? Number(before) : null });
  const restore = useAct("documents.restore");
  return (
    <Loaded read={doc}>
      {(d) => (
        <Page
          title={t("History")}
          crumbs={[
            { name: t("Documents"), to: "/docs" },
            { name: d.document.title, to: `/docs/d/${id}` },
          ]}
        >
          <Loaded read={read}>
            {({ sittings, next }) => {
              const at = sittings.find((s) => String(s.to) === search.get("at")) ?? sittings[0];
              if (!at)
                return (
                  <Notice title={t("Nothing was changed yet")}>
                    <p>{t("Once someone edits the text, what they changed is shown here, and you can go back to any version.")}</p>
                  </Notice>
                );
              return (
                <div className="versions">
                  <nav aria-label={t("Versions")}>
                    <ul>
                      {sittings.map((s) => (
                        <li key={s.to}>
                          <Link to={`?${new URLSearchParams({ ...(before ? { before } : {}), at: String(s.to) })}`} aria-current={s === at ? "page" : undefined}>
                            <By of={s.by} />
                            <span className="muted small tabular">
                              <Time at={s.at} /> · {plural(s.added + s.removed, { one: "1 letter changed", other: "{n} letters changed" })}
                            </span>
                          </Link>
                        </li>
                      ))}
                    </ul>
                    {next && (
                      <button type="button" className="button quiet" onClick={() => setSearch({ before: String(next) })}>
                        {t("Earlier")}
                      </button>
                    )}
                  </nav>
                  <Section
                    title={t("What changed")}
                    actions={
                      d.can_write && (
                        <button type="button" className="button" aria-busy={restore.isPending} onClick={() => restore.mutate({ document: id, version: at.from }, { onSuccess: () => void go(`/docs/d/${id}`) })}>
                          <RotateCcw aria-hidden="true" />
                          {t("Go back to before this")}
                        </button>
                      )
                    }
                  >
                    <RefusalText error={restore.error} />
                    <Changes document={id} sitting={at} />
                  </Section>
                </div>
              );
            }}
          </Loaded>
        </Page>
      )}
    </Loaded>
  );
}

export function Documents() {
  return (
    <Routes>
      <Route index element={<All />} />
      <Route path="d/:id" element={<OneDocument />} />
      <Route path="d/:id/history" element={<History />} />
      <Route path="*" element={<Notice title={t("Not here")}>{t("There is no such page of documents.")}</Notice>} />
    </Routes>
  );
}
