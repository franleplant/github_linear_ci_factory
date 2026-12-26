// What a repository is made of, in plain words, so that people go on understanding what is built
// in it (CODE-19).
import { useEffect } from "react";
import { Link, useSearchParams } from "react-router";
import { call, useRead } from "../../api/client";
import type { Does, Ops, LastLook, PartView, RepoView } from "../../api/ops.gen";
import { fromServer, plural, rich, t } from "../../text";
import { Act, By, Commit, Facts, FormButton, Loaded, Notice, Reference, Row, Rows, Said, Section, StatusMark, TextField, Time, Who } from "../../ui";
import { Behind, RepoPage } from "./parts";
import * as links from "./links";

const nameOf = (path: string): string => path || t("Everything else");
const canWrite = (r: RepoView): boolean => r.state === "active" && (r.access === "write" || r.access === "manage");

/** What someone did when they last looked, and when. */
type PartDetail = Ops["code.part"]["output"];

function Looked(p: { look: LastLook | null | undefined }) {
  if (!p.look) return <span className="muted">{t("Nobody yet")}</span>;
  const { how, at, by } = p.look;
  const when = <Time key="when" at={at} />;
  if (how === "read") return <span>{rich("Read {when}", { when })}</span>;
  const who = <Who key="who" id={by ?? ""} />;
  return <span className="map-look">{how === "approved" ? rich("Approved by {who} {when}", { who, when }) : rich("Reviewed by {who} {when}", { who, when })}</span>;
}

/** Who says so, where it was not the code. */
function Marks(p: { does: Does }) {
  const { does } = p;
  return (
    <>
      {does.written_by === "program" && <StatusMark mark="warn">{does.model ? t("Written by a model") : t("Written by a program")}</StatusMark>}
      {does.out_of_date && <StatusMark mark="warn" tone="wait">{t("Out of date: the code changed since")}</StatusMark>}
    </>
  );
}

