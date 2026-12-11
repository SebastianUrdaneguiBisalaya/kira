import { Outlet } from "@tanstack/react-router";
import { useEffect } from "react";

import { OnboardingPage } from "./features/onboarding/onboarding-page";
import { usePreferences } from "./features/preferences/store";
import { useSessionFeed } from "./features/sessions/use-session-feed";

/** The root route: onboarding until it is completed, then the current route. */
export function App() {
  useSessionFeed();
  const load = usePreferences((state) => state.load);
  const saved = usePreferences((state) => state.saved);
  useEffect(() => {
    load().catch((error: unknown) => console.error(error));
  }, [load]);

  // Nothing until the settings are read, so onboarding does not flash.
  if (!saved) {
    return null;
  }
  if (!saved.onboarded) {
    return <OnboardingPage />;
  }
  return <Outlet />;
}
