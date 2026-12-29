import { Bot, ChevronLeft, CircleHelp, CloudOff, Contrast, Keyboard, LogOut, Menu as MenuIcon, Search, UserRound } from "lucide-react";
import { type MouseEvent, type ReactNode, Suspense, useEffect, useRef, useState } from "react";
import { Link, Navigate, Route, Routes, useLocation, useNavigate, useNavigationType } from "react-router";
import { type Refusal, org, rememberOrg, signOut, useAll, useLive, useRead } from "../api/client";
import type { Member } from "../api/ops.gen";
import { ConfirmPerson } from "../account/ConfirmPerson";
import { Personal } from "../account/Personal";
import { Trouble } from "../areas/status/Trouble";
import { areas, start } from "../areas";
import { Arrivals } from "../areas/inbox/notify";
import { type Place, places } from "../places";
import { t } from "../text";
import { Avatar, Keys, Loaded, Menu, Notice, Page, WhereFrom, useCommand } from "../ui";
import { runWhenThere, useKeys } from "../ui/commands";
import { Waiting } from "../ui/states";
import { arrive, comeBack, useMyPlace } from "../ui/arrival";
import { type Area, Areas, At, type Start } from "../ui/things";
import { Toasts } from "../ui/toast";
import { useNamed, useWay } from "../ui/trail";
import { Everything } from "./Everything";
import { CommandMenu } from "./CommandMenu";
import { Confirm } from "./Confirm";
import { PlumbMark } from "./Mark";
import { Switcher } from "./Switcher";
import { Standing } from "./Standing";
import { Coming, Spines, WayBack, noteList, useBackKey, useBegan } from "./Way";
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

/** `back` is there when someone is deeper in it: pressing it is then going back to it as it was left. */
function PlaceLink(p: { place: Place; here: boolean; back?: (() => void) | undefined }) {
  const { place } = p;
  const { badge: Badge } = place.leads;
  const { back } = p;
  const press = (e: MouseEvent) => {
    if (!back || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    e.preventDefault();
    back();
  };
  return (
    <Link to={`/${place.leads.path}`} data-area={place.leads.path} data-deeper={back ? true : undefined} title={back && t("Back to {page}", { page: place.name })} className={p.here ? "active" : undefined} aria-current={p.here ? "true" : undefined} onClick={press}>
      <place.icon aria-hidden="true" />
      <span>{place.name}</span>
      {back && <ChevronLeft aria-hidden="true" className="flip deeper" />}
      {Badge && <Badge />}
    </Link>
  );
}

function MoreLink(p: { here: boolean }) {
  return (
    <Link to="/more" className={p.here ? "active" : undefined} aria-current={p.here ? "true" : undefined}>
      <MenuIcon aria-hidden="true" />
      <span>{t("More")}</span>
    </Link>
  );
}

/** Starts each new page at its top, and tells screen readers that it changed. */
function useArrival(page: string | undefined): React.RefObject<HTMLElement | null> {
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
  }, [pathname, hash, page]);
  return main;
}

function SignedIn(p: { me: Member }) {
  const live = useLive();
  const area = useLocation().pathname;
  const { way, back } = useWay(areas);
  const at = way.at(-1);
  const named = useNamed();
  const main = useArrival(at?.page);
  const first = area.split("/")[1] ?? "";
  useBackKey(way);
  // The menu says where someone began, also while they are in something of another kind.
  const { place: here, back: toStart, edges } = useBegan(way);
  const [open, setOpen] = useState<"find" | "keys" | "look" | "agents" | null>(null);
  const close = () => setOpen(null);
  useKeys();
  const settings = [
    { id: "set:account", name: t("Your account"), also: t("profile password passkey email sign in"), icon: <UserRound aria-hidden="true" />, run: () => location.assign("/account/signing-in") },
    { id: "set:agents", name: t("This page for an agent"), icon: <Bot aria-hidden="true" />, run: () => setOpen("agents") },
    { id: "set:help", name: t("Help"), also: t("documentation guide how support"), icon: <CircleHelp aria-hidden="true" />, run: () => location.assign("/help/") },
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
    <div className="shell" onClickCapture={noteList}>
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
            <PlaceLink key={l.id} place={l} here={l === here} back={l === here ? toStart : undefined} />
          ))}
          <MoreLink here={!here} />
        </nav>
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
      <Spines way={way} edges={edges} />
      <main id="main" ref={main} tabIndex={-1} data-area={(at && named(at.page)?.area) ?? at?.area ?? first} data-came={back ? "back" : way.length > 1 ? "in" : "fresh"}>
        <WayBack way={way} marked={toStart !== undefined && edges.length === 0 && here?.phone === true} onFind={() => setOpen("find")} />
        {!live && (
          <p className="offline" role="status">
            <CloudOff aria-hidden="true" />
            {t("Not connected. What you see may be out of date. It is tried again by itself.")}
          </p>
        )}
        {live && <Trouble area={first} />}
        {/* What someone pressed is named at once, before the page itself is there. */}
        <div key={at?.page} className="passage">
          <div className="stage">
            <Coming page={at?.page} />
            <Standing key={first}>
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
          </div>
        </div>
      </main>
      <nav className="bar" aria-label={t("Main screens")}>
        {places
          .filter((l) => l.phone)
          .map((l) => (
            <PlaceLink key={l.id} place={l} here={l === here} back={l === here ? toStart : undefined} />
          ))}
        <MoreLink here={!here?.phone} />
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
