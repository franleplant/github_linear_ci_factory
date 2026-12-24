import { CloudOff, TriangleAlert } from "lucide-react";
import { Component, type ReactNode } from "react";
import { isReplaced } from "../api/client";
import { t } from "../text";
import { Notice } from "../ui";

/** What the browsers say when the code of a page does not arrive: Chrome, Firefox, and Safari. */
const NOT_ARRIVED = /dynamically imported module|Importing a module script failed|Unable to preload/i;

type State = { failed: "" | "looking" | "defect" | "away" };

/**
 * Keeps a page that fails from taking the menu and everything else with it (QUAL-4). If its code does
 * not arrive because a newer release has taken the place of the one that is open, it opens that one.
 */
export class Standing extends Component<{ children: ReactNode }, State> {
  override state: State = { failed: "" };
  static getDerivedStateFromError(e: unknown): State {
    return { failed: e instanceof Error && NOT_ARRIVED.test(e.message) ? "looking" : "defect" };
  }
  override componentDidCatch(): void {
    // Nothing is lost by it, because the page that failed is gone already. Not twice in a row: once
    // the newer one is open, it is no longer another one.
    const look = async () => ((await isReplaced()) ? location.reload() : this.setState({ failed: "away" }));
    if (this.state.failed === "looking") void look();
  }
  override render(): ReactNode {
    const { failed } = this.state;
    if (failed === "") return this.props.children;
    if (failed === "looking") return null;
    const away = failed === "away";
    return (
      <div role="alert">
        <Notice title={away ? t("This page did not arrive") : t("This page stopped working")} icon={away ? CloudOff : TriangleAlert} state={away ? "offline" : "error"}>
          <p>{away ? t("The connection may have been gone for a moment. Nothing you saved is lost.") : t("This is a defect in Plumbline. Nothing you saved is lost, and the other pages still work.")}</p>
          <button type="button" className="button" onClick={() => location.reload()}>
            {t("Load it again")}
          </button>
        </Notice>
      </div>
    );
  }
}
