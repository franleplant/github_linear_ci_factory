// What a version brings: what people will notice first, then what they will not.
import { useState } from "react";
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { Included, RepoView } from "../../api/ops.gen";
import { list, plural, rich, t } from "../../text";
import { Tag, Who, usePrefs } from "../../ui";

/** How many that need no closer look are open at once. */
const MANY = 12;

function Change(p: { of: Included }) {
  const { subject, title, by, wanted = 0, critical = [] } = p.of;
  return (
    <li>
      <Link to={`/at/${subject}`} dir="auto">
        {title}
      </Link>
      <Who id={by.member} />
      {wanted > 0 && <Tag>{plural(wanted, { one: "{n} customer asked for it", other: "{n} customers asked for it" })}</Tag>}
      {critical.map((c) => (
        <span key={c.path} className="release-why small">
          {c.reason ? rich("{path}: {reason}", { path: <bdi className="mono">{c.path}</bdi>, reason: <bdi>{c.reason}</bdi> }) : rich("{path} decides what runs by itself", { path: <bdi className="mono">{c.path}</bdi> })}
        </span>
      ))}
    </li>
  );
}
function Fold(p: { title: string; of: Included[] }) {
  const { full } = usePrefs();
  if (p.of.length === 0) return null;
  return (
    <details open={full}>
      <summary>{p.title}</summary>
      <ul className="release-changes">
        {p.of.map((x) => (
          <Change key={x.subject} of={x} />
        ))}
      </ul>
    </details>
  );
}

const isCritical = (x: Included): boolean => (x.critical?.length ?? 0) > 0;
/** What needs a look first, then what someone waits for. */
const weight = (x: Included): number => (isCritical(x) ? 2 : 0) + (x.wanted ? 1 : 0);

export function Changes(p: { of: Included[]; others: number }) {
  const [every, setEvery] = useState(false);
  const inside = p.of.filter((x) => x.shown_as === "inside" && !isCritical(x));
  const back = p.of.filter((x) => x.shown_as === "taken_back");
  const rest = p.of.filter((x) => !inside.includes(x) && !back.includes(x)).sort((a, b) => weight(b) - weight(a));
  const shown = every ? rest : rest.filter((x, n) => n < MANY || isCritical(x));
  return (
    <>
      {rest.length > 0 && (
        <ul className="release-changes" aria-label={t("Changes")}>
          {shown.map((x) => (
            <Change key={x.subject} of={x} />
          ))}
        </ul>
      )}
      {shown.length < rest.length && (
        <button type="button" className="button quiet" onClick={() => setEvery(true)}>
          {t("Show all {n}", { n: rest.length })}
        </button>
      )}
      <Fold title={plural(inside.length, { one: "{n} change behind the scenes", other: "{n} changes behind the scenes" })} of={inside} />
      <Fold title={plural(back.length, { one: "{n} change taken back again", other: "{n} changes that cancel each other out" })} of={back} />
      {p.others > 0 && <p className="muted small">{plural(p.others, { one: "{n} commit came without a pull request.", other: "{n} commits came without a pull request." })}</p>}
    </>
  );
}

/** What someone should have looked at before they publish it. */
export function Critical(p: { of: Included[] }) {
  const all = p.of.filter((x) => isCritical(x) && x.shown_as !== "taken_back");
  if (all.length === 0) return null;
  return (
    <section className="release-notes">
      <h3>{t("Look closely first")}</h3>
      <ul className="release-changes">
        {all.map((x) => (
          <Change key={x.subject} of={x} />
        ))}
      </ul>
    </section>
  );
}

/** What merged since the last version. People do not have it yet. */
export function Unreleased(p: { repo: RepoView }) {
  const { full } = usePrefs();
  const { data } = useRead("code.draft_notes", { repo: p.repo.id, tag: "", at: null }, !p.repo.empty);
  if (!data?.since) return null;
  const { pulls = [], others = 0 } = data;
  const critical = pulls.filter((x) => isCritical(x) && x.shown_as !== "taken_back").length;
  const wanted = pulls.filter((x) => x.wanted).length;
  const count = pulls.filter((x) => x.shown_as !== "taken_back").length + others;
  if (count === 0) return null;
  const notes = [
    critical > 0 && plural(critical, { one: "{n} touches critical code", other: "{n} touch critical code" }),
    wanted > 0 && plural(wanted, { one: "{n} is what customers asked for", other: "{n} are what customers asked for" }),
  ].filter((x) => x !== false);
  return (
    <details className="folded" open={full}>
      <summary>
        <h2>{plural(count, { one: "{n} change waits for a release", other: "{n} changes wait for a release" })}</h2>
        {notes.length > 0 && <span className="muted">{list(notes)}</span>}
      </summary>
      <div className="release">
        <Changes of={pulls} others={others} />
      </div>
    </details>
  );
}
