// Who owns code and which of it is critical, for a whole repository and for one file.
import { Fragment } from "react";
import { Link, useLocation } from "react-router";
import { useRead } from "../../api/client";
import type { CriticalCode, CriticalMark, Problem, RepoView, Subject } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { CodeSnippet, Loaded, StatusMark, Tag, Who, rangeHash, usePrefs } from "../../ui";
import * as links from "./links";

export function Owner(p: { who: Subject }) {
  return "member" in p.who ? (
    <Who id={p.who.member} />
  ) : (
    <span className="who">
      <bdi>{p.who.team}</bdi> <Tag>{t("Team")}</Tag>
    </span>
  );
}
function Several(p: { who: Subject[] }) {
  return (
    <span className="owners">
      {p.who.map((s) => (
        <Owner key={JSON.stringify(s)} who={s} />
      ))}
    </span>
  );
}

function Problems(p: { repo: RepoView; file: string; problems: Problem[] }) {
  if (!p.problems.length) return null;
  return (
    <ul>
      {p.problems.map((x, i) => (
        <li key={i}>
          <StatusMark mark="warn" tone="wait">
            <Link to={links.files(p.repo.name, p.file) + rangeHash({ from: x.line, to: x.line })}>{t("Line {n}", { n: x.line })}</Link> <span dir="auto">{x.text}</span>
          </StatusMark>
        </li>
      ))}
    </ul>
  );
}

/** A part of the page that has nothing in it yet. Its heading is above, so this is no heading of its own. */
function Unwritten(p: { title: string; example: string; children: string }) {
  const { full } = usePrefs();
  return (
    <div className="unwritten">
      <p>
        {p.title} <span className="muted">{p.children}</span>
      </p>
      <details open={full}>
        <summary>{t("An example")}</summary>
        <CodeSnippet language="sh" text={p.example} />
      </details>
    </div>
  );
}

const example = "# The last line that covers a file decides.\n*            @sam\n/billing/    @payments @ana";
export function OwnersOf(p: { repo: RepoView }) {
  const { repo } = p;
  const read = useRead("code.owners", { repo: repo.id }, !repo.empty);
  return (
    <section>
      <header>
        <h2>{t("Owners")}</h2>
      </header>
      <Loaded
        read={read}
        empty={(o) =>
          !o.file && (
            <Unwritten title={t("No owners yet.")} example={example}>
              {t("Say who is asked to review changes to which files. Write it in a file called .forge/owners on the default branch.")}
            </Unwritten>
          )
        }
      >
        {(o) => (
          <>
            <p className="muted">
              {t("As said by")} <Link className="mono" to={links.files(repo.name, o.file ?? "")}>{o.file}</Link>.{" "}
              {o.unowned > 0 ? plural(o.unowned, { one: "{n} file has no owner.", other: "{n} files have no owner." }) : t("Every file has an owner.")}
            </p>
            <dl className="owned">
              {o.lines.map((l) => (
                <Fragment key={l.line}>
                  <dt className="mono">{l.pattern}</dt>
                  <dd>{l.owners.length ? <Several who={l.owners} /> : <span className="muted">{t("Nobody")}</span>}</dd>
                </Fragment>
              ))}
            </dl>
            <Problems repo={repo} file={o.file ?? ""} problems={o.problems} />
          </>
        )}
      </Loaded>
    </section>
  );
}

const what = (m: CriticalMark): string => {
  if (m.part === "all") return "";
  if ("symbol" in m.part) return m.part.symbol;
  const { from, to } = m.part.lines.range;
  return from === to ? t("Line {n}", { n: from }) : t("Lines {from} to {to}", { from, to });
};
const sample = "src/auth/**            -- decides who can do what\nsrc/pay.rs#pay         -- moves money\nsrc/pay.rs:14-22       -- tries again after a timeout";
export function CriticalOf(p: { repo: RepoView }) {
  const { repo } = p;
  const read = useRead("code.critical", { repo: repo.id }, !repo.empty);
  const file = ".forge/critical";
  return (
    <section>
      <header>
        <h2>{t("Critical code")}</h2>
      </header>
      <Loaded
        read={read}
        empty={(c) =>
          !c.marks.length &&
          !c.problems.length && (
            <Unwritten title={t("Nothing is marked as critical.")} example={sample}>
              {t("Mark the code where a mistake costs most, with the reason. A rule can then ask more of changes to it. Write it in a file called .forge/critical on the default branch.")}
            </Unwritten>
          )
        }
      >
        {(c) => (
          <>
            <dl className="owned">
              {c.marks.map((m) => (
                <Fragment key={m.line}>
                  <dt>
                    <span className="mono">{m.pattern}</span> {typeof m.part === "object" && "symbol" in m.part ? <span className="mono">{what(m)}</span> : what(m)}
                  </dt>
                  <dd dir="auto">{m.reason}</dd>
                </Fragment>
              ))}
            </dl>
            <Problems repo={repo} file={file} problems={c.problems} />
          </>
        )}
      </Loaded>
    </section>
  );
}

/** Above a file: whom to ask about it, and where it is critical. */
export function AboutFile(p: { owners: Subject[]; critical: CriticalCode[] }) {
  const { search } = useLocation();
  if (!p.owners.length && !p.critical.length) return null;
  return (
    <div className="about-file">
      {p.owners.length > 0 && (
        <p>
          <span className="muted">{t("Owned by")}</span> <Several who={p.owners} />
        </p>
      )}
      {p.critical.map((c, i) => (
        <p key={i}>
          <StatusMark mark="warn" tone="wait">
            {c.lines ? (
              <Link to={{ search, hash: rangeHash(c.lines) }} replace>
                {c.symbol ? <span className="mono">{c.symbol}</span> : c.lines.from === c.lines.to ? t("Line {n}", { n: c.lines.from }) : t("Lines {from} to {to}", c.lines)}
              </Link>
            ) : (
              t("All of this file")
            )}{" "}
            {t("is critical:")} <span dir="auto">{c.reason}</span>
          </StatusMark>
        </p>
      ))}
    </div>
  );
}

const form = "# Change to the product\nFor anything that people notice.\n\n## What changes (required)\nIn plain words, for someone who does not read code.\n\n## How to undo it";
/** What pull requests here have to say (CODE-21). */
export function TemplatesOf(p: { repo: RepoView }) {
  const { repo } = p;
  const read = useRead("pulls.templates", { repo: repo.id }, !repo.empty);
  return (
    <section>
      <header>
        <h2>{t("What pull requests say")}</h2>
      </header>
      <Loaded
        read={read}
        empty={(all) =>
          all.length === 0 && (
            <Unwritten title={t("No templates yet.")} example={form}>
              {t("Say what people and agents have to write in every pull request. Write it in a file such as .forge/pull-requests/product.md on the default branch.")}
            </Unwritten>
          )
        }
      >
        {(all) =>
          all.map((x) => (
            <Fragment key={x.file}>
              <p>
                <Link to={links.files(repo.name, x.file)}><bdi>{x.title}</bdi></Link> {x.about && <span className="muted">{x.about}</span>}
              </p>
              <dl className="owned">
                {x.parts.map((y) => (
                  <Fragment key={y.name}>
                    <dt><bdi>{y.name}</bdi></dt>
                    <dd>{y.required ? t("Has to be filled in") : <span className="muted">{t("Can be left out")}</span>}</dd>
                  </Fragment>
                ))}
              </dl>
            </Fragment>
          ))
        }
      </Loaded>
    </section>
  );
}
