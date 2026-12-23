import { BookMarked, Plus } from "lucide-react";
import { Navigate, Route, Routes, useNavigate, useParams } from "react-router";
import { useRead } from "../../api/client";
import type { VisibilityName } from "../../api/ops.gen";
import { t } from "../../text";
import { FormButton, Loaded, Notice, Page, Row, Rows, SelectField, TextField } from "../../ui";
import { Branches } from "./Branches";
import { Comparison, OneCommit } from "./Changes";
import { Files } from "./Files";
import { History } from "./History";
import { Rules } from "./Rules";
import { Visibility } from "./parts";
import * as links from "./links";
import "./code.css";

const visibilities: [VisibilityName, string][] = [
  ["organization", t("Everyone in the organization")],
  ["private", t("Only who is invited")],
  ["public", t("Everyone, also without signing in")],
];
function NewRepository() {
  const go = useNavigate();
  return (
    <FormButton
      op="code.create"
      primary
      icon={<Plus aria-hidden="true" />}
      submit={t("Create repository")}
      input={(form) => ({
        name: String(form.get("name")),
        description: String(form.get("description")),
        visibility: String(form.get("visibility")) as VisibilityName,
      })}
      onDone={(r) => void go(links.home(r.name))}
    >
      <TextField name="name" label={t("Name")} hint={t("Letters, digits, dots, dashes and underscores. It is part of the address.")} required autoFocus maxLength={100} />
      <TextField name="description" label={t("Description")} maxLength={500} />
      <SelectField name="visibility" label={t("Who can read it")} defaultValue="organization" options={visibilities.map(([value, name]) => ({ value, name }))} />
    </FormButton>
  );
}

function List() {
  const read = useRead("code.repositories", {});
  return (
    <Page title={t("Code")} actions={<NewRepository />}>
      <Loaded
        read={read}
        empty={(r) =>
          r.items.length === 0 && (
            <Notice title={t("No repositories yet")} icon={BookMarked}>
              <p>{t("Create one, then push to it with Git. Those you are invited to show up here too.")}</p>
            </Notice>
          )
        }
      >
        {(r) => (
          <Rows label={t("Repositories")}>
            {r.items.map((x) => (
              <Row key={x.id} lead={<BookMarked aria-hidden="true" />} title={x.name} to={links.home(x.name)} meta={<bdi>{x.description}</bdi>} status={<Visibility repo={x} />} />
            ))}
          </Rows>
        )}
      </Loaded>
    </Page>
  );
}

function Repository() {
  const { repo = "" } = useParams();
  const read = useRead("code.repository", { repo });
  return (
    <Loaded read={read}>
      {(r) => (
        <Routes>
          <Route index element={<Files repo={r} />} />
          <Route path="files/*" element={<Files repo={r} />} />
          <Route path="authors/*" element={<Files repo={r} authors />} />
          <Route path="commits/*" element={<History repo={r} />} />
          <Route path="commit/:id" element={<OneCommit repo={r} />} />
          <Route path="compare" element={<Comparison repo={r} />} />
          <Route path="branches" element={<Branches repo={r} />} />
          <Route path="tags" element={<Branches repo={r} tags />} />
          <Route path="rules" element={<Rules repo={r} />} />
          <Route path="*" element={<Navigate to={links.home(r.name)} replace />} />
        </Routes>
      )}
    </Loaded>
  );
}

export function Pages() {
  return (
    <Routes>
      <Route index element={<List />} />
      <Route path=":repo/*" element={<Repository />} />
    </Routes>
  );
}
