import type { SessionState } from "./sample-data";

const colors: Record<SessionState, string> = {
  working: "bg-primary animate-pulse",
  waiting: "bg-warning",
  done: "bg-success",
};

/** The app's dot for a session's state. */
export function StateDot({ state }: { state: SessionState }) {
  return <span aria-hidden="true" className={`size-2 shrink-0 rounded-full ${colors[state]}`} />;
}
