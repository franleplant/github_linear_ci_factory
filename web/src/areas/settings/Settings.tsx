import "./settings.css";
import { useState } from "react";
import { Link, Route, Routes, useSearchParams } from "react-router";
import { useRead } from "../../api/client";
import type { Ops, SettingFrom, SettingsOf } from "../../api/ops.gen";
import { fromServer, t } from "../../text";
import { Loaded, Notice, Nowhere, Page, Section, Tabs, Tag, TextField, usePrefs } from "../../ui";
import { useCommands } from "../../ui/commands";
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
  // What is usual is not said.
  beginning: null,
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

function OneGroup(p: { group: Group; looking: boolean; explained: boolean }) {
  const { of, place, settings } = p.group;
  // Until a place is chosen there is only what could be set there.
  const none = settings.every((s) => !s.now);
  return (
    <Section title={about[of]} folded={none && !p.looking} note={none && (of === "team" ? t("Choose a team above to see them.") : t("Choose a repository above to see them."))} actions={place && of !== "organization" && of !== "person" ? <PlaceName scope={place} /> : null}>
      <ul className="every-setting">
        {settings.map((s) => (
          <li key={s.id}>
            <div>
              <h3>{s.address ? <Link to={s.address}>{fromServer(s.name)}</Link> : fromServer(s.name)}</h3>
              {(p.explained || !s.now) && <p className="muted small">{fromServer(s.about)}</p>}
            </div>
            {s.now && (
              <p>
                <bdi>{fromServer(s.now.value)}</bdi> {from[s.now.from] && <Tag>{from[s.now.from]}</Tag>}
              </p>
            )}
          </li>
        ))}
      </ul>
    </Section>
  );
}

/** What belongs to whoever looks and to this browser, and to no organization. The command menu has them too. */
const mine = () => [
  { command: "set:account", name: t("Your account"), about: t("How you sign in, with a password, a passkey or a second factor, and where you are signed in now."), words: t("email password passkeys 2fa two-factor codes recovery sessions devices ssh gpg keys delete") },
  { command: "set:look", name: t("Appearance and language"), about: t("Light or dark, and the language of the interface, in this browser."), words: t("theme colors night display translation") },
  { command: "set:keys", name: t("Keyboard shortcuts"), about: t("Every key that does something, and whether single letters do."), words: t("hotkeys accessibility speech") },
];
const has = (text: string, words: string): boolean => {
  const low = text.toLowerCase();
  // One and several are the same, as they are for the server.
  return words.toLowerCase().split(/\s+/).every((w) => low.includes(w.replace(/(?<=.{4})es$|s$/, "")));
};

function Mine(p: { settings: ReturnType<typeof mine>; explained: boolean }) {
  const commands = useCommands();
  return (
    <Section title={t("Your account and this browser")}>
      <ul className="every-setting">
        {p.settings.map((s) => (
          <li key={s.command}>
            <div>
              <h3>
                <button type="button" className="link" onClick={() => commands.find((c) => c.id === s.command)?.run()}>
                  {s.name}
                </button>
              </h3>
              {p.explained && <p className="muted small">{s.about}</p>}
            </div>
          </li>
        ))}
      </ul>
    </Section>
  );
}

function All() {
  const [params] = useSearchParams();
  const place = params.get("in");
  const { full } = usePrefs();
  const [words, setWords] = useState(params.get("find") ?? "");
  const read = useRead("settings.list", { ...(place && place !== "org" ? { place } : {}), ...(words.trim() ? { words } : {}) });
  // The name and the value say it to most. Whoever looks for something sees what each is for.
  const explained = full || words.trim() !== "";
  const own = place && place !== "org" ? [] : mine().filter((s) => has(`${s.name} ${s.about} ${s.words}`, words.trim()));
  return (
    <SettingsPage at="/settings">
      <TextField name="words" type="search" label={t("Find a setting")} placeholder={t("Such as budget, or who can push")} defaultValue={words} onChange={setWords} />
      <Loaded
        read={read}
        empty={(r) =>
          r.groups.length === 0 &&
          own.length === 0 && (
            <Notice title={t("No setting has these words")}>
              <p>
                {t("Try one word, such as approvals, network or email.")} <Link to={`/search?q=${encodeURIComponent(words.trim())}`}>{t("Look everywhere else")}</Link>
              </p>
            </Notice>
          )
        }
      >
        {(r) => (
          <>
            {r.groups.map((g) => (
              <OneGroup key={g.of} group={g} looking={words.trim() !== ""} explained={explained} />
            ))}
            {own.length > 0 && <Mine settings={own} explained={explained} />}
          </>
        )}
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
