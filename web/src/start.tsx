import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { StrictMode } from "react";
import { I18nProvider } from "react-aria-components";
import { createRoot } from "react-dom/client";
import { BrowserRouter } from "react-router";
import { lastOrg, onHelp, org } from "./api/client";
import { Help } from "./help/Help";
import { Shell } from "./shell/Shell";
import { language } from "./text";
import "./ui/tokens.css";
import "./ui/parts.css";

export function start(): void {
  const help = onHelp();
  if (location.pathname === "/" && lastOrg() !== "") history.replaceState(null, "", `/${encodeURIComponent(lastOrg())}/`);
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
