import { defaultChoice } from "#lib/models";
import { sessions } from "@kira/ipc";
import type { ProjectId, SessionId, Workspace } from "@kira/ipc";

import { enabledProviders } from "../agents/store";
import { sendMessage } from "../chat/send";
import { useChat } from "../chat/store";
import { usePreferences } from "../preferences/store";
import { useSessions } from "../sessions/store";

/**
 * Starts a session on an open issue and asks the agent to resolve it: `prompt` followed by the
 * issue is its first message. Without a `workspace` it works in the project folder, or in a new
 * worktree if another session is active there. `open` shows the session in the chat.
 *
 * # Errors
 *
 * Rejects if the issue is closed, the worktree cannot be created or the message cannot be sent.
 */
export async function startIssueSession(
  projectId: ProjectId,
  number: number,
  workspace: Workspace | null,
  prompt: string,
  open: (id: SessionId) => void,
) {
  const choice = defaultChoice(usePreferences.getState().saved, await enabledProviders());
  const { session, firstMessage } = await sessions.startFromIssue({
    projectId,
    number,
    workspace,
    provider: choice?.provider ?? null,
    model: choice?.model ?? null,
    permissionMode: null,
  });
  useSessions.getState().touch();
  await useChat.getState().open(session.id);
  open(session.id);
  await sendMessage(session.id, `${prompt}\n\n${firstMessage}`, [], null, open);
}
