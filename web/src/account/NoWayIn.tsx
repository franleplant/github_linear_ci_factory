import { type Refusal, call, org, signOut } from "../api/client";
import { useQuery } from "@tanstack/react-query";
import { t } from "../text";
import { Notice } from "../ui";
import { isAnyKept } from "../ui/kept";
import { Enter, providerIn } from "./Enter";
import "./account.css";

/** Shown in place of an organization to whoever is not signed in to it. */
export function NoWayIn(p: { refusal: Refusal }) {
  // Someone can be signed in, and not belong here.
  const account = useQuery({ queryKey: ["who is signed in"], queryFn: () => call("account.me", {}), retry: false });
  if (account.isPending) return null;
  const provider = providerIn(p.refusal);
  if (account.data && !provider)
    return (
      <main className="gate">
        <Notice alone title={t("You are not in this organization")} state="no-access">
          <p>{t("You are signed in as {person}, who is not a member of {name}. Ask someone there to invite you, or use another account.", { person: account.data.name, name: org() })}</p>
          <a className="button primary" href="/account">
            {t("Your organizations")}
          </a>
          <button type="button" className="button" onClick={() => void signOut().then(() => location.reload())}>
            {t("Sign out")}
          </button>
        </Notice>
      </main>
    );
  return <Enter {...(isAnyKept() ? { about: t("Your session ended. What you were writing is kept, and is there when you open it again.") } : {})} provider={provider} onDone={() => location.reload()} />;
}
