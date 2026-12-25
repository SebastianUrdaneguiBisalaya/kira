import { useEffect } from "react";

import { Toaster } from "@kira/ui/components/sonner";

import { usePreferences, useText } from "../preferences/store";
import { useSelectedSession } from "../sessions/navigation";
import { dismissSession, VISIBLE } from "./toasts";

/** Below the menu bar. */
const offset = { top: 48, right: 12 };

/** Where the toasts are shown. Opening a session closes its own. Mount it once. */
export function AppToaster() {
  const t = useText();
  const theme = usePreferences((state) => state.theme);
  const selected = useSelectedSession();
  useEffect(() => {
    if (selected) {
      dismissSession(selected);
    }
  }, [selected]);
  return (
    <Toaster
      theme={theme}
      position="top-right"
      offset={offset}
      visibleToasts={VISIBLE}
      expand
      closeButton
      className="toaster group font-sans!"
      containerAriaLabel={t("notifications.label")}
      toastOptions={{ closeButtonAriaLabel: t("notifications.close") }}
    />
  );
}
