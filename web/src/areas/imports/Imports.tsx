// Bringing in what the organization has in other services: read it, look at it, then import it (ADM-4, ADM-6).
import { ArrowLeftRight, Paperclip, Pause, Play, Plus, RefreshCw } from "lucide-react";
import { type ReactNode, useRef, useState } from "react";
import { Link, Route, Routes, useNavigate, useParams } from "react-router";
import { Refused, upload, useRead } from "../../api/client";
import type { Import, ImportAsks, ImportSource, ImportedPerson, ImportedWhat, OpName, Ops } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Act,
  Facts,
  FormButton,
  Loaded,
  More,
  Notice,
  ObjectPage,
  Page,
  Reference,
  RefusalText,
  Row,
  Rows,
  Section,
  SelectField,
  Side,
  StatusMark,
  Tabs,
  TextField,
  Time,
  Who,
  useSubjects,
  useTeams,
} from "../../ui";
import { ImportState, inStep } from "./state";
import "./imports.css";

const whats: Record<ImportedWhat, string> = {
  channel: t("Channels"),
  repository: t("Repositories"),
  project: t("Projects"),
  cycle: t("Cycles"),
  ticket: t("Tickets"),
  pull: t("Pull requests"),
  release: t("Releases"),
  comment: t("Comments and messages"),
  review: t("Reviews"),
  link: t("Links between tickets"),
};
const busy = (i: Pick<Import, "state" | "step" | "since">): boolean => i.since == null && (i.state === "reading" || i.state === "writing");

/** One file, sent as soon as it is chosen. The form gets its identifier. */
function FileField(p: { label: string; hint?: ReactNode; accept: string[] }) {
  const [state, setState] = useState<{ id?: string; name?: string; busy?: boolean; error?: Refused }>({});
  const input = useRef<HTMLInputElement>(null);
  const pick = async (f: File | undefined) => {
    if (!f) return;
    setState({ busy: true, name: f.name });
    try {
      const kept = await upload(f);
      setState({ id: kept.id, name: kept.name });
    } catch (e) {
      setState(e instanceof Refused ? { error: e } : {});
    }
    if (input.current) input.current.value = "";
  };
  return (
    <div className="field">
      <span className="label">{p.label}</span>
      {p.hint && <span className="hint">{p.hint}</span>}
      <input type="hidden" name="file" value={state.id ?? ""} />
      <input ref={input} type="file" accept={p.accept.join(",")} aria-label={p.label} hidden onChange={(e) => void pick(e.target.files?.[0])} />
      <span className="import-file">
        <button type="button" className="button" aria-busy={state.busy} onClick={() => input.current?.click()}>
          <Paperclip aria-hidden="true" />
          {state.name ? t("Choose another file") : t("Choose file")}
        </button>
        {state.name && <span dir="auto">{state.name}</span>}
      </span>
      <RefusalText error={state.error ?? null} />
    </div>
  );
}

const given = (form: FormData, name: string): string | null => String(form.get(name) ?? "").trim() || null;

/** What the other service calls a thing is between backticks. */
const named = (text: string): ReactNode[] => text.split("`").map((x, n) => (n % 2 ? <code key={n}>{x}</code> : x));

/** One thing that a service needs before it can be read. */
function Asked(p: { what: ImportAsks; of: ImportSource }) {
  switch (p.what) {
    case "file":
      return <FileField label={t("File")} hint={named(t(p.of.how))} accept={p.of.files} />;
    case "address":
      return p.of.from === "jira" ? (
        <TextField name="address" label={t("Address")} placeholder={t("https://shop.atlassian.net")} required />
      ) : (
        <TextField name="address" label={t("Address")} hint={t("Only if it runs on your own servers.")} placeholder={t("https://git.shop.example")} />
      );
    case "user":
      return <TextField name="user" label={t("Email address of the account there")} type="email" required />;
    case "key":
      return <TextField name="key" label={t("Key")} hint={named(t(p.of.how))} type="password" autoComplete="off" required />;
    case "within":
      return <TextField name="within" label={t("Only these")} hint={t(p.of.within)} required={p.of.brings.includes("repository")} />;
  }
}

