import { CornerDownRightIcon } from "lucide-react";

import { ProviderIcon } from "#components/provider-icon";
import type { SessionId, WorkingTask } from "@kira/ipc";

/** A task another agent is doing for the session above. It opens that session, which shows it. */
export function TaskRow({
  task,
  agent,
  onOpen,
}: {
  task: WorkingTask;
  /** The name of the agent that does it. */
  agent: string;
  onOpen: (id: SessionId) => void;
}) {
  return (
    <button
      type="button"
      onClick={() => onOpen(task.sessionId)}
      className="flex h-full w-full items-center gap-1.5 rounded-md pr-2 pl-4 text-left text-xs text-muted-foreground outline-none hover:bg-muted focus-visible:ring-[3px] focus-visible:ring-ring/50"
    >
      <CornerDownRightIcon className="size-3 shrink-0" />
      <span className="shimmer truncate motion-reduce:shimmer-none">{task.title}</span>
      <span className="ml-auto shrink-0">
        <ProviderIcon provider={task.agent} className="size-3.5" />
        <span className="sr-only">{agent}</span>
      </span>
    </button>
  );
}
