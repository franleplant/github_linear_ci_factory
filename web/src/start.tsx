import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { StrictMode } from "react";
import { I18nProvider } from "react-aria-components";
import { createRoot } from "react-dom/client";
import { BrowserRouter } from "react-router";
import { lastOrg, onHelp, org } from "./api/client";
import { areas, start as first } from "./areas";
import { Help } from "./help/Help";
import { Shell } from "./shell/Shell";
import { language } from "./text";
import "./ui/tokens.css";
import "./ui/parts.css";

/** The area that an address of this app leads to. */
const areaAt = (path: string) => areas.find((a) => a.path === path.split("/")[2]);
/** Someone is about to follow a link, so what it leads to is fetched already. */
function soon(e: Event): void {
  const link = e.target instanceof Element && e.target.closest("a");
  if (link && link.origin === location.origin) areaAt(link.pathname)?.page.ready();
}

export function start(): void {
  const help = onHelp();
  if (location.pathname === "/" && lastOrg() !== "") history.replaceState(null, "", `/${encodeURIComponent(lastOrg())}/`);
  if (!help && org() !== "") (areaAt(location.pathname) ?? first).page.ready();
  for (const about of ["pointerover", "focusin", "touchstart"]) document.addEventListener(about, soon, { passive: true });
  const root = document.getElementById("root");
  if (!root) return;
  createRoot(root).render(
    <StrictMode>
      <QueryClientProvider client={new QueryClient()}>
        <I18nProvider locale={language() === "ar-XB" ? "ar" : language()}>
          <BrowserRouter basename={help ? "/help" : `/${encodeURIComponent(org())}`}>{help ? <Help /> : <Shell />}</BrowserRouter>
        </I18nProvider>
      </QueryClientProvider>
    </StrictMode>,
  );
}
