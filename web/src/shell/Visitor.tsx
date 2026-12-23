// What someone sees who is not in the organization: what is public in it, in a plain frame (ACC-13).
import { CircleHelp, Contrast, LogOut, UserRound } from "lucide-react";
import { useQuery } from "@tanstack/react-query";
import { type ReactNode, Suspense, useState } from "react";
import { NavLink, Route, Routes, useLocation } from "react-router";
import { Enter } from "../account/Enter";
import { NoWayIn } from "../account/NoWayIn";
import { type Refusal, call, org, signOut, useLive, useRead } from "../api/client";
import type { Member } from "../api/ops.gen";
import { areas } from "../areas";
import { t } from "../text";
import { Menu, Notice } from "../ui";
import { Waiting } from "../ui/states";
import { Areas, At } from "../ui/things";
import { Toasts } from "../ui/toast";
import { PlumbMark } from "./Mark";
import { Standing } from "./Standing";
import { Appearance } from "./dialogs";

/** The areas with something that can be public. */
const open = areas.filter((a) => ["code", "pulls"].includes(a.path));

/** Whether there is anything at this address for someone who is not in the organization. */
function useOpen(pathname: string): { pending: boolean; open: boolean } {
  const [area = "", what = ""] = pathname.split("/").slice(1);
  const one = decodeURIComponent(what);
  const pull = /^\d+$/.test(one) ? Number(one) : undefined;
  // The first page says whether there are any, and only that counts here.
  const all = useRead("code.repositories", {}, area === "code" || area === "pulls");
  const repo = useRead("code.repository", { repo: one }, area === "code" && one !== "" && !one.startsWith("~"));
  const change = useRead("pulls.get", { pull: pull ?? 0 }, area === "pulls" && pull !== undefined);
  const asked = area === "code" && one !== "" && !one.startsWith("~") ? repo : area === "pulls" && pull !== undefined ? change : all;
  const some = (all.data?.items.length ?? 0) > 0;
  // What was refused once is asked again by the page itself, and is not new then.
  return { pending: !asked.isFetched && asked.isEnabled, open: asked === all ? some : asked.isSuccess };
}

/** `me` is there once they took part in something. `refusal` says why they are not in. */
export function Visitor(p: { me?: Member; refusal?: Refusal }) {
  const { pathname } = useLocation();
  const live = useLive();
  const [entering, setEntering] = useState(false);
  const [look, setLook] = useState(false);
  const account = useQuery({ queryKey: ["who is signed in"], queryFn: () => call("account.me", {}), retry: false });
  const found = useOpen(pathname);
  if (found.pending || !account.isFetched) return null;
  const name = p.me?.name ?? account.data?.name;
  if (!found.open) return <NoWayIn refusal={p.refusal ?? { code: "sign_in", message: "" }} />;
  if (entering) return <Enter onDone={() => location.reload()} />;
  const again = () => void signOut().then(() => location.reload());
  let who: ReactNode = (
    <button type="button" className="button primary" onClick={() => setEntering(true)}>
      {t("Sign in or create an account")}
    </button>
  );
  if (name)
    who = (
      <Menu
        label={t("You and settings")}
        className="button quiet"
        button={<bdi>{name}</bdi>}
        choices={[
          { name: t("Your account"), icon: <UserRound aria-hidden="true" />, run: () => location.assign("/account") },
          { name: t("Help"), icon: <CircleHelp aria-hidden="true" />, run: () => location.assign("/help/") },
          { name: t("Appearance and language"), icon: <Contrast aria-hidden="true" />, run: () => setLook(true) },
          { name: t("Sign out"), icon: <LogOut aria-hidden="true" />, run: again },
        ]}
      />
    );
  return (
    <Areas.Provider value={areas}>
      <div className="visiting">
        <a className="skip button" href="#main">
          {t("Skip to the content")}
        </a>
        <header>
          <PlumbMark swinging={!live} />
          <strong dir="auto">{org()}</strong>
          <nav aria-label={t("Main screens")}>
            {open.map((a) => (
              <NavLink key={a.path} to={`/${a.path}`}>
                {a.name}
              </NavLink>
            ))}
          </nav>
          {who}
        </header>
        <main id="main" tabIndex={-1}>
          <Standing key={pathname.split("/")[1]}>
            <Suspense fallback={<Waiting />}>
              <Routes>
                {open.map((a) => (
                  <Route key={a.path} path={`/${a.path}/*`} element={<a.page />} />
                ))}
                <Route path="/at/*" element={<At />} />
                <Route path="*" element={<Notice title={t("Not here")} />} />
              </Routes>
            </Suspense>
          </Standing>
        </main>
        <Appearance open={look} onClose={() => setLook(false)} />
        <Toasts />
      </div>
    </Areas.Provider>
  );
}
