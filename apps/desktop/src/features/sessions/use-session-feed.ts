import { useEffect } from "react";

import { confirmQuit, dialogs, notifications, sessions, settings } from "@kira/ipc";
import type { Feed, SessionId, SessionState } from "@kira/ipc";

import { enqueueEvent, enqueueGuest } from "../chat/feed";
import { useChat } from "../chat/store";
import { loadLimits } from "../limits/store";
import { useNotifications } from "../notifications/store";
import { text } from "../preferences/store";
import { refreshStatus, useLive } from "./live";
import { useSessions } from "./store";

/** Tells the user, who is looking elsewhere, that a session needs them. */
async function notify(id: SessionId, state: SessionState) {
  if (state === "working") {
    return;
  }
  const { title } = await sessions.get(id);
  useNotifications.getState().add(title, { kind: "session", sessionId: id, state });
  if (document.hasFocus() || !(await settings.get()).notifications) {
    return;
  }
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
  } else if (message.type === "missed") {
    // Events were lost: what the chat holds may be wrong, so it reads the history again.
    useChat.setState({ chats: {} });
    useSessions.getState().touch();
  } else if (
    message.type === "update" &&
    (message.update.change.kind === "created" || message.update.change.kind === "branch")
  ) {
    useSessions.getState().touch();
    // Another session or a terminal may have switched the folder the open one works in.
    const open = useLive.getState().session?.workingDir;
    if (message.update.change.kind === "branch" && open) {
      await refreshStatus(open);
    }
  } else if (message.type === "update" && message.update.change.kind === "event") {
    enqueueEvent(message.update.sessionId, message.update.change.event);
    // Already saved: the backend stores an event before publishing it.
    if (message.update.change.event.type === "limits") {
      await loadLimits();
    }
  } else if (message.type === "update" && message.update.change.kind === "guest") {
    enqueueGuest(message.update.sessionId, message.update.change.update);
  } else if (message.type === "update" && message.update.change.kind === "extensions") {
    useChat.getState().setExtensions(message.update.sessionId, message.update.change.extensions);
  } else if (message.type === "update" && message.update.change.kind === "state") {
    useChat.getState().setState(message.update.sessionId, message.update.change.state);
    useSessions.getState().touch();
    if (message.update.change.state !== "working") {
      // The turn may have changed files, so what can be restored changes too.
      await useChat.getState().loadPoints(message.update.sessionId);
    }
    await notify(message.update.sessionId, message.update.change.state);
  }
}

/** Listens to every session while the app is open. */
export function useSessionFeed() {
  useEffect(() => {
    // Branches also change outside the app, such as in another terminal.
    const refresh = () => {
      sessions.refreshBranches().catch((error: unknown) => console.error(error));
    };
    sessions
      .watch((message) => {
        handle(message).catch((error: unknown) => console.error(error));
      })
      // Once listening, so what changed while the app was closed is heard.
      .then(refresh)
      .catch((error: unknown) => console.error(error));
    window.addEventListener("focus", refresh);
    return () => window.removeEventListener("focus", refresh);
  }, []);
}
