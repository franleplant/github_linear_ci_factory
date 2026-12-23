// Steps and workflows that others use: the catalog, and a page for each (WF-18).
import { Blocks, Plus } from "lucide-react";
import { useState } from "react";
import { Link, useParams, useSearchParams } from "react-router";
import { useRead } from "../../api/client";
import type { Component, Ops, WorkflowInput } from "../../api/ops.gen";
import { plural, rich, t } from "../../text";
import { Copyable, Facts, Loaded, Notice, Page, Row, Rows, Section, Side, Tag } from "../../ui";
import { Editor } from "./Editor";
import { PlaceName } from "./common";

type Detail = Ops["components.get"]["output"];
type Definition = Ops["workflows.get"]["output"]["version"]["definition"];

const pageOf = (id: string, version?: number) => `/workflows/component/${id}${version ? `?version=${version}` : ""}`;

export function Catalog() {
  const [search, setSearch] = useState("");
  // All of them are read once, so that searching is instant.
  const read = useRead("components.list", {});
  const words = search.toLowerCase().split(/\s+/);
  const fits = (c: Component) => words.every((w) => `${c.id} ${c.name} ${c.about}`.toLowerCase().includes(w));
  return (
    <>
      <p className="muted">{t("Steps and workflows that you can use in yours. A workflow is added when it can be called: write called = true under what starts it.")}</p>
      <div className="test-tools">
        <input type="search" aria-label={t("Find a component")} placeholder={t("Find a component")} value={search} onChange={(e) => setSearch(e.target.value)} />
      </div>
      <Loaded read={read}>
        {(r) => {
          const shown = r.items.filter(fits);
          if (shown.length === 0)
            return (
              <Notice title={t("No component is about this")}>
                <p>{t("Try fewer words. If you write one, others find it here.")}</p>
              </Notice>
            );
          return (
            <Rows label={t("Components")}>
              {shown.map((c) => (
                <Row
                  key={c.id}
                  to={pageOf(c.id)}
                  title={c.name}
                  lead={<Blocks className="muted" aria-hidden="true" />}
                  meta={
                    <span className="run-meta">
                      <span className="workflows-about" dir="auto">
                        {c.about}
                      </span>
                      {c.place ? <PlaceName scope={c.place} /> : <Tag>{t("Built in")}</Tag>}
                    </span>
                  }
                />
              ))}
            </Rows>
          );
        }}
      </Loaded>
    </>
  );
}

const kinds: Record<NonNullable<WorkflowInput["kind"]>, string> = { text: t("Text"), number: t("Number"), yes_no: t("Yes or no"), choice: t("One of these") };

function Asks(p: { inputs: WorkflowInput[] }) {
  if (p.inputs.length === 0) return <p className="muted">{t("It asks for nothing.")}</p>;
  return (
    <dl className="workflows-asks">
      {p.inputs.map((i) => {
        const must = i.default === undefined || i.default === null;
        return (
          <div key={i.name}>
            <dt>
              <span className="mono">{i.name}</span> {must && <Tag tone="wait">{t("Has to be given")}</Tag>}
            </dt>
            <dd>
              {i.about && <p dir="auto">{i.about}</p>}
              <p className="muted small">
                {kinds[i.kind ?? "text"]}
                {i.options && i.options.length > 0 && <>: <bdi>{i.options.join(", ")}</bdi></>}
                {!must && i.default !== "" && <>. {rich("{value} if left out", { value: <span className="mono">{String(i.default)}</span> })}</>}
              </p>
            </dd>
          </div>
        );
      })}
    </dl>
  );
}

/** What whoever uses it as a step has to allow, in the words of the text. */
function Needs(p: { needs: Detail["needs"] }) {
  const all = Object.entries(p.needs).filter(([, v]) => Array.isArray(v) && v.length > 0) as [string, string[]][];
  if (all.length === 0) return <p className="muted">{t("Nothing beyond its own files.")}</p>;
  return (
    <ul className="abilities">
      {all.map(([field, values]) => (
        <li key={field}>
          <span className="mono">{`may.${field}`}</span>: <span className="mono">{values.join(", ")}</span>
        </li>
      ))}
    </ul>
  );
}