function NewImport() {
  const go = useNavigate();
  const teams = useTeams();
  const sources = useRead("imports.sources", {});
  const all = sources.data?.sources ?? [];
  const [chosen, setChosen] = useState<string>();
  const source = all.find((s) => s.from === chosen) ?? all[0];
  return (
    <FormButton
      op="imports.start"
      primary
      icon={<Plus aria-hidden="true" />}
      label={t("New import")}
      input={(form) => ({
        from: String(form.get("from")) as Ops["imports.start"]["input"]["from"],
        team: given(form, "team"),
        file: given(form, "file"),
        address: given(form, "address"),
        user: given(form, "user"),
        key: given(form, "key"),
        within: (given(form, "within") ?? "").split(/[\s,]+/).filter(Boolean),
        name: given(form, "name"),
      })}
      onDone={(i) => void go(`/imports/${i.id}`)}
    >
      <p className="muted">{t("This only reads. You see what it found before anything is written.")}</p>
      <SelectField name="from" label={t("From")} options={all.map((s) => ({ value: s.from, name: s.name }))} onChange={setChosen} />
      {source?.asks.map((a) => <Asked key={`${source.from} ${a}`} what={a} of={source} />)}
      {source?.brings.includes("ticket") && <SelectField name="team" label={t("Into the team")} options={[...teams].map(([value, name]) => ({ value, name }))} />}
      <TextField name="name" label={t("Name")} hint={t("The name of the file or the service, if you leave this empty.")} maxLength={200} />
    </FormButton>
  );
}

function All() {
  const read = useRead("imports.list", {}, true, (r) => r.items.some(busy));
  return (
    <Page title={t("Imports")} actions={<NewImport />}>
      <Loaded
        read={read}
        empty={(r) =>
          r.items.length === 0 && (
            <Notice title={t("Nothing was imported yet")}>
              <p>{t("Bring in repositories, tickets and channels from another service, with who wrote what and when. You look at everything first, and can repeat it later to pick up what changed.")}</p>
            </Notice>
          )
        }
      >
        {(r) => (
          <Rows label={t("Imports")}>
            {r.items.map((i) => (
              <Row key={i.id} to={`/imports/${i.id}`} title={i.name} meta={<Time at={i.at} />} status={<ImportState of={i} />} />
            ))}
          </Rows>
        )}
      </Loaded>
    </Page>
  );
}

type Paged = "imports.items" | "imports.people" | "imports.missed" | "imports.conflicts";
type Item<O extends Paged> = Ops[O]["output"]["items"][number];

/** A list that is read a page at a time. */
function Pages<O extends Paged>(p: { op: O; of: Import; label: string; none: string; children: (item: Item<O>) => ReactNode }) {
  const [pages, setPages] = useState(1);
  const first = useRead(p.op as OpName, { import: p.of.id } as never) as ReturnType<typeof useRead<O>>;
  return (
    <Loaded read={first} empty={(r) => r.items.length === 0 && <p className="muted">{p.none}</p>}>
      {() => (
        <Rows label={p.label}>
          <Stretch op={p.op} of={p.of.id} left={pages - 1} onMore={() => setPages(pages + 1)}>
            {p.children}
          </Stretch>
        </Rows>
      )}
    </Loaded>
  );
}
/** One page, and those after it. Each begins where the one before ends now, because an import puts what it found in order once it has read all. */
function Stretch<O extends Paged>(p: { op: O; of: string; after?: string; left: number; onMore: () => void; children: (item: Item<O>) => ReactNode }) {
  const read = useRead(p.op, { import: p.of, ...(p.after ? { after: p.after } : {}) } as Ops[O]["input"]);
  const items = (read.data?.items ?? []) as Item<O>[];
  const next = read.data?.next;
  return (
    <>
      {items.map(p.children)}
      {next && p.left > 0 && (
        <Stretch key={next} op={p.op} of={p.of} after={next} left={p.left - 1} onMore={p.onMore}>
          {p.children}
        </Stretch>
      )}
      {next && p.left === 0 && (
        <li>
          <More next={next} busy={read.isFetching} onMore={p.onMore} />
        </li>
      )}
    </>
  );
}

