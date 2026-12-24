import { TriangleAlert } from "lucide-react";
import { Link } from "react-router";
import { useStatus } from "../../api/client";
import { fromServer, t } from "../../text";

/** Says on the pages that need a part of the service that it does not work now, and what waits for it (ADM-12). */
export function Trouble(p: { area: string }) {
  const parts = useStatus().data?.parts ?? [];
  const here = parts.filter((x) => x.state !== "working" && (x.areas.length === 0 || x.areas.includes(p.area)));
  if (p.area === "status" || here.length === 0) return null;
  return (
    <div role="status">
      {here.map((x) => (
        <p key={x.name} className="offline">
          <TriangleAlert aria-hidden="true" />
          <span>
            {t("Not working now: {part}.", { part: fromServer(x.name) })} {fromServer(x.holds_up)} <Link to="/status">{t("Status")}</Link>
          </span>
        </p>
      ))}
    </div>
  );
}
