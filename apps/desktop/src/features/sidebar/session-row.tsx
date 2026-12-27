import { GitBranchIcon, PencilIcon, Trash2Icon } from "lucide-react";

import { ProviderIcon } from "#components/provider-icon";
import type { Project, SessionId, SessionRecord } from "@kira/ipc";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuTrigger,
} from "@kira/ui/components/context-menu";

import { useText } from "../preferences/store";
import { ProjectIcon } from "../projects/project-icon";
import { useSessionActions } from "../sessions/actions";
import { ago } from "./ago";

const lastSegment = (path: string) =>
  path
    .replace(/[\\/]+$/, "")
    .split(/[\\/]/)
    .at(-1) ?? path;

/** The branch a session started on; older ones have none, so a worktree shows its folder. */
const placeOf = (session: SessionRecord, project: Project | undefined) =>
  session.branch ?? (session.workingDir === project?.path ? null : lastSegment(session.workingDir));

/** One session: its project, title and branch, how long ago it changed and the agent that runs it. */
export function SessionRow({
  session,
  project,
  agent,
  selected,
  now,
  onOpen,
}: {
  session: SessionRecord;
  project: Project | undefined;
  /** The name of its agent. */
  agent: string;
  selected: boolean;
  now: number;
  onOpen: (id: SessionId) => void;
}) {
  const t = useText();
  const rename = useSessionActions((state) => state.rename);
  const remove = useSessionActions((state) => state.remove);
  const place = placeOf(session, project);
  const time = ago(session.updatedAt, now);
  return (
    <ContextMenu>
      <ContextMenuTrigger
        render={
          // The label is the trigger's children, which the rule cannot see through `render`.
          // oxlint-disable-next-line jsx-a11y/control-has-associated-label
          <button
            type="button"
            aria-current={selected}
            onClick={() => onOpen(session.id)}
            className={`flex h-full w-full flex-col justify-center gap-0.5 rounded-md px-2 text-left outline-none hover:bg-muted focus-visible:ring-[3px] focus-visible:ring-ring/50 ${selected ? "bg-muted" : ""}`}
          />
        }
      >
        <span className="flex w-full items-center gap-1.5 text-2xs text-muted-foreground">
          {project && <ProjectIcon project={project} />}
          <span className="truncate">{project?.name}</span>
          <span className="ml-auto shrink-0">{t(time.key, { count: time.count })}</span>
        </span>
        <span
          className={`max-w-full truncate text-sm ${session.state === "working" ? "shimmer motion-reduce:shimmer-none" : ""}`}
        >
          {session.title}
        </span>
        <span className="flex w-full items-center gap-1 text-2xs text-muted-foreground">
          {place && (
            <>
              <GitBranchIcon className="size-3 shrink-0" />
              <span className="truncate">{place}</span>
            </>
          )}
          <span className="ml-auto shrink-0 pl-1">
            <ProviderIcon provider={session.provider} className="size-3.5" />
            <span className="sr-only">{agent}</span>
          </span>
        </span>
      </ContextMenuTrigger>
      <ContextMenuContent>
        <ContextMenuItem onClick={() => rename(session)}>
          <PencilIcon />
          {t("session.menu.rename")}
        </ContextMenuItem>
        <ContextMenuItem variant="destructive" onClick={() => remove(session)}>
          <Trash2Icon />
          {t("session.menu.delete")}
        </ContextMenuItem>
      </ContextMenuContent>
    </ContextMenu>
  );
}
