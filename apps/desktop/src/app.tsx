import { useSessionFeed } from "./use-session-feed";

/** Placeholder shell until the interface is built. */
export function App() {
  useSessionFeed();

  return (
    <main className="flex h-screen items-center justify-center">
      <h1 className="font-heading text-3xl font-semibold">Kira</h1>
    </main>
  );
}
