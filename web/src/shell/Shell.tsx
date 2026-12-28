import { Bot, CircleHelp, CloudOff, Contrast, Keyboard, LogOut, Menu as MenuIcon, Search, UserRound } from "lucide-react";
import { type ReactNode, Suspense, useEffect, useRef, useState } from "react";
import { Link, NavLink, Navigate, Route, Routes, useLocation, useNavigate, useNavigationType } from "react-router";
import { type Refusal, org, rememberOrg, signOut, useAll, useLive, useRead } from "../api/client";
import type { Member } from "../api/ops.gen";
import { ConfirmPerson } from "../account/ConfirmPerson";
import { Personal } from "../account/Personal";
import { Trouble } from "../areas/status/Trouble";
import { areas, start } from "../areas";
import { Arrivals } from "../areas/inbox/notify";
import { type Place, placeOf, places } from "../places";
import { t } from "../text";
import { Avatar, Keys, Loaded, Menu, Notice, Page, WhereFrom, useCommand } from "../ui";
import { runWhenThere, useKeys } from "../ui/commands";
import { Waiting } from "../ui/states";
import { arrive, comeBack, useMyPlace } from "../ui/arrival";
import { type Area, Areas, At, type Start } from "../ui/things";
import { Toasts } from "../ui/toast";
import { Everything } from "./Everything";
import { CommandMenu } from "./CommandMenu";
import { Confirm } from "./Confirm";
import { PlumbMark } from "./Mark";
import { Switcher } from "./Switcher";
import { Standing } from "./Standing";
import { Visitor } from "./Visitor";
import { Appearance, ForAgents, Shortcuts } from "./dialogs";
import "./shell.css";

/** Every area has its key and is in the command menu, whether or not the menu shows it. */
function AreaKey(p: { area: Area }) {
  const { area } = p;
  const go = useNavigate();
  useCommand({ id: `go:${area.path}`, name: area.name, also: area.also, keys: `g ${area.key}`, icon: <area.icon aria-hidden="true" />, run: () => void go(`/${area.path}`) });
  const icon = <area.icon aria-hidden="true" />;
  return (
    <>
      {area.pages?.map((x) => (
        <PageKey key={x.to} page={x} icon={icon} />
      ))}
      {area.starts?.map((s) => (
        <StartKey key={s.name} start={s} icon={icon} />
      ))}
    </>
  );
}
function PageKey(p: { page: NonNullable<Area["pages"]>[number]; icon: ReactNode }) {
  const { name, also, to } = p.page;
  const go = useNavigate();
  useCommand({ id: `page:${to}`, name, also, icon: p.icon, run: () => void go(to) });
  return null;
}
/** A page that can do this itself comes later, so its own command goes before this one. */
function StartKey(p: { start: Start; icon: ReactNode }) {
  const { name, also, to, command, keys, needs, named, here: Here } = p.start;
  const [wanted, setWanted] = useState(false);
  const go = useNavigate();
  const teams = useAll("access.teams", {}, needs === "write").data?.items ?? [];
  const role = useRead("access.me", {}).data?.role;
  const may = !needs || (needs === "write" ? teams.some((x) => x.access !== "read") : role === "owner" || role === "admin");
  useCommand(!may ? null : {
    id: `start:${to}:${command ?? ""}`,
    name,
    also,
    keys,
    icon: p.icon,
    named,
    run: (words) => {
      if (Here) setWanted(true);
      else void go(to);
      if (command) runWhenThere(command, words);
    },
  });
  // Only its dialog is seen. The button that belongs to it is on its own page.
  return Here && wanted ? (
    <div hidden>
      <Suspense>
        <Here />
      </Suspense>
    </div>
  ) : null;
}

function PlaceLink(p: { place: Place; here: boolean }) {
  const { place } = p;
  const { badge: Badge } = place.leads;
  return (
    <Link to={`/${place.leads.path}`} className={p.here ? "active" : undefined} aria-current={p.here ? "true" : undefined}>
      <place.icon aria-hidden="true" />
      <span>{place.name}</span>
      {/* Only what it opens on: what is deeper would be a second number that means something else. */}
      {Badge && !(p.here && place.daily.length) && <Badge />}
    </Link>
  );
}

