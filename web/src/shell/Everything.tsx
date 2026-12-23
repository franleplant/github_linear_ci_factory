// Every page there is, in one list that can be searched. What the menu leaves out is here.
import { type ReactNode, useState } from "react";
import { Link } from "react-router";
import { others, places } from "../places";
import { t } from "../text";
import { type Area, Notice, Page, Section } from "../ui";

export type Setting = { id: string; name: string; icon: ReactNode; run: () => void };

function AreaRow(p: { area: Area }) {
  return (
    <li className="row">
      <p.area.icon aria-hidden="true" />
      <Link className="row-main" to={`/${p.area.path}`}>
        {p.area.name}
      </Link>
    </li>
  );
}

export function Everything(p: { settings: Setting[] }) {
  const [text, setText] = useState("");
  const words = text.toLowerCase().split(/\s+/).filter(Boolean);
  const fits = (name: string, group: string) => words.every((w) => `${name} ${group}`.toLowerCase().includes(w));
  const groups = [...places.map((l) => ({ name: l.name, areas: [l.leads, ...l.holds] })), { name: t("Set up once"), areas: others }]
    .map((g) => ({ ...g, areas: g.areas.filter((a) => fits(a.name, g.name)) }))
    .filter((g) => g.areas.length > 0);
  const you = t("You");
  const settings = p.settings.filter((s) => fits(s.name, you));
  return (
    <Page title={t("More")}>
      <div className="field everything-find">
        <input type="search" aria-label={t("Find a page")} placeholder={t("Find a page")} value={text} onChange={(e) => setText(e.target.value)} />
      </div>
      <div className="everything">
        {groups.map((g) => (
          <Section key={g.name} title={g.name}>
            <ul className="everything-list" aria-label={g.name}>
              {g.areas.map((a) => (
                <AreaRow key={a.path} area={a} />
              ))}
            </ul>
          </Section>
        ))}
        {settings.length > 0 && (
          <Section title={you}>
            <ul className="everything-list" aria-label={you}>
              {settings.map((s) => (
                <li key={s.id} className="row">
                  {s.icon}
                  <button type="button" className="row-main" onClick={s.run}>
                    {s.name}
                  </button>
                </li>
              ))}
            </ul>
          </Section>
        )}
      </div>
      {groups.length === 0 && settings.length === 0 && (
        <Notice title={t("No page is called that")}>
          <p>{t("Try another word, or find what is on the pages with the command menu.")}</p>
        </Notice>
      )}
    </Page>
  );
}
