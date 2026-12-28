import { useEffect, useRef, useState } from "react";
import { useParams } from "react-router";
import { useAct, useRead } from "../api/client";
import { t } from "../text";
import { Notice, RefusalText } from "../ui";
import { useAgain } from "./Account";

/**
 * The page an invitation leads to: `/join/acme/k3f9`, or `/join/acme#secret` for a link that anyone can use.
 * `now` joins without another press, for whoever came in for that. Someone who was signed in is asked.
 */
export function Join(p: { now: boolean }) {
  const { org = "", invitation } = useParams();
  // After the #, so that it is in no server's records on the way.
  const [secret] = useState(() => location.hash.slice(1));
  const join = useAct("account.join");
  const all = useRead("account.organizations", {});
  const asked = useRef(false);
  const waiting = all.data?.waiting.find((w) => w.org === org);
  const inside = all.data?.organizations.some((o) => o.org === org);
  const working = join.isPending || (join.isSuccess && !waiting?.refused);
  const ask = () => {
    // It joins by itself already, and a second press would only be refused.
    if (working) return;
    asked.current = true;
    join.mutate(invitation ? { org, invitation } : { org, secret });
  };
  useEffect(() => {
    if (p.now && all.data && !inside && !asked.current) ask();
  }, [p.now, all.data, inside]);
  useAgain(600, join.isSuccess && !inside && !waiting?.refused);
  useEffect(() => {
    if (asked.current && inside) location.assign(`/${encodeURIComponent(org)}/`);
  }, [inside, org]);
  const refused = asked.current && join.isSuccess ? waiting?.refused : undefined;
  return (
    <div className="page">
      <Notice alone title={t("You are invited to {name}", { name: org })}>
        <p>{inside && !join.isSuccess ? t("You are already in this organization.") : t("You join with your account, and other members see your name.")}</p>
        {refused && (
          <p className="refusal" role="alert">
            {refused}
          </p>
        )}
        <RefusalText error={join.error} />
        {inside && !join.isSuccess ? (
          <a className="button primary" href={`/${encodeURIComponent(org)}/`}>
            {t("Open it")}
          </a>
        ) : (
          <button
            type="button"
            className="button primary"
            aria-busy={working}
            onClick={ask}
          >
            {t("Join {name}", { name: org })}
          </button>
        )}
      </Notice>
    </div>
  );
}
