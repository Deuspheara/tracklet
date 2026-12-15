/** Contains a part of the screen whose code could not be fetched: the rest keeps working. */
import { Component, type ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { t } from "@/i18n";

export class LoadBoundary extends Component<
  { children: ReactNode; onRetry: () => void; className?: string },
  { failed: boolean }
> {
  override state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  override render() {
    if (!this.state.failed) return this.props.children;
    return (
      <div
        role="alert"
        className={`flex items-center gap-3 p-3 text-fg-tertiary ${this.props.className ?? ""}`}
      >
        <span>{t("chrome.partNotLoaded")}</span>
        <Button
          size="sm"
          variant="outline"
          onClick={() => {
            this.props.onRetry();
            this.setState({ failed: false });
          }}
        >
          {t("common.retry")}
        </Button>
      </div>
    );
  }
}
