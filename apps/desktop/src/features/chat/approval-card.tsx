import { ShieldQuestionIcon } from "lucide-react";
import { useState } from "react";

import { sessions } from "@kira/ipc";
import type { PermissionDecision, PermissionRequest, SessionId, Subagent } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import { CodeBlock, CodeBlockContent, CodeBlockLine } from "@kira/ui/components/code-block";
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
} from "@kira/ui/components/collapsible";

import { useText } from "../preferences/store";
import { RequestOrigin } from "./request-origin";
import { useChat } from "./store";

/** The detail of an edit, with the lines it removes in red and those it adds in green. */
function DiffLines({ detail }: { detail: string }) {
  return detail.split("\n").map((line, index) => {
    const change = line.startsWith("-") ? "removed" : line.startsWith("+") ? "added" : null;
    return (
      // The detail of a request never changes, so the position of a line is its identity.
      <CodeBlockLine
        // oxlint-disable-next-line react/no-array-index-key
        key={index}
        variant={change ?? "default"}
        className={
          change === "removed"
            ? "text-destructive"
            : change === "added"
              ? "bg-success/10 text-success after:text-success"
              : undefined
        }
      >
        {change ? line.slice(1) : line}
      </CodeBlockLine>
    );
  });
}

/** What the agent wants to do and the three answers: allow it, allow the tool for the session, or deny. */
export function ApprovalCard({
  session,
  request,
  subagents,
}: {
  session: SessionId;
  request: PermissionRequest;
  subagents: Subagent[];
}) {
  const t = useText();
  const [answering, setAnswering] = useState(false);
  const answered = useChat((state) => state.answered);

  const answer = (decision: PermissionDecision) => {
    setAnswering(true);
    sessions.respondPermission(session, request.id, decision).then(
      () => {
        answered(session, request.id);
        return undefined;
      },
      (error: unknown) => {
        console.error(error);
        // Already answered or withdrawn: nothing is waiting for it anymore.
        answered(session, request.id);
      },
    );
  };

  return (
    <div className="flex flex-col gap-2 rounded-xl border bg-card p-3 text-card-foreground">
      <div className="flex items-center gap-2 font-medium">
        <ShieldQuestionIcon className="size-4 shrink-0 text-warning" />
        {t("chat.approval.question")}
      </div>
      {request.subagent && <RequestOrigin id={request.subagent} subagents={subagents} />}
      <p className="min-w-0 break-words">
        <span className="font-medium">{request.tool}</span>
        <span className="text-muted-foreground"> {request.summary}</span>
      </p>
      <Collapsible>
        <CollapsibleTrigger className="text-muted-foreground hover:text-foreground">
          {t("chat.approval.details")}
        </CollapsibleTrigger>
        <CollapsibleContent>
          <CodeBlock size="sm" className="mt-2">
            <CodeBlockContent wrap>
              {request.shows_diff ? <DiffLines detail={request.detail} /> : request.detail}
            </CodeBlockContent>
          </CodeBlock>
        </CollapsibleContent>
      </Collapsible>
      <div className="flex flex-wrap items-center gap-2">
        <Button size="sm" disabled={answering} onClick={() => answer("allow")}>
          {t("chat.approval.allow")}
        </Button>
        <Button
          size="sm"
          variant="secondary"
          disabled={answering}
          title={t("chat.approval.alwaysHint", { tool: request.tool })}
          onClick={() => answer("allowAlways")}
        >
          {t("chat.approval.always")}
        </Button>
        <Button size="sm" variant="ghost" disabled={answering} onClick={() => answer("deny")}>
          {t("chat.approval.deny")}
        </Button>
      </div>
    </div>
  );
}