/** The pages of the place someone is in, one step away while they are there. */
function Inside(p: { place: Place | undefined; className: string }) {
  const path = useLocation().pathname.split("/")[1];
  // Someone who came to a rarer one by a link sees where they are.
  const shown = p.place?.holds.filter((a) => p.place?.daily.includes(a) || a.path === path) ?? [];
  if (!p.place || shown.length === 0) return null;
  return (
    <nav className={p.className} aria-label={p.place.name}>
      {[p.place.leads, ...shown].map((a) => (
        <NavLink key={a.path} to={`/${a.path}`}>
          <span>{a.name}</span>
          {a.badge && <a.badge />}
        </NavLink>
      ))}
    </nav>
  );
}

function MoreLink() {
  return (
    <NavLink to="/more">
      <MenuIcon aria-hidden="true" />
      <span>{t("More")}</span>
    </NavLink>
  );
}

/** Starts each new page at its top, and tells screen readers that it changed. */
function useArrival(): React.RefObject<HTMLElement | null> {
  const main = useRef<HTMLElement>(null);
  const { pathname, hash, key } = useLocation();
  const how = useNavigationType();
  const first = useRef(true);
  useMyPlace(key);
  useEffect(() => {
    if (first.current) {
      first.current = false;
      return;
    }
    if (how === "POP" && comeBack(main.current, key)) return;
    if (!hash) arrive(main.current);
  }, [pathname, hash]);
  return main;
}

