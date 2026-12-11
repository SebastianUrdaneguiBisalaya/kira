import type { SessionState } from "@kira/ipc";

const colors: Record<SessionState, string> = {
  working: "bg-primary animate-pulse",
  waiting: "bg-warning",
  done: "bg-success",
};

/** A small dot with the color of a session's state. Its meaning is also in the row's label. */
export function StateDot({ state }: { state: SessionState }) {
  return <span aria-hidden="true" className={`size-2 shrink-0 rounded-full ${colors[state]}`} />;
}