export function OneComponent() {
  const { id = "" } = useParams();
  const asked = Number(useSearchParams()[0].get("version")) || undefined;
  const read = useRead("components.get", { component: id, ...(asked ? { version: asked } : {}) });
  return (
    <Loaded read={read}>
      {(d) => {
        const { component: c } = d;
        return (
          <Page
            key={`${c.id}@${c.version}`}
            title={c.name}
            crumbs={[{ name: t("Components"), to: "/workflows/components" }]}
            actions={
              <Link className="button primary" to="/workflows/new" state={{ text: d.start }}>
                <Plus aria-hidden="true" />
                {t("Use in a new workflow")}
              </Link>
            }
          >
            <p className="muted" dir="auto">
              {c.about}
            </p>
            <div className="object"><div className="columns">
              <div className="main">
            <Section title={t("How to use it")}>
              {d.help && (
                <p className="component-help" dir="auto">
                  {d.help.trim()}
                </p>
              )}
              <Copyable label={t("Put this in your workflow")} value={d.example.trim()} />
              <p className="muted small">{t("Your workflow keeps this exact version until you change the number.")}</p>
            </Section>
            <Section title={t("What it asks for")}>
              <Asks inputs={d.inputs} />
            </Section>
            {d.outputs.length > 0 && (
              <Section title={t("What it gives back")}>
                <p className="muted">{t("Later steps read it like this:")}</p>
                <p className="mono">{d.outputs.map((name) => `steps.go.output.outputs.${name}`).join(", ")}</p>
              </Section>
            )}
            <Section title={t("Everything it does")}>
              <Editor text={d.text} place={c.place ?? "org"} label={t("The component as text")} />
            </Section>
              </div>
              <aside aria-label={t("Details")}>
                <Side title={t("About this component")}>
                  <Facts
                    facts={[
                      [t("Version"), c.version < d.newest ? <Link key="v" to={pageOf(c.id)}>{t("{n}, and {newest} is the newest", { n: c.version, newest: d.newest })}</Link> : String(c.version)],
                      [t("Where"), c.place ? <PlaceName key="p" scope={c.place} /> : t("Built in")],
                      [t("Use it as"), c.as_step ? t("A step of yours") : t("A run of its own")],
                    ]}
                  />
                  {!c.built_in && <Link to={`/workflows/w/${c.id}`}>{t("Open the workflow")}</Link>}
                </Side>
                {c.as_step && (
                  <Side title={t("What your workflow has to allow")}>
                    <Needs needs={d.needs} />
                  </Side>
                )}
                <Side title={t("Used by")}>
                  {d.used_by.length === 0 && <p className="muted">{t("No workflow that you can see.")}</p>}
                  <ul className="abilities">
                    {d.used_by.map((u) => (
                      <li key={u.workflow}>
                        <Link to={`/workflows/w/${u.workflow}`}>
                          <bdi>{u.name}</bdi>
                        </Link>{" "}
                        {u.versions.length > 0 && <span className="muted small">{t("version {n}", { n: u.versions.join(", ") })}</span>}
                      </li>
                    ))}
                  </ul>
                </Side>
              </aside>
            </div></div>
          </Page>
        );
      }}
    </Loaded>
  );
}

/** Says when a workflow uses an old version of something, and what to write instead. */
export function NewerParts(p: { of: Definition }) {
  const named = (p.of.steps ?? []).flatMap((s) => (s.uses ? [s.uses] : s.workflow?.version ? [`${s.workflow.id}@${s.workflow.version}`] : []));
  const all = useRead("components.list", {}, named.length > 0).data?.items ?? [];
  const old = [...new Set(named)].flatMap((name) => {
    const [id, n] = name.split("@");
    const c = all.find((x) => x.id === id);
    return c && c.version > Number(n) ? [{ name, c }] : [];
  });
  if (old.length === 0) return null;
  return (
    <div className="notice boxed" role="status">
      <strong>{plural(old.length, { one: "A component it uses has a newer version", other: "{n} components it uses have newer versions" })}</strong>
      <ul>
        {old.map(({ name, c }) => (
          <li key={name}>
            {rich("{component}: write {newer} instead of {older}", {
              component: (
                <Link to={pageOf(c.id)}>
                  <bdi>{c.name}</bdi>
                </Link>
              ),
              newer: <span className="mono">{`${c.id}@${c.version}`}</span>,
              older: <span className="mono">{name}</span>,
            })}
          </li>
        ))}
      </ul>
      <p className="muted">{t("Nothing changes until you do.")}</p>
    </div>
  );
}
