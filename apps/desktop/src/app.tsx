import { useEffect } from "react";

import { OnboardingPage } from "./features/onboarding/onboarding-page";
import { AppearanceControls } from "./features/preferences/appearance-controls";
import { usePreferences } from "./features/preferences/store";
import { useSessionFeed } from "./features/sessions/use-session-feed";

/** Onboarding until it is completed, then a placeholder shell until the interface is built. */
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
  return (
    <main className="flex h-screen flex-col items-center justify-center gap-6">
      <h1 className="font-heading text-3xl font-semibold">Kira</h1>
      <AppearanceControls />
    </main>
  );
}
