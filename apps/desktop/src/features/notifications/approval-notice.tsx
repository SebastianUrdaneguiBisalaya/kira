import { useCallback, useEffect, useState } from "react";

import { sessions } from "@kira/ipc";
import type {
  PermissionDecision,
  PermissionRequest,
  SessionId,
  SessionRecord,
  Subagent,
} from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import { CodeBlock, CodeBlockContent } from "@kira/ui/components/code-block";

import { RequestOrigin } from "../chat/request-origin";
import { useChat } from "../chat/store";
import { text, useText } from "../preferences/store";
import { dismissSession, isSessionShown, notice, sessionNotice } from "./toasts";

type Open = (id: SessionId) => void;

/** The most a toast shows of a request. What is longer cannot be read whole, so not approved. */
const MOST_CHARS = 400;
const MOST_LINES = 8;

/** How long the answers wait, so a click meant for what was there before approves nothing. */
const GUARD = 800;

const fits = ({ detail }: PermissionRequest) =>
  detail.length <= MOST_CHARS && detail.split("\n").length <= MOST_LINES;

/** What the agent wants to run, with the answers if it can be read whole here. */
function ApprovalRequest({
  session,
  request,
  subagents,
  others,
  open,
}: {
  session: SessionId;
  request: PermissionRequest;
  subagents: Subagent[];
  /** Requests waiting after this one. */
  others: number;
  open: Open;
}) {
  const t = useText();
  const [ready, setReady] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => setReady(true), GUARD);
    return () => clearTimeout(timer);
  }, []);
  const readable = fits(request);

  const answer = useCallback(
    async (decision: PermissionDecision) => {
      setReady(false);
      try {
        await sessions.respondPermission(session, request.id, decision);
      } catch (error) {
        // Already answered or withdrawn: nothing is waiting for it anymore.
        console.error(error);
      }
      useChat.getState().answered(session, request.id);
      await refreshApproval(session, open);
    },
    [session, request.id, open],
  );
  const send = (decision: PermissionDecision) => {
    answer(decision).catch((error: unknown) => console.error(error));
  };
  const show = () => {
    dismissSession(session);
    open(session);
  };

  return (
    <div className="flex flex-col gap-2 pt-1 text-xs">
      <p className="text-muted-foreground">
        {t("notification.waiting")}
        {others > 0 && ` · ${t("notifications.approval.others", { count: others })}`}
      </p>
      {request.subagent && <RequestOrigin id={request.subagent} subagents={subagents} />}
      <p className="line-clamp-2 break-words text-foreground">
        <span className="font-medium">{request.tool}</span> {request.summary}
      </p>
      {readable ? (
        <CodeBlock size="sm">
          <CodeBlockContent wrap>{request.detail}</CodeBlockContent>
        </CodeBlock>
      ) : (
        <p className="text-muted-foreground">{t("notifications.approval.long")}</p>
      )}
      <div className="flex flex-wrap gap-2">
        {readable && (
          <>
            <Button size="xs" disabled={!ready} onClick={() => send("allow")}>
              {t("chat.approval.allow")}
            </Button>
            <Button size="xs" variant="secondary" disabled={!ready} onClick={() => send("deny")}>
              {t("chat.approval.deny")}
            </Button>
          </>
        )}
        <Button size="xs" variant={readable ? "ghost" : "default"} onClick={show}>
          {t("notifications.openSession")}
        </Button>
      </div>
    </div>
  );
}

/** Says that the agent has questions. They are answered in the session, where they fit. */
export function showQuestions({ id, projectId, title }: SessionRecord, open: Open) {
  notice({
    id: sessionNotice(id),
    projectId,
    kind: "warning",
    title,
    description: text("notification.questions"),
    action: { label: text("notifications.openSession"), onClick: () => open(id) },
    stays: true,
  });
}

/**
 * Shows the oldest request of a session that waits, or that it has questions. Closes its toast if
 * nothing is left.
 */
export async function showApproval(session: SessionRecord, open: Open) {
  const { id, projectId, title } = session;
  const [request, ...others] = await sessions.pendingPermissions(id);
  if (!request) {
    if ((await sessions.pendingQuestions(id)).length > 0) {
      showQuestions(session, open);
    } else {
      dismissSession(id);
    }
    return;
  }
  const running = request.subagent ? await sessions.subagents(id) : [];
  notice({
    id: sessionNotice(id),
    projectId,
    kind: "warning",
    title,
    description: (
      // The key starts the wait again for each request.
      <ApprovalRequest
        key={request.id}
        session={id}
        request={request}
        subagents={running.map((item) => item.subagent)}
        others={others.length}
        open={open}
      />
    ),
    stays: true,
  });
}

/** Brings the toast of a session up to date, if there is one, after a request was settled. */
export async function refreshApproval(id: SessionId, open: Open) {
  if (!isSessionShown(id)) {
    return;
  }
  const session = await sessions.get(id);
  // Otherwise the toast already tells something else, or was closed.
  if (session.state === "waiting") {
    await showApproval(session, open);
  }
}
