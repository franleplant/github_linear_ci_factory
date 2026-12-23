// What is about a person and in no organization: `/account` and `/join`.
import { LogOut } from "lucide-react";
import { Navigate, Route, Routes } from "react-router";
import { signOut, useRead } from "../api/client";
import { Confirm } from "../shell/Confirm";
import { PlumbMark } from "../shell/Mark";
import { t } from "../text";
import { Loaded } from "../ui";
import { Toasts } from "../ui/toast";
import { Devices, Organizations, SigningIn, You } from "./Account";
import { Enter } from "./Enter";
import { Join } from "./Join";
import "./account.css";

export function Personal() {
  const me = useRead("account.me", {});
  const joining = location.pathname.startsWith("/join/");
  const code = me.error?.refusal.code;
  if (code === "sign_in" || code === "forbidden")
    return (
      <Enter
        {...(joining ? { title: t("You are invited"), about: t("Sign in or create an account to join.") } : {})}
        {...(code === "forbidden" ? { about: me.error?.message ?? "" } : {})}
        onDone={() => void me.refetch()}
      />
    );
  return (
    <div className="personal">
      <header>
        <a href="/account">
          <PlumbMark swinging={false} />
          <strong>{t("Plumbline")}</strong>
        </a>
        <button type="button" className="button quiet" onClick={() => void signOut().then(() => location.assign("/account"))}>
          <LogOut aria-hidden="true" />
          {t("Sign out")}
        </button>
      </header>
      <main id="main" tabIndex={-1}>
        <Loaded read={me}>
          {(account) => (
            <Routes>
              <Route path="/account" element={<Organizations account={account} />} />
              <Route path="/account/you" element={<You account={account} />} />
              <Route path="/account/signing-in" element={<SigningIn account={account} />} />
              <Route path="/account/devices" element={<Devices account={account} />} />
              <Route path="/account/confirm/:op" element={<Confirm />} />
              <Route path="/join/:org/:invitation?" element={<Join />} />
              <Route path="*" element={<Navigate to="/account" replace />} />
            </Routes>
          )}
        </Loaded>
      </main>
      <Toasts />
    </div>
  );
}
