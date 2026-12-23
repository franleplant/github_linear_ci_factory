import { t } from "../text";
import { useNames } from "./who";

const ways: Record<string, string> = {
  mcp: t("over MCP"),
  api: t("through the API"),
  cli: t("from a terminal"),
  git: t("with Git"),
  run: t("in a run"),
};

/** How something was done if it was not on screen, and who asked an agent for it (MCP-5). */
export function Through(p: { route: string; askedBy?: string | null | undefined; suggested?: boolean | undefined }) {
  const name = useNames();
  const way = ways[p.route];
  if (!way && !p.askedBy && !p.suggested) return null;
  return (
    <span className="muted small">
      {way} {p.askedBy && t("for {name}", { name: name(p.askedBy) })} {p.suggested && t("as a model suggested")}
    </span>
  );
}
