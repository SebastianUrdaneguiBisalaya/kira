import { defaultChoice } from "#lib/models";
import { github, sessions } from "@kira/ipc";
import type { ProjectId, SessionId } from "@kira/ipc";

import { enabledProviders } from "../agents/store";
import { sendMessage } from "../chat/send";
import { useChat } from "../chat/store";
import { itemsOf, messageOf } from "../panel/pull-request/feedback";
import { text, usePreferences } from "../preferences/store";
import { useSessions } from "../sessions/store";

/**
 * Asks the agent to fix the failed checks of an open pull request, with their logs, in the session
 * that works on its branch or in a new one. `open` shows the session in the chat.
 *
 * # Errors
 *
 * Rejects if no check fails anymore, the branch cannot be worked on or the message cannot be sent.
 */
export async function fixChecks(
  projectId: ProjectId,
  dir: string,
  number: number,
  open: (id: SessionId) => void,
) {
  const feedback = await github.feedback({ kind: "folder", path: dir }, number);
  const failures = itemsOf(feedback).filter((item) => item.group === "failures");
  if (failures.length === 0) {
    throw new Error(text("github.fix.none"));
  }
  const choice = defaultChoice(usePreferences.getState().saved, await enabledProviders());
  const session = await sessions.forPullRequest({
    projectId,
    number,
    provider: choice?.provider ?? null,
    model: choice?.model ?? null,
  });
  useSessions.getState().touch();
  await useChat.getState().open(session.id);
  open(session.id);
  await sendMessage(session.id, messageOf(number, failures), [], null, open);
}
