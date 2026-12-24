import { BookMarked, KeyRound, Plus } from "lucide-react";
import { Link, Navigate, Route, Routes, useNavigate, useParams } from "react-router";
import { useAll, useRead } from "../../api/client";
import type { VisibilityName } from "../../api/ops.gen";
import { t } from "../../text";
import { FormButton, Loaded, Notice, Page, Row, Rows, SelectField, TextField } from "../../ui";
import { Branches } from "./Branches";
import { Comparison, OneCommit } from "./Changes";
import { Edit } from "./Edit";
import { Files } from "./Files";
import { History } from "./History";
import { Releases } from "./Releases";
import { Rules } from "./Rules";
import { SearchBox, SearchPage } from "./Search";
import { DeletedPage, Settings, visibilities } from "./Settings";
import { Dependencies } from "./Dependencies";
import { MapPage } from "./Map";
import { Security } from "./Security";
import { Keys } from "./Signing";
import { Gone, OnTheirWay, TakeOver } from "./Transfer";
import { Visibility } from "./parts";
import * as links from "./links";
import "./code.css";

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
  const read = useAll("code.repositories", {});
  return (
    <Page title={t("Code")} actions={
        <>
          <Link className="button" to="/code/~keys">
            <KeyRound aria-hidden="true" />
            {t("Your keys")}
          </Link>
          <TakeOver />
          <NewRepository />
        </>
      }>
      <OnTheirWay />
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
          <>
          <SearchBox />
          <Rows label={t("Repositories")}>
            {r.items.map((x) => (
              <Row key={x.id} lead={<BookMarked aria-hidden="true" />} title={x.name} to={links.home(x.name)} meta={<bdi>{x.description}</bdi>} status={<Visibility repo={x} />} />
            ))}
          </Rows>
          <p className="small">
            <Link to="/code/~deleted">{t("Deleted repositories")}</Link>
          </p>
          </>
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
      {(r) => r.moved_to ? <Gone repo={r} to={r.moved_to} /> : (
        <Routes>
          <Route index element={<Files repo={r} />} />
          <Route path="files/*" element={<Files repo={r} />} />
          <Route path="map" element={<MapPage repo={r} />} />
          <Route path="authors/*" element={<Files repo={r} authors />} />
          <Route path="edit/*" element={<Edit repo={r} />} />
          <Route path="add/*" element={<Edit repo={r} add />} />
          <Route path="commits/*" element={<History repo={r} />} />
          <Route path="commit/:id" element={<OneCommit repo={r} />} />
          <Route path="compare" element={<Comparison repo={r} />} />
          <Route path="branches" element={<Branches repo={r} />} />
          <Route path="tags" element={<Branches repo={r} tags />} />
          <Route path="releases" element={<Releases repo={r} />} />
          <Route path="rules" element={<Rules repo={r} />} />
          <Route path="dependencies" element={<Dependencies repo={r} />} />
          <Route path="security" element={<Security repo={r} />} />
          <Route path="settings" element={<Settings repo={r} />} />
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
      {/* No repository can have a name like this. */}
      <Route path="~keys" element={<Keys />} />
      <Route path="~deleted" element={<DeletedPage />} />
      <Route path="~search" element={<SearchPage />} />
      <Route path=":repo/*" element={<Repository />} />
    </Routes>
  );
}
