// A new repository out of another one (CODE-21), what it gets, and the labels it offers for tickets.
import { Plus } from "lucide-react";
import { useState } from "react";
import { useNavigate } from "react-router";
import { useAll, useRead } from "../../api/client";
import type { RepoView, VisibilityName } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { CheckField, FormButton, Loaded, Section, SelectField, Tag, TextField } from "../../ui";
import * as links from "./links";
import { visibilities } from "./visibilities";

/** What comes along from a template, before anything is created. */
function Gives(p: { repo: string }) {
  const read = useRead("code.template", { repo: p.repo });
  return (
    <Loaded read={read}>
      {(x) => (
        <section className="gives" aria-label={t("What comes along")} aria-live="polite">
          <p>{plural(x.files, { one: "{n} file, without its history.", other: "{n} files, without their history." })}</p>
          {x.workflows.length > 0 && (
            <>
              <h3>{t("Workflows")}</h3>
              <ul className="plain">
                {x.workflows.map((w) => (
                  <li key={w.path ?? w.name}>
                    <bdi>{w.name}</bdi>{" "}
                    <span className="muted">{w.waits_for.length === 0 ? t("Runs at once") : w.path ? t("Waits until a person accepts what it may do") : t("Off until someone turns it on")}</span>
                  </li>
                ))}
              </ul>
            </>
          )}
          {x.labels.length > 0 && (
            <>
              <h3>{t("Labels")}</h3>
              <p className="labels">
                {x.labels.map((l) => (
                  <Tag key={l}>
                    <bdi>{l}</bdi>
                  </Tag>
                ))}
              </p>
            </>
          )}
          {x.rules.length > 0 && (
            <>
              <h3>{t("Rules")}</h3>
              <ul className="plain">
                {x.rules.map((r, n) => (
                  <li key={n}>
                    <strong dir="auto">{r.title}</strong> <span className="muted">{r.says.join(" ")}</span>
                  </li>
                ))}
              </ul>
              <CheckField name="rules" label={t("Bring the rules along")} defaultChecked />
            </>
          )}
          <h3>{t("Stays behind")}</h3>
          <ul className="plain muted">
            {x.left_out.map((l) => (
              <li key={l}>{l}</li>
            ))}
          </ul>
        </section>
      )}
    </Loaded>
  );
}

/** Creates a repository. `from` is the template, if it is known already. */
export function NewRepository(p: { from?: RepoView }) {
  const go = useNavigate();
  const all = useAll("code.repositories", {}, p.from === undefined).data?.items ?? [];
  const [chosen, choose] = useState("");
  const template = p.from?.id ?? chosen;
  const here = all.filter((r) => !r.empty && !r.fix_of && r.state !== "moved");
  return (
    <FormButton
      op="code.create"
      primary={!p.from}
      {...(p.from ? { label: t("New repository from this") } : {})}
      icon={<Plus aria-hidden="true" />}
      submit={t("Create repository")}
      input={(form) => ({
        name: String(form.get("name")),
        description: String(form.get("description")),
        visibility: String(form.get("visibility")) as VisibilityName,
        ...(template ? { template, without_rules: form.get("rules") !== "on" } : {}),
      })}
      onDone={(r) => void go(links.home(r.name))}
    >
      <TextField name="name" label={t("Name")} hint={t("Letters, digits, dots, dashes and underscores. It is part of the address.")} required autoFocus maxLength={100} />
      <TextField name="description" label={t("Description")} maxLength={500} />
      <SelectField name="visibility" label={t("Who can read it")} defaultValue={p.from?.visibility ?? "organization"} options={visibilities.map(([value, name]) => ({ value, name }))} />
      {here.length > 0 && <SelectField name="template" label={t("Begin with")} options={[{ value: "", name: t("Nothing") }, ...here.map((r) => ({ value: r.id, name: t("What {name} has", { name: r.name }) }))]} onChange={choose} />}
      {template && <Gives key={template} repo={template} />}
    </FormButton>
  );
}

/** The labels as text, one on each line, with what it is for after a colon. */
const written = (all: { name: string; about?: string }[]) => all.map((l) => (l.about ? `${l.name}: ${l.about}` : l.name)).join("\n");
const read = (text: string) =>
  text.split("\n").flatMap((line) => {
    const [name = "", ...about] = line.split(":");
    return name.trim() ? [{ name: name.trim(), about: about.join(":").trim() }] : [];
  });
export function Labels(p: { repo: RepoView }) {
  const { repo } = p;
  const labels = useRead("tickets.labels", { repo: repo.id });
  const writes = (repo.access === "write" || repo.access === "manage") && repo.state === "active";
  return (
    <Section
      title={t("Labels")}
      actions={
        writes &&
        labels.data && (
          <FormButton op="tickets.set_labels" editing={`repo:${repo.id}`} label={t("Edit labels")} submit={t("Save")} input={(form) => ({ repo: repo.id, labels: read(String(form.get("labels"))) })}>
            <TextField name="labels" label={t("Labels for tickets about this repository")} hint={t("One on each line. Say after a colon what it is for, such as slow: Takes more than a second.")} rows={8} autoFocus defaultValue={written(labels.data)} />
          </FormButton>
        )
      }
    >
      <Loaded read={labels} empty={(all) => all.length === 0 && <p className="muted">{t("None. They are offered for tickets about this repository, and a repository created from this one gets the same.")}</p>}>
        {(all) => (
          <dl className="owned">
            {all.flatMap((l) => [
              <dt key={l.name}>
                <Tag>
                  <bdi>{l.name}</bdi>
                </Tag>
              </dt>,
              <dd key={`${l.name}/about`} dir="auto">
                {l.about}
              </dd>,
            ])}
          </dl>
        )}
      </Loaded>
    </Section>
  );
}
