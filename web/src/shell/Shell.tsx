import { Bot, CircleHelp, CloudOff, Contrast, Keyboard, LogOut, Menu as MenuIcon, Search, UserRound } from "lucide-react";
import { Suspense, useEffect, useRef, useState } from "react";
import { NavLink, Navigate, Route, Routes, useLocation, useNavigate } from "react-router";
import { org, rememberOrg, signOut, useLive, useRead } from "../api/client";
import type { Member } from "../api/ops.gen";
import { ConfirmPerson } from "../account/ConfirmPerson";
import { NoWayIn } from "../account/NoWayIn";
import { Personal } from "../account/Personal";
import { areas, start } from "../areas";
import { Arrivals } from "../areas/inbox/notify";
import { t } from "../text";
import { Avatar, Dialog, Keys, Loaded, Menu, Notice, useCommand } from "../ui";
import { useKeys } from "../ui/commands";
import { Waiting } from "../ui/states";
import { type Area, Areas, At } from "../ui/things";
import { Toasts } from "../ui/toast";
import { CommandMenu } from "./CommandMenu";
import { PlumbMark } from "./Mark";
import { Switcher } from "./Switcher";
import { Standing } from "./Standing";
import { Appearance, ForAgents, Shortcuts } from "./dialogs";
import "./shell.css";

function AreaLink(p: { area: Area; onGo?: () => void }) {
  const { area } = p;
  const go = useNavigate();
  useCommand({ id: `go:${area.path}`, name: area.name, keys: `g ${area.key}`, icon: <area.icon aria-hidden="true" />, run: () => void go(`/${area.path}`) });
  return (
    <NavLink to={`/${area.path}`} {...(p.onGo ? { onClick: p.onGo } : {})}>
      <area.icon aria-hidden="true" />
      <span>{area.name}</span>
      {area.badge && <area.badge />}
    </NavLink>
  );
}

/** Starts each new page at its top, and tells screen readers that it changed. */
function useArrival(): React.RefObject<HTMLElement | null> {
  const main = useRef<HTMLElement>(null);
  const { pathname, hash } = useLocation();
  const first = useRef(true);
  useEffect(() => {
    if (first.current) {
      first.current = false;
      return;
    }
    if (hash) return;
    scrollTo(0, 0);
    // Moving between tabs keeps the focus on the tab.
    if (!main.current?.contains(document.activeElement)) main.current?.focus({ preventScroll: true });
  }, [pathname, hash]);
  return main;
}

const TABS = 4;

function SignedIn(p: { me: Member }) {
  const live = useLive();
  const main = useArrival();
  const area = useLocation().pathname;
  const [open, setOpen] = useState<"find" | "keys" | "look" | "agents" | "more" | null>(null);
  const close = () => setOpen(null);
  useKeys();
  const settings = [
    { id: "set:account", name: t("Your account"), icon: <UserRound aria-hidden="true" />, run: () => location.assign("/account/signing-in") },
    { id: "set:agents", name: t("This page for an agent"), icon: <Bot aria-hidden="true" />, run: () => setOpen("agents") },
    { id: "set:help", name: t("Help"), icon: <CircleHelp aria-hidden="true" />, run: () => location.assign("/help/") },
    { id: "set:look", name: t("Appearance and language"), icon: <Contrast aria-hidden="true" />, run: () => setOpen("look") },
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
          {t("Find")}
          <Keys keys="mod+k" />
        </button>
        <nav aria-label={t("Areas")}>
          {areas.map((a) => (
            <AreaLink key={a.path} area={a} />
          ))}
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
      <main id="main" ref={main} tabIndex={-1}>
        {!live && (
          <p className="offline" role="status">
            <CloudOff aria-hidden="true" />
            {t("Not connected. What you see may be out of date. It is tried again by itself.")}
          </p>
        )}
        <Standing key={area.split("/")[1]}>
          <Suspense fallback={<Waiting />}>
            <Routes>
              {areas.map((a) => (
                <Route key={a.path} path={`/${a.path}/*`} element={<a.page />} />
              ))}
              <Route path="/at/*" element={<At />} />
              <Route path="/" element={<Navigate to={`/${start.path}`} replace />} />
              <Route
                path="*"
                element={
                  <div className="page">
                    <Notice title={t("Not here")}>
                      <p>{t("There is no page at this address. Use the menu, or find what you were looking for.")}</p>
                      <button type="button" className="button" onClick={() => setOpen("find")}>
                        {t("Find")}
                      </button>
                    </Notice>
                  </div>
                }
              />
            </Routes>
          </Suspense>
        </Standing>
      </main>
      <nav className="bar" aria-label={t("Areas")}>
        {areas.slice(0, TABS).map((a) => (
          <NavLink key={a.path} to={`/${a.path}`}>
            <a.icon aria-hidden="true" />
            <span>{a.short ?? a.name}</span>
            {a.badge && <a.badge />}
          </NavLink>
        ))}
        <button type="button" onClick={() => setOpen("find")}>
          <Search aria-hidden="true" />
          <span>{t("Find")}</span>
        </button>
        <button type="button" onClick={() => setOpen("more")}>
          <MenuIcon aria-hidden="true" />
          <span>{t("More")}</span>
        </button>
      </nav>
      <Dialog open={open === "more"} label={t("More")} onClose={close}>
        <div className="more">
          {areas.map((a) => (
            <NavLink key={a.path} className="option" to={`/${a.path}`} onClick={close}>
              <a.icon aria-hidden="true" />
              {a.name}
            </NavLink>
          ))}
          <hr />
          {settings.map((s) => (
            <button key={s.id} type="button" className="option" onClick={s.run}>
              {s.icon}
              {s.name}
            </button>
          ))}
        </div>
      </Dialog>
      <CommandMenu open={open === "find"} onClose={() => setOpen((o) => (o === "find" ? null : o))} />
      <Shortcuts open={open === "keys"} onClose={close} />
      <Appearance open={open === "look"} onClose={close} />
      <ForAgents open={open === "agents"} onClose={close} />
      <Arrivals />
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
  const inside = me.data !== undefined;
  useEffect(() => {
    if (inside) rememberOrg();
  }, [inside]);
  if (me.error?.refusal.code === "sign_in") return <NoWayIn refusal={me.error.refusal} />;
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
