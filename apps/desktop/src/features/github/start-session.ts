import { defaultChoice } from "#lib/models";
import { sessions } from "@kira/ipc";
import type { ProjectId, SessionId } from "@kira/ipc";

import { enabledProviders } from "../agents/store";
import { sendMessage } from "../chat/send";
import { useChat } from "../chat/store";
import { usePreferences } from "../preferences/store";
import { useSessions } from "../sessions/store";

/**
 * Starts a session on an open issue, in a new worktree, and sends the issue as its first message
 * so the agent starts working. `open` shows the session in the chat.
 *
 * # Errors
 *
 * Rejects if the issue is closed, the worktree cannot be created or the message cannot be sent.
 */
export async function startIssueSession(
  projectId: ProjectId,
  number: number,
  open: (id: SessionId) => void,
) {
  const choice = defaultChoice(usePreferences.getState().saved, await enabledProviders());
  const { session, firstMessage } = await sessions.startFromIssue({
    projectId,
    number,
    provider: choice?.provider ?? null,
    model: choice?.model ?? null,
    permissionMode: null,
  });
  useSessions.getState().touch();
  await useChat.getState().open(session.id);
  open(session.id);
  await sendMessage(session.id, firstMessage, [], null, open);
}
