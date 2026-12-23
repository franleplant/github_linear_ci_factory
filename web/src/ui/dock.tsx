import { NavLink } from "react-router";
import { plural, t } from "../text";

/** One of the main screens. `count` is how many things there wait for the person. */
export type Place = { to: string; name: string; count?: number | undefined };

/**
 * The main screens, one tap away on every screen, with Ask in their middle. The film moves to
 * where the person is.
 */
export function Dock(p: { places: Place[]; asking: boolean; onAsk: () => void }) {
  const half = Math.ceil(p.places.length / 2);
  const link = (x: Place) => (
    <NavLink key={x.to} to={x.to}>
      {x.name}
      {x.count ? (
        <>
          <span className="count" aria-hidden="true">
            {x.count > 99 ? "99+" : x.count}
          </span>
          <span className="unseen">{plural(x.count, { one: "{n} thing needs you", other: "{n} things need you" })}</span>
        </>
      ) : null}
    </NavLink>
  );
  return (
    <nav className="dock" aria-label={t("Main screens")}>
      {p.places.slice(0, half).map(link)}
      <button type="button" className="ask" aria-haspopup="dialog" aria-expanded={p.asking} onClick={p.onAsk}>
        <span>{t("Ask")}</span>
      </button>
      {p.places.slice(half).map(link)}
    </nav>
  );
}
