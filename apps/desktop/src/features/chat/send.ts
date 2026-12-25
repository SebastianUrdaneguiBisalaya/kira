import type { GuestChoice, ModelChoice } from "#lib/models";
import { sessions } from "@kira/ipc";
import type { Effort, PermissionMode, ProjectId, SessionId, Workspace } from "@kira/ipc";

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
 * Sends a message. While the agent works it waits until the agent reads it. Without an open session the first message creates one, in the project folder or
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
  const { key, waits } = chat.addUser(id, text, images.length);
  if (!waits) {
    chat.setState(id, "working");
  }
  try {
    chat.attachMessage(id, key, await sessions.send(id, text, images));
  } catch (error) {
    if (waits) {
      // The turn in progress goes on without it.
      chat.dropQueued(id, key);
    } else {
      chat.setState(id, "done");
    }
    throw error;
  }
}

/**
 * Asks a guest agent to answer a message of an open session, next to the session's own agent.
 *
 * # Errors
 *
 * Rejects if the message cannot be sent.
 */
export async function askGuest(id: SessionId, guest: GuestChoice, text: string, images: number[]) {
  const chat = useChat.getState();
  const { provider, model, effort } = guest;
  const key = chat.addQuestion(id, provider, text, images.length);
  try {
    chat.attachMessage(
      id,
      key,
      await sessions.askGuest(id, provider, { model, effort }, text, images),
    );
  } catch (error) {
    chat.dropQuestion(id, key);
    throw error;
  }
}

/**
 * Stops the agent. Resolves to the text of the messages it had not read, for the user to keep.
 *
 * # Errors
 *
 * Rejects if the agent cannot be stopped.
 */
export async function stopSession(id: SessionId) {
  return useChat.getState().withdraw(id, await sessions.stop(id));
}
