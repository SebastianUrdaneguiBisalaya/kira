import { sessions } from "@kira/ipc";
import type { Effort, PermissionMode, ProjectId, SessionId, Workspace } from "@kira/ipc";

import type { ModelChoice } from "./model-menu";
import { useChat } from "./store";

/** What a new session needs, chosen in the message box before its first message. */
export interface NewSessionTarget {
  project: ProjectId;
  workspace: Workspace;
  choice: ModelChoice | null;
  mode: PermissionMode;
  effort: Effort | null;
}

const slug = (text: string) =>
  text
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 30);

/** The title of a session: the start of its first message. */
const titleOf = (text: string) => text.trim().split("\n")[0]?.slice(0, 60) || "…";

/**
 * Sends a message. Without an open session the first message creates one, in the project folder or
 * in a new worktree, and opens it with `open`.
 *
 * # Errors
 *
 * Rejects if the session cannot be created or the message cannot be sent.
 */
export async function sendMessage(
  session: SessionId | null,
  text: string,
  images: number[],
  target: NewSessionTarget | null,
  open: (id: SessionId) => void,
) {
  let id = session;
  if (!id) {
    if (!target) {
      return;
    }
    const base = slug(text) || "session";
    const record = await sessions.create({
      projectId: target.project,
      title: titleOf(text),
      provider: target.choice?.provider ?? null,
      model: target.choice?.model ?? null,
      permissionMode: target.mode,
      effort: target.effort,
      worktreeBranch:
        target.workspace === "newWorktree" ? `kira/${base}-${Date.now().toString(36)}` : null,
    });
    id = record.id;
    await useChat.getState().open(id);
    open(id);
  }
  const chat = useChat.getState();
  chat.addUser(id, text, images.length);
  chat.setState(id, "working");
  try {
    const messageId = await sessions.send(id, text, images);
    chat.attachMessage(id, messageId);
    // A point was saved before this message.
    await chat.loadPoints(id);
  } catch (error) {
    chat.setState(id, "done");
    throw error;
  }
}
