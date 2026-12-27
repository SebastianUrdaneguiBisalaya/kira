import {
  BanIcon,
  CheckIcon,
  ChevronRightIcon,
  GitBranchIcon,
  LoaderCircleIcon,
  SquareIcon,
  UnplugIcon,
  XIcon,
} from "lucide-react";
import { memo, useEffect, useState } from "react";

import { Markdown } from "#components/markdown";
import { sessions } from "@kira/ipc";
import type { SessionId, TaskState, TaskSummary } from "@kira/ipc";
import { Badge } from "@kira/ui/components/badge";
import { Button } from "@kira/ui/components/button";
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
} from "@kira/ui/components/collapsible";

import { useText } from "../preferences/store";
import { AgentName, useAgentName } from "./agent-name";

/** How often what an agent writes is read again while the user looks at it, in milliseconds. */
const REFRESH = 1000;

const ICONS = {
  working: LoaderCircleIcon,
  done: CheckIcon,
  failed: XIcon,
  cancelled: BanIcon,
  interrupted: UnplugIcon,
} satisfies Record<TaskState, typeof CheckIcon>;

/** What the agent wrote. It is read only when shown, since it can be long. */
function TaskText({ session, task }: { session: SessionId; task: TaskSummary }) {
  const t = useText();
  /** `undefined` until it is read. */
  const [text, setText] = useState<string | null>();
  const [failed, setFailed] = useState(false);
  const { id, state } = task;
  const working = state === "working";

  useEffect(() => {
    let cancelled = false;
    const read = () => {
      sessions.taskText(session, id).then(
        (found) => {
          if (!cancelled) {
            setText(found);
            setFailed(false);
          }
          return undefined;
        },
        (error: unknown) => {
          console.error(error);
          if (!cancelled) {
            setFailed(true);
          }
        },
      );
    };
    read();
    const timer = working ? setInterval(read, REFRESH) : undefined;
    return () => {
      cancelled = true;
      clearInterval(timer);
    };
  }, [session, id, working]);

  if (failed) {
    return <p className="text-destructive">{t("chat.task.unreadable")}</p>;
  }
  if (text === undefined) {
    return null;
  }
  return text === null ? (
    <p className="text-muted-foreground">
      {working ? t("chat.task.nothingYet") : t("chat.task.nothing")}
    </p>
  ) : (
    <div className="max-h-96 [scrollbar-gutter:stable] overflow-auto">
      <Markdown text={text} />
    </div>
  );
}

/** A task that the agent of the session gave to another one, with a button that stops only it. */
export const TaskCard = memo(function TaskCard({
  session,
  task,
}: {
  session: SessionId;
  task: TaskSummary;
}) {
  const t = useText();
  const name = useAgentName(task.agent);
  const Icon = ICONS[task.state];
  const working = task.state === "working";
  const stop = t("chat.task.stop", { name, title: task.title });
  return (
    <section
      aria-label={`${name}: ${task.title}`}
      className="flex min-w-0 flex-col gap-2 rounded-xl border border-border/60 p-3 text-sm"
    >
      <header className="flex items-center gap-1.5">
        <span className="flex shrink-0 items-center gap-1.5 text-xs font-medium text-muted-foreground">
          <AgentName agent={task.agent} />
        </span>
        <span className="min-w-0 flex-1 truncate" title={task.title}>
          {task.title}
        </span>
        <Badge variant={task.state === "failed" ? "destructive" : "outline"}>
          <Icon className={working ? "animate-spin motion-reduce:animate-none" : undefined} />
          {t(`chat.task.${task.state}`)}
        </Badge>
        {working && (
          <Button
            variant="ghost"
            size="icon-xs"
            aria-label={stop}
            title={stop}
            onClick={() => {
              sessions.stopTask(session, task.id).catch((error: unknown) => console.error(error));
            }}
          >
            <SquareIcon />
          </Button>
        )}
      </header>
      {task.error !== null && (
        <p role="alert" className="wrap-break-word text-destructive">
          {task.error}
        </p>
      )}
      {task.branch !== null && (
        <p
          className="flex min-w-0 items-center gap-1.5 text-xs text-muted-foreground"
          title={t("chat.task.branch")}
        >
          <GitBranchIcon className="size-3.5 shrink-0" />
          <span className="truncate">{task.branch}</span>
        </p>
      )}
      <Collapsible>
        <CollapsibleTrigger className="group flex items-center gap-1 text-xs text-muted-foreground hover:text-foreground">
          <ChevronRightIcon className="size-3.5 transition-transform group-aria-expanded:rotate-90" />
          {t("chat.task.text")}
        </CollapsibleTrigger>
        <CollapsibleContent className="pt-2">
          <TaskText session={session} task={task} />
        </CollapsibleContent>
      </Collapsible>
    </section>
  );
});
