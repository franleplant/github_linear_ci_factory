// Every page there is, in one list that can be searched. What the menu leaves out is here.
import { type ReactNode, useState } from "react";
import { Link } from "react-router";
import { others, places } from "../places";
import { t } from "../text";
import { type Area, Notice, Page, Section } from "../ui";

export type Setting = { id: string; name: string; icon: ReactNode; run: () => void };

/** The icon that the menu has for it, if it is there. */
const iconOf = (a: Area) => places.find((l) => l.leads === a)?.icon ?? a.icon;

/** Its deeper pages show only once someone looks for a word. */
function AreaRow(p: { area: Area; pages: NonNullable<Area["pages"]>; self: boolean }) {
  const Icon = iconOf(p.area);
  return [...(p.self ? [{ name: p.area.name, to: `/${p.area.path}` }] : []), ...p.pages].map((x) => (
    <li key={x.to} className="row">
      <Icon aria-hidden="true" />
      <Link className="row-main" to={x.to}>
        {x.name}
      </Link>
    </li>
  ));
}

export function Everything(p: { settings: Setting[] }) {
  const [text, setText] = useState("");
  const words = text.toLowerCase().split(/\s+/).filter(Boolean);
  const fits = (name: string, group: string) => words.every((w) => `${name} ${group}`.toLowerCase().includes(w));
  const self = (a: Area, group: string) => fits(`${a.name} ${a.also ?? ""}`, group);
  const pagesOf = (a: Area) => (words.length === 0 ? [] : (a.pages ?? []).filter((x) => fits(`${x.name} ${x.also ?? ""}`, "")));
  // What the menu shows already is here only for who looks for it, and for a phone, whose bar has less.
  const groups: { name: string; menu?: boolean; areas: Area[] }[] = [{ name: t("Main screens"), menu: true, areas: places.filter((l) => words.length > 0 || !l.phone).map((l) => l.leads) }, { name: t("Also every day"), areas: places.flatMap((l) => l.holds) }, { name: t("Set up once"), areas: others }]
    .map((g) => ({ ...g, areas: g.areas.filter((a) => self(a, g.name) || pagesOf(a).length > 0) }))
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
          <div key={g.name} data-menu={g.menu && words.length === 0 ? true : undefined}>
          <Section title={g.name}>
            <ul className="everything-list" aria-label={g.name}>
              {g.areas.map((a) => (
                <AreaRow key={a.path} area={a} pages={pagesOf(a)} self={self(a, g.name)} />
              ))}
            </ul>
          </Section>
          </div>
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
