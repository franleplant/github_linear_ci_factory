// The packages a repository uses, with their licenses.
import { Link, useSearchParams } from "react-router";
import { useRead } from "../../api/client";
import type { Dependency, RepoView } from "../../api/ops.gen";
import { plural, rich, t } from "../../text";
import { CheckField, Loaded, Notice, Row, Rows, SelectField, StatusMark, TextField } from "../../ui";
import { RepoPage } from "./parts";
import * as links from "./links";

const PAGE = 100;

function One(p: { repo: RepoView; d: Dependency }) {
  const { d } = p;
  const file = d.files[0] ?? "";
  return (
    <Row
      title={d.name}
      to={links.files(p.repo.name, file)}
      meta={
        <>
          <span className="mono">{d.version}</span> · {d.ecosystem} · {d.license ? <bdi>{d.license}</bdi> : t("License not known")} · <span className="mono">{file}</span>
          {d.files.length > 1 && <> {plural(d.files.length - 1, { one: "and {n} other", other: "and {n} others" })}</>}
        </>
      }
      {...(d.direct === false ? { status: <span className="muted small">{t("Brought by another")}</span> } : {})}
    />
  );
}

/** Those that fit the conditions in the address. */
function Fitting(p: { repo: RepoView }) {
  const { repo } = p;
  const [at] = useSearchParams();
  // "none" stands for those whose license is not known, and no license is called that.
  const license = at.get("license");
  const skip = Math.max(0, Number(at.get("skip")) || 0);
  const read = useRead("code.dependencies", { repo: repo.id, search: at.get("name") ?? "", direct: at.get("direct") === "yes", skip, ...(license ? { license: license === "none" ? "" : license } : {}) });
  const page = (n: number) => {
    const next = new URLSearchParams(at);
    next.set("skip", String(n));
    return `?${next}`;
  };
  return (
    <Loaded read={read}>
      {(r) => (
        <>
          <p className="muted" role="status">
            {plural(r.total, { one: "{n} package", other: "{n} packages" })}
            {r.reading && <> · {t("The code changed. The list follows in a moment.")}</>}
          </p>
          {r.items.length > 0 ? (
            <Rows label={t("Packages")}>
              {r.items.map((d) => (
                <One key={`${d.ecosystem} ${d.name} ${d.version}`} repo={repo} d={d} />
              ))}
            </Rows>
          ) : (
            <p>{t("None fits. Take away a condition to see more.")}</p>
          )}
          {(skip > 0 || r.total > skip + PAGE) && (
            <nav className="turn" aria-label={t("Pages of packages")}>
              {skip > 0 && <Link to={page(Math.max(0, skip - PAGE))}>{t("Previous")}</Link>}
              {r.total > skip + PAGE && <Link to={page(skip + PAGE)}>{t("Next")}</Link>}
            </nav>
          )}
        </>
      )}
    </Loaded>
  );
}

export function Dependencies(p: { repo: RepoView }) {
  const { repo } = p;
  const [at, setAt] = useSearchParams();
  const read = useRead("code.dependencies", { repo: repo.id });
  const set = (key: string, value: string) =>
    setAt(
      (old) => {
        const next = new URLSearchParams(old);
        next.delete("skip");
        if (value) next.set(key, value);
        else next.delete(key);
        return next;
      },
      { replace: true },
    );
  return (
    <RepoPage repo={repo} at="dependencies">
      <div className="rules">
        <Loaded
          read={read}
          empty={(r) =>
            r.files.length === 0 &&
            (r.reading ? (
              <Notice title={t("Reading the files")}>
                <p>{t("The packages are listed here in a moment.")}</p>
              </Notice>
            ) : (
              <Notice title={t("No packages are named here")}>
                <p>{t("They are read from the lock files on the default branch, such as Cargo.lock, package-lock.json, go.mod, uv.lock or Gemfile.lock. Add the lock file of your package manager to see what this repository uses, and which of it is known to be vulnerable.")}</p>
              </Notice>
            ))
          }
        >
          {(r) => (
            <>
              <section>
                <div className="code-narrow-by">
                  <TextField name="name" label={t("Name")} type="search" defaultValue={at.get("name") ?? ""} onChange={(v) => set("name", v)} />
                  <SelectField
                    name="license"
                    label={t("License")}
                    defaultValue={at.get("license") ?? ""}
                    onChange={(v) => set("license", v)}
                    options={[{ value: "", name: t("Any") }, ...r.licenses.map((l) => ({ value: l.license || "none", name: `${l.license || t("Not known")} (${l.packages})` }))]}
                  />
                  <CheckField name="direct" label={t("Only those asked for here")} defaultChecked={at.get("direct") === "yes"} onChange={(v) => set("direct", v ? "yes" : "")} />
                </div>
                <Fitting repo={repo} />
              </section>
              <section>
                <header>
                  <h2>{t("Where they are named")}</h2>
                </header>
                <Rows label={t("Files")}>
                  {r.files.map((f) => (
                    <Row
                      key={f.path}
                      title={f.path}
                      to={links.files(repo.name, f.path)}
                      {...(f.unreadable ? { status: <StatusMark mark="warn" tone="bad">{t("It cannot be read. Make it again with its tool.")}</StatusMark> } : { meta: plural(f.packages, { one: "{n} package", other: "{n} packages" }) })}
                    />
                  ))}
                </Rows>
                {(repo.access === "write" || repo.access === "manage") && (
                  <p className="muted">{rich("Which of them are known to be vulnerable is under {security}.", { security: <Link key="s" to={`${links.home(repo.name)}/security`}>{t("Security")}</Link> })}</p>
                )}
              </section>
            </>
          )}
        </Loaded>
      </div>
    </RepoPage>
  );
}