function Parts(p: { repo: RepoView; parts: PartView[]; label: string }) {
  return (
    <table className="map" aria-label={p.label}>
      <thead>
        <tr>
          <th>{t("Part")}</th>
          <th>{t("Changes in 30 days")}</th>
          <th>{t("Last looked at by a person")}</th>
        </tr>
      </thead>
      <tbody>
        {p.parts.map((x) => (
          <tr key={x.path}>
            <td>
              <Link className="mono finger" to={links.part(p.repo.name, x.path)}>
                {nameOf(x.path)}
              </Link>
              {x.does ? (
                <>
                  <Said text={x.does.text} />
                  <Marks does={x.does} />
                </>
              ) : (
                <p className="muted">{t("Nobody has said yet what this does.")}</p>
              )}
              {x.claims.failing > 0 && <StatusMark mark="warn" tone="bad">{plural(x.claims.failing, { one: "{n} claim about it fails", other: "{n} claims about it fail" })}</StatusMark>}
            </td>
            <td className="tabular">
              <span className="map-label">{t("Changes in 30 days")}</span> {x.changes}
            </td>
            <td>
              <span className="map-label">{t("Last looked at by a person")}</span> <Looked look={x.looked} />
              {x.unseen != null && <StatusMark mark="warn" tone="wait">{plural(x.unseen, { one: "{n} change that no person has looked at", other: "{n} changes that no person has looked at" })}</StatusMark>}
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

/** A model describes what nobody has, if someone asks for it. */
function Writing(p: { repo: RepoView; map: Ops["code.map"]["output"] }) {
  const { map, repo } = p;
  const missing = map.parts.filter((x) => !x.does || (x.does.model && x.does.out_of_date)).length;
  if (map.writing > 0)
    return (
      <p role="status">
        <StatusMark mark="half" tone="active">{plural(map.writing, { one: "A model is describing {n} part", other: "A model is describing {n} parts" })}</StatusMark>
      </p>
    );
  if (!canWrite(repo) || missing === 0) return null;
  return (
    <div className="map-writing">
      <p>
        {plural(missing, { one: "{n} part has no description, or one that is out of date.", other: "{n} parts have no description, or one that is out of date." })} {!map.has_model && t("You can describe them yourself, or let a model do it, under Agents, Models.")}
        {map.has_model && map.problem && <span className="muted"> {fromServer(map.problem)}</span>}
      </p>
      {map.has_model && <Act op="code.write_descriptions" input={{ repo: repo.id }} label={t("Have a model describe them")} />}
    </div>
  );
}

function Whole(p: { repo: RepoView }) {
  const { repo } = p;
  const read = useRead("code.map", { repo: repo.id });
  return (
    <Loaded
      read={read}
      empty={(r) =>
        r.parts.length === 0 && (
          <Notice title={r.reading ? t("Reading the code") : t("Nothing to map yet")}>
            <p>{r.reading ? t("The map is here in a moment.") : t("Once the default branch has files, each part of the repository is listed here with what it does.")}</p>
          </Notice>
        )
      }
    >
      {(r) => {
        const first = r.parts.filter((x) => x.unseen != null);
        const rest = r.parts.filter((x) => x.unseen == null);
        return (
          <div className="rules">
            {r.reading && (
              <p className="muted" role="status">
                {t("The code changed. The map follows in a moment.")}
              </p>
            )}
            <Writing repo={repo} map={r} />
            {first.length > 0 && (
              <Section title={t("Look at these first")}>
                <p className="muted">{t("They change often, and no person has looked at them for a week or longer.")}</p>
                <Parts repo={repo} parts={first} label={t("Look at these first")} />
              </Section>
            )}
            {rest.length > 0 && (
              <Section title={first.length > 0 ? t("The other parts") : t("Parts")}>
                <Parts repo={repo} parts={rest} label={t("Parts")} />
              </Section>
            )}
          </div>
        );
      }}
    </Loaded>
  );
}

/** What it does, who says so, and a way to say it better. */
function About(p: { repo: RepoView; part: PartDetail }) {
  const { repo, part } = p;
  const does = part.does;
  const input = { repo: repo.id, part: part.path };
  const said = { who: <By key="w" of={does?.by ?? { member: "" }} />, when: <Time key="t" at={does?.at ?? 0} />, commit: <Commit key="c" repo={repo.id} id={does?.commit ?? ""} /> };
  return (
    <section className="map-does">
      {does ? <Said text={does.text} /> : <p className="muted">{t("Nobody has said yet what this does.")}</p>}
      {does && <Marks does={does} />}
      {does && (
        <p className="muted small">
          {does.written_by === "code"
            ? rich("From {file}, in the code itself.", { file: <Link key="f" className="mono" to={links.files(repo.name, does.path) + (does.line ? `#L${does.line}` : "")}>{does.path}</Link> })
            : does.model
              ? rich("Asked for by {who} {when}, for the code at {commit}.", said)
              : rich("Written by {who} {when}, for the code at {commit}.", said)}
        </p>
      )}
      {canWrite(repo) && (
        <span className="actions">
          <FormButton op="code.describe_part" label={does ? t("Correct this") : t("Say what it does")} submit={t("Save description")} input={(form) => ({ ...input, text: String(form.get("text")) })}>
            <TextField name="text" label={t("What it does")} hint={t("In a few plain sentences, for someone who has never seen this code. Leave it empty to show what the code itself says.")} rows={5} defaultValue={does?.text ?? ""} autoFocus />
          </FormButton>
        </span>
      )}
    </section>
  );
}

type Place = { part: string; files: number; path: string; line: number };
function Uses(p: { repo: RepoView; title: string; none: string; places: Place[] }) {
  const { repo } = p;
  return (
    <Section title={p.title}>
      {p.places.length === 0 ? (
        <p className="muted">{p.none}</p>
      ) : (
        <Rows label={p.title}>
          {p.places.map((u) => (
            <Row
              key={u.part}
              title={nameOf(u.part)}
              to={links.part(repo.name, u.part)}
              // The whole row leads to the part, except where something else lies above it.
              actions={
                <span className="meta">
                  {u.files > 0 ? plural(u.files, { one: "In {n} file", other: "In {n} files" }) : t("Only its package file says so")},{" "}
                  <Link className="mono" to={`${links.files(repo.name, u.path)}#L${u.line}`}>
                    {t("such as {file}", { file: u.path.split("/").pop() ?? "" })}
                  </Link>
                </span>
              }
            />
          ))}
        </Rows>
      )}
    </Section>
  );
}

function Detail(p: { repo: RepoView; path: string }) {
  const { repo } = p;
  const read = useRead("code.part", { repo: repo.id, part: p.path });
  return (
    <Loaded read={read}>
      {(x) => {
        const last = (how: LastLook["how"]) => {
          const look = x.looks.find((l) => l.how === how);
          if (!look) return <span className="muted">{t("Not yet")}</span>;
          return (
            <span className="map-look">
              <Time at={look.at} />
              {look.by && <Who id={look.by} />}
              {look.subject && <Reference subject={look.subject} plain />}
            </span>
          );
        };
        return (
          <div className="rules">
            <header className="map-head">
              <h2>
                <span className="mono" dir="ltr">
                  {nameOf(x.path)}
                </span>
              </h2>
              <Link className="button" to={links.files(repo.name, x.path)}>
                {plural(x.files, { one: "Open its {n} file", other: "Open its {n} files" })}
              </Link>
            </header>
            {x.unseen != null && (
              <StatusMark mark="warn" tone="wait">{plural(x.unseen, { one: "{n} change that no person has looked at", other: "{n} changes that no person has looked at" })}</StatusMark>
            )}
            <About repo={repo} part={x} />
            <Section title={t("When a person last looked")}>
              <Facts
                facts={[
                  [t("Read"), last("read")],
                  [t("Reviewed"), last("reviewed")],
                  [t("Approved"), last("approved")],
                ]}
              />
            </Section>
            <Uses repo={repo} title={t("It depends on")} none={t("Nothing else in this repository.")} places={x.uses_at} />
            <Uses repo={repo} title={t("What depends on it")} none={t("Nothing else in this repository, as far as names in the code tell.")} places={x.used_at} />
            <Section title={t("What must always be true")}>
              {x.holds.length === 0 ? (
                <p className="muted">{rich("Nothing is claimed about this part yet. Claims are added under {evidence}.", { evidence: <Link key="e" to={`/evidence/r/${repo.id}`}>{t("Evidence")}</Link> })}</p>
              ) : (
                <Rows label={t("What must always be true")}>
                  {x.holds.map((h) => (
                    <li className="row" key={h.claim}>
                      <span className="map-claim">
                        <Reference subject={h.claim} plain />
                      </span>
                      <span className="row-end">{h.good === true ? <StatusMark mark="done" tone="good">{t("Supported")}</StatusMark> : h.good === false ? <StatusMark mark="failed" tone="bad">{t("Failing")}</StatusMark> : <StatusMark mark="empty">{t("Nothing supports it yet")}</StatusMark>}</span>
                    </li>
                  ))}
                </Rows>
              )}
            </Section>
            <Section title={t("What changed lately")}>
              {x.latest.length === 0 ? (
                <p className="muted">{t("Nothing in the last 90 days.")}</p>
              ) : (
                <Rows label={t("What changed lately")}>
                  {x.latest.map((c) => (
                    <Row key={c.commit} title={c.title || t("No message")} to={links.commit(repo.name, c.commit)} meta={<Time at={c.at} />} status={c.brought ? <Behind why={c.brought} /> : <span className="muted small">{t("Without a pull request")}</span>} />
                  ))}
                </Rows>
              )}
            </Section>
          </div>
        );
      }}
    </Loaded>
  );
}

export function MapPage(p: { repo: RepoView }) {
  const [at] = useSearchParams();
  const path = at.get("part");
  return (
    <RepoPage repo={p.repo} at="map">
      {path === null ? (
        <Whole repo={p.repo} />
      ) : (
        <>
          <Link className="finger" to={links.map(p.repo.name)}>
            {t("All parts")}
          </Link>
          <Detail repo={p.repo} path={path} />
        </>
      )}
    </RepoPage>
  );
}

/** How long a file is open before it counts as read. */
const READING = 10_000;
/** Tells the map that someone reads this file, once they had it before them for a while. */
export function useNoteRead(repo: RepoView, path: string, isCurrent: boolean): void {
  const me = useRead("access.me", {}).data;
  const isPerson = me?.kind === "person";
  useEffect(() => {
    if (!isCurrent || !isPerson) return;
    let left = READING;
    const timer = setInterval(() => {
      if (document.visibilityState !== "visible") return;
      left -= 1000;
      if (left > 0) return;
      clearInterval(timer);
      // Whether it was noted makes no difference to whoever reads.
      call("code.note_read", { repo: repo.id, path }).catch(() => {});
    }, 1000);
    return () => clearInterval(timer);
  }, [repo.id, path, isCurrent, isPerson]);
}
