import "./settings.css";
import { useState } from "react";
import { Link, Route, Routes, useSearchParams } from "react-router";
import { useRead } from "../../api/client";
import type { Ops, SettingFrom, SettingsOf } from "../../api/ops.gen";
import { fromServer, t } from "../../text";
import { Loaded, Notice, Nowhere, Page, Section, Tabs, Tag, TextField } from "../../ui";
import { ChoosePlace, PlaceName } from "../workflows/common";
import { Policy } from "./Policy";

type Group = Ops["settings.list"]["output"]["groups"][number];

const about: Record<SettingsOf, string> = {
  organization: t("Organization"),
  team: t("In each team"),
  repository: t("In each repository"),
  person: t("Your own"),
};
/** Where a value comes from, unless it was set in the place itself. */
const from: Record<SettingFrom, string | null> = {
  here: null,
  organization: t("From the organization"),
  both: t("Also from the organization"),
  beginning: t("Not changed"),
};

export function SettingsPage(p: { at: string; children: React.ReactNode }) {
  const [params] = useSearchParams();
  const place = params.get("in");
  const inside = (path: string) => (place ? `${path}?in=${encodeURIComponent(place)}` : path);
  return (
    <Page
      title={t("Settings")}
      actions={<ChoosePlace every={false} />}
      tabs={
        <Tabs
          label={t("Settings")}
          at={inside(p.at)}
          tabs={[
            { to: inside("/settings"), name: t("All settings") },
            { to: inside("/settings/policy"), name: t("Policy") },
          ]}
        />
      }
    >
      {p.children}
    </Page>
  );
}

function OneGroup(p: { group: Group }) {
  const { of, place, settings } = p.group;
  return (
    <Section title={about[of]} actions={place && of !== "organization" && of !== "person" ? <PlaceName scope={place} /> : null}>
      <ul className="every-setting">
        {settings.map((s) => (
          <li key={s.id}>
            <div>
              <h3>{s.address ? <Link to={s.address}>{fromServer(s.name)}</Link> : fromServer(s.name)}</h3>
              <p className="muted small">{fromServer(s.about)}</p>
            </div>
            {s.now ? (
              <p>
                <bdi>{fromServer(s.now.value)}</bdi> {from[s.now.from] && <Tag>{from[s.now.from]}</Tag>}
              </p>
            ) : (
              <p className="muted small">{of === "team" ? t("Choose a team above to see it.") : t("Choose a repository above to see it.")}</p>
            )}
          </li>
        ))}
      </ul>
    </Section>
  );
}

function All() {
  const [params] = useSearchParams();
  const place = params.get("in");
  const [words, setWords] = useState("");
  const read = useRead("settings.list", { ...(place && place !== "org" ? { place } : {}), ...(words.trim() ? { words } : {}) });
  return (
    <SettingsPage at="/settings">
      <TextField name="words" type="search" label={t("Find a setting")} placeholder={t("Such as budget, or who can push")} onChange={setWords} />
      <Loaded
        read={read}
        empty={(r) =>
          r.groups.length === 0 && (
            <Notice title={t("No setting has these words")}>
              <p>{t("Try one word, such as approvals, network or email.")}</p>
            </Notice>
          )
        }
      >
        {(r) => r.groups.map((g) => <OneGroup key={g.of} group={g} />)}
      </Loaded>
    </SettingsPage>
  );
}

export function Settings() {
  return (
    <Routes>
      <Route path="policy" element={<Policy />} />
      <Route index element={<All />} />
      <Route path="*" element={<Nowhere />} />
    </Routes>
  );
}
