import { useEffect } from "react";

import { AppearanceControls } from "./appearance-controls";
import { usePreferences } from "./preferences";
import { useSessionFeed } from "./use-session-feed";

/** Placeholder shell until the interface is built. */
export function App() {
  useSessionFeed();
  const load = usePreferences((state) => state.load);
  useEffect(() => {
    load().catch((error: unknown) => console.error(error));
  }, [load]);

  return (
    <main className="flex h-screen flex-col items-center justify-center gap-6">
      <h1 className="font-heading text-3xl font-semibold">Kira</h1>
      <AppearanceControls />
    </main>
  );
}
