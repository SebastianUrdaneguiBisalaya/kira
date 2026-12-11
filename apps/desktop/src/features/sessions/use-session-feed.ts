import { useEffect } from "react";

import { confirmQuit, dialogs, notifications, sessions, settings } from "@kira/ipc";
import type { Feed, SessionId, SessionState } from "@kira/ipc";

import { text } from "../preferences/store";
import { useSessions } from "./store";

/** Tells the user, who is looking elsewhere, that a session needs them. */
async function notify(id: SessionId, state: SessionState) {
  if (state === "working" || document.hasFocus() || !(await settings.get()).notifications) {
    return;
  }
  const { title } = await sessions.get(id);
  notifications.show(
    title,
    text(state === "waiting" ? "notification.waiting" : "notification.finished"),
  );
}

/** Asks before quitting would interrupt an agent. */
async function confirmInterrupting(activeSessions: number) {
  const question = text("quit.question", { count: activeSessions });
  if (await dialogs.confirm(question, text("quit.title"))) {
    await confirmQuit();
  }
}

async function handle(message: Feed) {
  if (message.type === "quitRequested") {
    await confirmInterrupting(message.activeSessions);
  } else if (message.type === "update" && message.update.change.kind === "created") {
    useSessions.getState().touch();
  } else if (message.type === "update" && message.update.change.kind === "state") {
    useSessions.getState().touch();
    await notify(message.update.sessionId, message.update.change.state);
  }
}

/** Listens to every session while the app is open. */
export function useSessionFeed() {
  useEffect(() => {
    sessions
      .watch((message) => {
        handle(message).catch((error: unknown) => console.error(error));
      })
      .catch((error: unknown) => console.error(error));
  }, []);
}
