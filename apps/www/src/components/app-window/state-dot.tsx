const colors = { working: "bg-primary animate-pulse", done: "bg-success" };

/** The app's dot for the state of the open session. */
export function StateDot({ state }: { state: keyof typeof colors }) {
  return <span aria-hidden="true" className={`size-2 shrink-0 rounded-full ${colors[state]}`} />;
}
