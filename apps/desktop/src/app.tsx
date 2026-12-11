import { useEffect } from "react";

import { confirmQuit, dialogs, sessions } from "@kira/ipc";

/** Asks before quitting would interrupt an agent. */
function useQuitConfirmation() {
  useEffect(() => {
    sessions
      .watch(async (message) => {
        if (message.type !== "quitRequested") {
          return;
        }
        // Translated once packages/i18n exists.
        const question = `Sessions still working: ${message.activeSessions}. Quit anyway?`;
        if (await dialogs.confirm(question, "Quit Kira")) {
          await confirmQuit();
        }
      })
      .catch((error: unknown) => console.error(error));
  }, []);
}

/** Placeholder shell until the interface is built. */
export function App() {
  useQuitConfirmation();

  return (
    <main className="flex h-screen items-center justify-center">
      <h1 className="font-heading text-3xl font-semibold">Kira</h1>
    </main>
  );
}