function SignedIn(p: { me: Member }) {
  const live = useLive();
  const main = useArrival();
  const area = useLocation().pathname;
  const here = placeOf(area);
  const [open, setOpen] = useState<"find" | "keys" | "look" | "agents" | null>(null);
  const close = () => setOpen(null);
  useKeys();
  const settings = [
    { id: "set:account", name: t("Your account"), also: t("profile password passkey email sign in"), icon: <UserRound aria-hidden="true" />, run: () => location.assign("/account/signing-in") },
    { id: "set:agents", name: t("This page for an agent"), icon: <Bot aria-hidden="true" />, run: () => setOpen("agents") },
    { id: "set:help", name: t("Help"), also: t("documentation guide how do i support who can help me"), icon: <CircleHelp aria-hidden="true" />, run: () => location.assign("/help/") },
    { id: "set:look", name: t("Appearance and language"), also: t("dark light theme colors text size translate"), icon: <Contrast aria-hidden="true" />, run: () => setOpen("look") },
    { id: "set:keys", name: t("Keyboard shortcuts"), keys: "?", icon: <Keyboard aria-hidden="true" />, run: () => setOpen("keys") },
    { id: "set:out", name: t("Sign out"), icon: <LogOut aria-hidden="true" />, run: () => void signOut().then(() => location.reload()) },
  ];
  useCommand({ id: "set:find", name: t("Command menu"), keys: "mod+k", icon: <Search aria-hidden="true" />, run: () => setOpen((o) => (o === "find" ? null : "find")) });
  useCommand(settings[0] ?? null);
  useCommand(settings[1] ?? null);
  useCommand(settings[2] ?? null);
  useCommand(settings[3] ?? null);
  useCommand(settings[4] ?? null);
  return (
    <div className="shell">
      {areas.map((a) => (
        <AreaKey key={a.path} area={a} />
      ))}
      <a className="skip button" href="#main">
        {t("Skip to the content")}
      </a>
      <div className="side">
        <header>
          <PlumbMark swinging={!live} />
          <Switcher />
        </header>
        <button type="button" className="button find-button" onClick={() => setOpen("find")}>
          <Search aria-hidden="true" />
          {t("Find or ask")}
          <Keys keys="mod+k" />
        </button>
        <nav aria-label={t("Main screens")}>
          {places.map((l) => (
            <PlaceLink key={l.id} place={l} here={l === here} />
          ))}
          <MoreLink />
        </nav>
        <Inside place={here} className="inside" />
        <footer>
          <Menu
            label={t("You and settings")}
            className="button quiet"
            button={
              <>
                <Avatar member={p.me} />
                <bdi>{p.me.name}</bdi>
              </>
            }
            choices={settings}
          />
        </footer>
      </div>
      <main id="main" ref={main} tabIndex={-1}>
        {!live && (
          <p className="offline" role="status">
            <CloudOff aria-hidden="true" />
            {t("Not connected. What you see may be out of date. It is tried again by itself.")}
          </p>
        )}
        {live && <Trouble area={area.split("/")[1] ?? ""} />}
        <Inside place={here} className="inside-top" />
        <Standing key={area.split("/")[1]}>
          <Suspense fallback={<Waiting />}>
            <Routes>
              {areas.map((a) => (
                <Route key={a.path} path={`/${a.path}/*`} element={<a.page />} />
              ))}
              <Route path="/more" element={<Everything settings={settings} />} />
              <Route path="/at/*" element={<At />} />
              <Route path="/confirm/:op" element={<Confirm />} />
              <Route path="/" element={<Navigate to={`/${start.path}`} replace />} />
              <Route
                path="*"
                element={
                  <Page title={t("Not here")}>
                    <Notice title={t("There is no page at this address")}>
                      <p>{t("Use the menu, or find what you were looking for.")}</p>
                      <button type="button" className="button" onClick={() => setOpen("find")}>
                        {t("Find")}
                      </button>
                    </Notice>
                  </Page>
                }
              />
            </Routes>
          </Suspense>
        </Standing>
      </main>
      <nav className="bar" aria-label={t("Main screens")}>
        {places.map((l) => (
          <PlaceLink key={l.id} place={l} here={l === here} />
        ))}
        <button type="button" onClick={() => setOpen("find")}>
          <Search aria-hidden="true" />
          <span>{t("Find")}</span>
        </button>
        <MoreLink />
      </nav>
      <CommandMenu open={open === "find"} onClose={() => setOpen((o) => (o === "find" ? null : o))} />
      <Shortcuts open={open === "keys"} onClose={close} />
      <Appearance open={open === "look"} onClose={close} />
      <ForAgents open={open === "agents"} onClose={close} />
      <Arrivals />
      <WhereFrom />
      <Toasts />
    </div>
  );
}

export function Shell() {
  const { pathname } = useLocation();
  const outside = areas.flatMap((a) => a.outside ?? []).find((o) => pathname.startsWith(`/${o.path}/`));
  if (outside && org() !== "")
    return (
      <Suspense>
        <outside.page />
      </Suspense>
    );
  return (
    <>
      {org() === "" ? <Personal /> : <Organization />}
      <ConfirmPerson />
    </>
  );
}

function Organization() {
  const me = useRead("access.me", {});
  // What was read before the session ended is still there, beside the refusal.
  const inside = me.data !== undefined && me.error?.refusal.code !== "sign_in";
  useEffect(() => {
    if (inside) rememberOrg();
  }, [inside]);
  // They may still see what is public here. A page that asks who they are asks again, and in the
  // meantime there is neither an answer nor a refusal, so the last refusal stands until an answer.
  const [refusal, setRefusal] = useState<Refusal>();
  if (me.error && me.error.refusal !== refusal) setRefusal(me.error.refusal);
  if (inside && !me.error && refusal) setRefusal(undefined);
  if (refusal?.code === "sign_in") return <Visitor refusal={refusal} />;
  if (me.data?.role === "outsider") return <Visitor me={me.data} />;
  if (me.data)
    return (
      <Areas.Provider value={areas}>
        <SignedIn me={me.data} />
      </Areas.Provider>
    );
  return (
    <main className="gate">
      <Loaded read={me}>{() => null}</Loaded>
    </main>
  );
}
