import { TriangleAlert } from "lucide-react";
import { Component, type ReactNode } from "react";
import { t } from "../text";
import { Notice } from "../ui";

/** Keeps a page that fails from taking the menu and everything else with it (QUAL-4). */
export class Standing extends Component<{ children: ReactNode }, { failed: boolean }> {
  override state = { failed: false };
  static getDerivedStateFromError(): { failed: boolean } {
    return { failed: true };
  }
  override render(): ReactNode {
    if (!this.state.failed) return this.props.children;
    return (
      <div role="alert">
        <Notice title={t("This page stopped working")} icon={TriangleAlert} state="error">
          <p>{t("This is a defect in Plumbline. Nothing you saved is lost, and the other pages still work.")}</p>
          <button type="button" className="button" onClick={() => this.setState({ failed: false })}>
            {t("Try again")}
          </button>
        </Notice>
      </div>
    );
  }
}