function Counts(p: { of: Import }) {
  const all = Object.entries(p.of.counts) as [ImportedWhat, Import["counts"][ImportedWhat]][];
  if (all.length === 0) return null;
  const written = p.of.state !== "ready" && p.of.state !== "reading";
  return (
    <table className="import-counts">
      <thead>
        <tr>
          <th scope="col">{t("What")}</th>
          <th scope="col">{t("Found")}</th>
          {written && (
            <>
              <th scope="col">{t("New here")}</th>
              <th scope="col">{t("Changed here")}</th>
              <th scope="col">{t("Left out")}</th>
            </>
          )}
        </tr>
      </thead>
      <tbody>
        {all.map(([what, c]) => (
          <tr key={what}>
            <th scope="row">{whats[what]}</th>
            <td>{c?.found}</td>
            {written && (
              <>
                <td>{c?.made}</td>
                <td>{c?.changed}</td>
                <td>{c?.left_out}</td>
              </>
            )}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function PersonRow(p: { of: ImportedPerson }) {
  const k = p.of;
  const members = useSubjects({ agents: true }).filter((o) => o.value.startsWith("member:"));
  const how = k.matched === "email" ? t("By email address") : k.matched === "chosen" ? t("Chosen by someone") : t("Not a member here");
  return (
    <Row
      title={k.name}
      meta={
        <>
          {k.email && k.email !== k.name && <span className="muted">{k.email}</span>}
          <span className="muted">{how}</span>
        </>
      }
      status={k.member ? <Who id={k.member} /> : <StatusMark mark="empty">{t("Nobody")}</StatusMark>}
      actions={
        <FormButton
          op="imports.match_person"
          label={k.member ? t("Change") : t("Match")}
          submit={t("Save")}
          input={(form) => {
            const to = String(form.get("member"));
            return { person: k.key, member: to ? to.replace("member:", "") : null };
          }}
        >
          <SelectField name="member" label={t("Who is {name} here?", { name: k.name })} defaultValue={k.member ? `member:${k.member}` : ""} options={[{ value: "", name: t("Nobody here") }, ...members]} />
        </FormButton>
      }
    />
  );
}

/** The value of a field as someone would read it. */
const plain = (v: unknown): string => (v === null || v === undefined || v === "" ? t("empty") : Array.isArray(v) ? v.map(plain).join(", ") : typeof v === "object" ? JSON.stringify(v) : String(v));

function Detail(p: { of: Import; tab: string }) {
  const i = p.of;
  if (p.tab === "people")
    return (
      <Pages op="imports.people" of={i} label={t("People")} none={t("Nobody was found in it.")}>
        {(k) => <PersonRow key={k.key} of={k} />}
      </Pages>
    );
  if (p.tab === "missed")
    return (
      <Pages op="imports.missed" of={i} label={t("Not imported")} none={t("Nothing was left out.")}>
        {(m) => (
          <li key={`${m.key} ${m.part} ${m.why}`} className="import-missed">
            <strong className="mono">{m.part ? `${m.key}: ${m.part}` : m.key}</strong>
            <span>{t(m.why)}</span>
            {m.instead && <span className="muted">{t(m.instead)}</span>}
          </li>
        )}
      </Pages>
    );
  if (p.tab === "conflicts")
    return (
      <Pages op="imports.conflicts" of={i} label={t("Conflicts")} none={t("Nothing was changed on both sides.")}>
        {(c) => (
          <li key={`${c.key} ${c.field}`} className="import-missed">
            <span>
              <Reference subject={c.subject} /> <span className="mono muted">{c.label}</span> <span className="muted">{c.field}</span>
            </span>
            <Facts
              facts={[
                [t("Here"), <span key="ours" dir="auto">{plain(c.ours)}</span>],
                [t("There"), <span key="theirs" dir="auto">{plain(c.theirs)}</span>],
              ]}
            />
            <span className="actions">
              <Act op="imports.settle_conflict" input={{ import: i.id, key: c.key, field: c.field, take: "ours" }} label={t("Keep ours")} done={t("It stays as it is here")} />
              <Act op="imports.settle_conflict" input={{ import: i.id, key: c.key, field: c.field, take: "theirs" }} label={t("Use theirs")} done={t("Changed here")} />
            </span>
          </li>
        )}
      </Pages>
    );
  return (
    <Pages op="imports.items" of={i} label={t("What was found")} none={t("What was read is shown until it is imported. Repeat the import to read again.")}>
      {(f) => (
        <Row
          key={f.key}
          title={f.title}
          {...(f.subject ? { to: `/at/${f.subject}` } : {})}
          meta={
            <>
              {/* People know a ticket or a pull request by its key. A message's is only a number. */}
              {(f.what === "ticket" || f.what === "pull") && <span className="mono muted">{f.key}</span>}
              {f.by && <bdi className="muted">{f.by}</bdi>}
              <Time at={f.at} />
            </>
          }
        />
      )}
    </Pages>
  );
}

function Actions(p: { of: Import }) {
  const i = p.of;
  const input = { import: i.id };
  return (
    <>
      {i.state === "ready" && <Act op="imports.begin" input={{ ...input, twice: i.elsewhere != null && i.round === 1 }} icon={Play} primary />}
      {i.state === "stopped" && <Act op="imports.begin" input={input} label={t("Go on")} icon={Play} primary />}
      {busy(i) && <Act op="imports.stop" input={input} label={t("Stop")} icon={Pause} />}
      {i.state === "done" && !i.step && (i.from === "github" || i.from === "linear" || i.from === "jira") && <Act op="imports.keep_in_step" input={{ ...input, on: true }} icon={ArrowLeftRight} />}
      {i.step && <Act op="imports.keep_in_step" input={{ ...input, on: false }} label={t("End keeping in step")} done={t("The two are no longer kept in step")} />}
      {!busy(i) && i.state !== "ready" && (
        <FormButton
          op="imports.repeat"
          icon={<RefreshCw aria-hidden="true" />}
          label={t("Repeat")}
          submit={t("Read again")}
          input={(form) => ({ ...input, file: given(form, "file"), key: given(form, "key") })}
        >
          <p className="muted">{t("Brings in what is new or changed there. Nothing is added twice, and what was changed here stays.")}</p>
          {i.address ? (
            <TextField name="key" label={t("New key")} hint={t("Without one, the last key is used again.")} type="password" autoComplete="off" />
          ) : (
            <FileField label={t("New export")} hint={t("Without one, the last file is read again.")} accept={i.from === "slack" ? [".zip"] : [".jsonl"]} />
          )}
        </FormButton>
      )}
    </>
  );
}

/** How both sides are kept the same, and what is in the way if they are not. */
function InStep(p: { of: Import }) {
  const s = p.of.step;
  if (!s || !inStep(p.of)) return null;
  return (
    <Section title={t("In step")}>
      <p>{t("What changes in one place changes in the other within about a minute. What changed in both places waits under Conflicts.")}</p>
      {s.problem && (
        <div className="notice boxed" role="status">
          <strong>{t("It does not work at the moment")}</strong>
          <p>{t(s.problem)}</p>
          {s.next_at && (
            <p className="muted">
              {t("It is tried again:")} <Time at={s.next_at} />
            </p>
          )}
        </div>
      )}
      <Facts
        facts={[
          [t("Turned on by"), <Who key="by" id={s.by.member} client={s.by.client} />],
          [t("Since"), <Time key="at" at={s.at} />],
          [t("Last looked"), s.looked_at ? <Time key="looked" at={s.looked_at} /> : t("Not yet")],
        ]}
      />
    </Section>
  );
}

function Acceptance(p: { of: Import }) {
  const i = p.of;
  if (i.state !== "done" && !inStep(i)) return null;
  const a = i.accepted;
  if (a && a.round === i.round)
    return (
      <Section title={t("Trust")}>
        <p>
          {a.going
            ? t("Being accepted.")
            : plural(a.count, { one: "{n} text was accepted, so agents may rely on it.", other: "{n} texts were accepted, so agents may rely on them." })}{" "}
          {!a.going && a.code ? `${t("So was the code: branches, tags, and pull requests that merged.")} ` : null}
          <Who id={a.by} /> <Time at={a.at} />
        </p>
      </Section>
    );
  return (
    <Section title={t("Trust")}>
      <p>{t("Agents treat what was imported as written by outsiders, until someone accepts it. Code is accepted only with all of it.")}</p>
      <div className="actions">
        <Act op="imports.accept" input={{ import: i.id }} label={t("Accept all of it")} />
        <Act op="imports.accept" input={{ import: i.id, only_members: true }} label={t("Accept only what members wrote")} />
      </div>
    </Section>
  );
}

function One() {
  const { id = "", tab = "" } = useParams();
  const read = useRead("imports.get", { import: id }, true, (i) => busy(i) || i.accepted?.going === true || i.step != null);
  const conflicts = useRead("imports.conflicts", { import: id });
  return (
    <Loaded read={read}>
      {(i) => (
        <ObjectPage
          subject={`import:${i.id}`}
          title={i.name}
          crumbs={[{ name: t("Imports"), to: "/imports" }]}
          status={<ImportState of={i} />}
          actions={<Actions of={i} />}
          side={
            <Side title={t("Details")}>
              <Facts
                facts={[
                  ...(i.team ? [[t("Into"), <Reference key="team" subject={`team:${i.team}`} />] as [string, ReactNode]] : []),
                  [t("Started by"), <Who key="by" id={i.by.member} client={i.by.client} />],
                  ...(i.step ? [] : [[t("Times read"), String(i.round)] as [string, ReactNode]]),
                ]}
              />
            </Side>
          }
        >
          {i.problem && (
            <div className="notice boxed" role="status">
              <strong>{i.state === "failed" ? t("It did not work") : t("Something needs attention")}</strong>
              <p>{t(i.problem)}</p>
            </div>
          )}
          {i.state === "ready" && i.round === 1 && i.elsewhere && (
            <div className="notice boxed" role="status">
              <strong>{t("Some of this is here already")}</strong>
              <p>{plural(i.elsewhere.count, { one: "Another import brought {n} of these tickets. If you go on, it exists twice.", other: "Another import brought {n} of these tickets. If you go on, they exist twice." })}</p>
              <p>
                <Link to={`/imports/${i.elsewhere.import}`}>{t("Look at that import, and repeat it instead")}</Link>
              </p>
            </div>
          )}
          {i.state === "writing" && (
            <p>
              <progress max={i.total} value={i.written} aria-label={t("Imported so far")} /> <span className="tabular muted">{t("{n} of {all}", { n: i.written, all: i.total })}</span>
            </p>
          )}
          {!inStep(i) && <Counts of={i} />}
          <InStep of={i} />
          <Acceptance of={i} />
          <Section title={t("Look closer")}>
            <Tabs
              label={t("Look closer")}
              at={tab ? `/imports/${i.id}/${tab}` : `/imports/${i.id}`}
              tabs={[
                { to: `/imports/${i.id}`, name: t("What was found") },
                { to: `/imports/${i.id}/people`, name: t("People") },
                { to: `/imports/${i.id}/missed`, name: t("Not imported"), count: i.missed },
                { to: `/imports/${i.id}/conflicts`, name: t("Conflicts"), count: conflicts.data?.items.length },
              ]}
            />
            <Detail key={inStep(i) ? tab : `${tab}:${i.round}:${i.state}`} of={i} tab={tab} />
          </Section>
        </ObjectPage>
      )}
    </Loaded>
  );
}

export function Imports() {
  return (
    <Routes>
      <Route path=":id/:tab?" element={<One />} />
      <Route path="*" element={<All />} />
    </Routes>
  );
}
