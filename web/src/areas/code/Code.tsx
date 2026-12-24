import { BookMarked, KeyRound, Search, Trash2 } from "lucide-react";
import { Link, Route, Routes, useParams } from "react-router";
import { useAll, useRead } from "../../api/client";
import type { RepoView } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Loaded, Notice, Nowhere, Page, Rows, StatusMark, Time, usePrefs } from "../../ui";
import { Branches } from "./Branches";
import { Comparison, OneCommit } from "./Changes";
import { Edit } from "./Edit";
import { Files } from "./Files";
import { History } from "./History";
import { Releases } from "./Releases";
import { Rules } from "./Rules";
import { SearchBox, SearchPage } from "./Search";
import { DeletedPage, Settings } from "./Settings";
import { NewRepository } from "./Template";
import { Dependencies } from "./Dependencies";
import { MapPage } from "./Map";
import { AdvisoryPage } from "./Advisories";
import { ReportPage } from "./Reports";
import { Security } from "./Security";
import { Keys } from "./Signing";
import { Gone, OnTheirWay, TakeOver } from "./Transfer";
import { Visibility } from "./parts";
import * as links from "./links";
import { OneQuestion, Questions } from "./Questions";
import "./code.css";

function List() {
  const read = useAll("code.repositories", { doing: true });
  const { full } = usePrefs();
  return (
    <Page title={t("Code")} actions={<NewRepository />} more={
        <>
          <Link className="button" to="/code/~keys">
            <KeyRound aria-hidden="true" />
            {t("Your keys")}
          </Link>
          <TakeOver />
          <Link className="button" to="/code/~search">
            <Search aria-hidden="true" />
            {t("Search code")}
          </Link>
          <Link className="button" to="/code/~deleted">
            <Trash2 aria-hidden="true" />
            {t("Deleted repositories")}
          </Link>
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
          {full && <SearchBox />}
          <Rows label={t("Repositories")} className="repo-rows">
            {r.items.map((x) => (
              <OneOf key={x.id} repo={x} />
            ))}
          </Rows>
          </>
        )}
      </Loaded>
    </Page>
  );
}

/** A repository in the list, and how it is doing: what fails on its main branch, what waits to go in, and what changed last. */
function OneOf(p: { repo: RepoView }) {
  const { repo } = p;
  const { doing } = repo;
  const failing = doing?.failing ?? [];
  const { full } = usePrefs();
  return (
    <li className="row">
      <div className="repo-name">
        <Link className="row-main name" to={links.home(repo.name)}>
          <bdi>{repo.name}</bdi>
        </Link>
        <Visibility repo={repo} />
        {repo.description && <bdi className="meta">{repo.description}</bdi>}
      </div>
      <span className="repo-checks">
        {failing.length > 0 && (
          <StatusMark mark="failed" tone="bad">
            {failing.length === 1 ? t("{check} fails", { check: failing[0] ?? "" }) : plural(failing.length, { one: "{n} check fails", other: "{n} checks fail" })}
          </StatusMark>
        )}
      </span>
      <span className="repo-pulls meta">
        {doing && doing.open_pulls > 0 && (
          <Link to={`/pulls?repo=${repo.id}`}>
            {doing.open_pulls >= 100 ? t("100 or more pull requests") : plural(doing.open_pulls, { one: "{n} pull request", other: "{n} pull requests" })}
          </Link>
        )}
      </span>
      <span className="repo-last meta">
        {!full ? null : doing ? (
          <>
            <bdi>{doing.title}</bdi> <Time at={doing.changed_at} />
          </>
        ) : (
          t("Nothing pushed yet")
        )}
      </span>
    </li>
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
          <Route path="questions" element={<Questions repo={r} />} />
          <Route path="releases" element={<Releases repo={r} />} />
          <Route path="rules" element={<Rules repo={r} />} />
          <Route path="dependencies" element={<Dependencies repo={r} />} />
          <Route path="security" element={<Security repo={r} />} />
          <Route path="settings" element={<Settings repo={r} />} />
          <Route path="*" element={<Nowhere />} />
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
      <Route path="~advisories/:advisory" element={<AdvisoryPage />} />
      <Route path="~reports/:report" element={<ReportPage />} />
      <Route path="~deleted" element={<DeletedPage />} />
      <Route path="~question/:id" element={<OneQuestion />} />
      <Route path="~search" element={<SearchPage />} />
      <Route path=":repo/*" element={<Repository />} />
    </Routes>
  );
}
