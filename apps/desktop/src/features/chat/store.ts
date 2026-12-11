/** What the chat shows of each session that was opened: its timeline, approvals, subagents and usage. */
import { create } from "zustand";

import { sessions } from "@kira/ipc";
import type {
  AgentEvent,
  PermissionRequest,
  SessionId,
  SessionState,
  StoredMessage,
  Subagent,
  Usage,
} from "@kira/ipc";

/** One thing in the timeline. `key` is stable, so lists keep their rows while text streams in. */
export type Item =
  | { kind: "user"; key: string; text: string; images: number }
  | { kind: "assistant"; key: string; text: string; streaming: boolean }
  | { kind: "reasoning"; key: string; text: string; startedAt: number; seconds: number | null }
  | {
      kind: "tool";
      key: string;
      id: string;
      name: string;
      summary: string;
      status: "running" | "done" | "failed";
    }
  | { kind: "failure"; key: string; message: string };

/** Tokens and cost of a session, and how much of the model's window the last turn filled. */
export interface Totals {
  input: number;
  output: number;
  cached: number;
  /** `null` when the provider does not report a cost. */
  cost: number | null;
  /** Size of the model's window, when the provider says so. */
  window: number | null;
  /** Tokens the last turn sent, which is what the window holds. */
  context: number;
}

export interface Chat {
  items: Item[];
  /** Cursor of the older page, `null` when the whole history is loaded. */
  older: number | null;
  loadingOlder: boolean;
  state: SessionState;
  permissions: PermissionRequest[];
  subagents: Subagent[];
  totals: Totals;
}

/** Messages per page of history. */
const PAGE = 40;
/** Opened sessions kept in memory besides the open one and the active ones. */
const KEPT = 4;

let counter = 0;
const nextKey = () => `item-${++counter}`;

const fromStored = ({ id, message }: StoredMessage): Item =>
  message.role === "user"
    ? { kind: "user", key: `stored-${id}`, text: message.text, images: 0 }
    : { kind: "assistant", key: `stored-${id}`, text: message.text, streaming: false };

function totalsOf(usage: Usage): Totals {
  return {
    input: usage.inputTokens,
    output: usage.outputTokens,
    cached: usage.cachedInputTokens,
    cost: usage.costUsd,
    window: null,
    context: 0,
  };
}

type Tool = Extract<Item, { kind: "tool" }>;

const withStatus = (tool: Tool, status: Tool["status"]): Item => ({
  kind: "tool",
  key: tool.key,
  id: tool.id,
  name: tool.name,
  summary: tool.summary,
  status,
});

/** Ends the reasoning block in progress, if any: the agent moved on to something else. */
function closeReasoning(items: Item[], now: number): Item[] {
  const last = items.at(-1);
  if (last?.kind !== "reasoning" || last.seconds !== null) {
    return items;
  }
  const seconds = Math.max(1, Math.round((now - last.startedAt) / 1000));
  return [...items.slice(0, -1), { ...last, seconds }];
}

/** The timeline after one event of the agent. Pure, so the order of events is all that matters. */
function reduce(chat: Chat, event: AgentEvent, now: number): Chat {
  switch (event.type) {
    case "reasoningDelta": {
      const last = chat.items.at(-1);
      if (last?.kind === "reasoning" && last.seconds === null) {
        const grown = { ...last, text: last.text + event.text };
        return { ...chat, items: [...chat.items.slice(0, -1), grown] };
      }
      const block: Item = {
        kind: "reasoning",
        key: nextKey(),
        text: event.text,
        startedAt: now,
        seconds: null,
      };
      return { ...chat, items: [...chat.items, block] };
    }
    case "reasoning": {
      const last = chat.items.at(-1);
      if (last?.kind === "reasoning" && last.seconds === null) {
        const seconds = Math.max(1, Math.round((now - last.startedAt) / 1000));
        const done = { ...last, text: event.text, seconds };
        return { ...chat, items: [...chat.items.slice(0, -1), done] };
      }
      const block: Item = {
        kind: "reasoning",
        key: nextKey(),
        text: event.text,
        startedAt: now,
        seconds: 1,
      };
      return { ...chat, items: [...chat.items, block] };
    }
    case "textDelta": {
      const items = closeReasoning(chat.items, now);
      const last = items.at(-1);
      if (last?.kind === "assistant" && last.streaming) {
        const grown = { ...last, text: last.text + event.text };
        return { ...chat, items: [...items.slice(0, -1), grown] };
      }
      const answer: Item = { kind: "assistant", key: nextKey(), text: event.text, streaming: true };
      return { ...chat, items: [...items, answer] };
    }
    case "message": {
      if (event.message.role === "user") {
        return chat;
      }
      const items = closeReasoning(chat.items, now);
      const last = items.at(-1);
      if (last?.kind === "assistant" && last.streaming) {
        const done = { ...last, text: event.message.text, streaming: false };
        return { ...chat, items: [...items.slice(0, -1), done] };
      }
      const answer: Item = {
        kind: "assistant",
        key: nextKey(),
        text: event.message.text,
        streaming: false,
      };
      return { ...chat, items: [...items, answer] };
    }
    case "toolStarted": {
      const tool: Item = {
        kind: "tool",
        key: nextKey(),
        id: event.id,
        name: event.name,
        summary: event.summary,
        status: "running",
      };
      return { ...chat, items: [...closeReasoning(chat.items, now), tool] };
    }
    case "toolFinished": {
      const items = chat.items.map((item) =>
        item.kind === "tool" && item.id === event.id
          ? withStatus(item, event.success ? "done" : "failed")
          : item,
      );
      return { ...chat, items };
    }
    case "permissionRequested":
      return { ...chat, permissions: [...chat.permissions, event.request] };
    case "permissionCancelled":
      return { ...chat, permissions: chat.permissions.filter((item) => item.id !== event.id) };
    case "subagentStarted":
      return { ...chat, subagents: [...chat.subagents, event.subagent] };
    case "subagentFinished":
      return { ...chat, subagents: chat.subagents.filter((item) => item.id !== event.id) };
    case "usage": {
      const { usage } = event;
      const totals: Totals = {
        input: chat.totals.input + usage.inputTokens,
        output: chat.totals.output + usage.outputTokens,
        cached: chat.totals.cached + usage.cachedInputTokens,
        cost:
          usage.costUsd === null && chat.totals.cost === null
            ? null
            : (chat.totals.cost ?? 0) + (usage.costUsd ?? 0),
        window: event.contextWindow ?? chat.totals.window,
        context: usage.inputTokens + usage.cachedInputTokens,
      };
      return { ...chat, totals };
    }
    case "turnCompleted":
      return {
        ...chat,
        items: closeReasoning(chat.items, now).map((item) =>
          item.kind === "tool" && item.status === "running" ? withStatus(item, "done") : item,
        ),
        permissions: [],
        subagents: [],
      };
    case "failed":
      return {
        ...chat,
        items: [
          ...closeReasoning(chat.items, now),
          { kind: "failure", key: nextKey(), message: event.message },
        ],
        permissions: [],
      };
    case "started":
      return chat;
  }
}

interface ChatState {
  chats: Record<SessionId, Chat>;
  /** Reads a session's history and what is pending, unless it is already open. */
  open: (id: SessionId) => Promise<void>;
  /** Loads the page of history before the oldest one shown. */
  loadOlder: (id: SessionId) => Promise<void>;
  /** Applies what the agent did. Ignored for sessions that were never opened. */
  apply: (id: SessionId, event: AgentEvent) => void;
  setState: (id: SessionId, state: SessionState) => void;
  /** Shows the message the user just sent. */
  addUser: (id: SessionId, text: string, images: number) => void;
  /** Removes an approval the user answered. */
  answered: (id: SessionId, request: string) => void;
  /** Forgets the sessions that are done and not the one open, keeping the latest few. */
  prune: (keep: SessionId | null) => void;
}

export const useChat = create<ChatState>()((set, get) => {
  const update = (id: SessionId, change: (chat: Chat) => Chat) =>
    set((state) => {
      const chat = state.chats[id];
      return chat ? { chats: { ...state.chats, [id]: change(chat) } } : state;
    });

  return {
    chats: {},

    open: async (id) => {
      if (get().chats[id]) {
        return;
      }
      const [page, record, usage, permissions, running] = await Promise.all([
        sessions.messages(id, null, PAGE),
        sessions.get(id),
        sessions.usage(id),
        sessions.pendingPermissions(id),
        sessions.subagents(id),
      ]);
      // Another call may have opened it while this one was reading.
      if (get().chats[id]) {
        return;
      }
      const chat: Chat = {
        items: page.items.map(fromStored),
        older: page.next,
        loadingOlder: false,
        state: record.state,
        permissions,
        subagents: running.map((item) => item.subagent),
        totals: totalsOf(usage),
      };
      set((state) => ({ chats: { ...state.chats, [id]: chat } }));
    },

    loadOlder: async (id) => {
      const chat = get().chats[id];
      if (!chat || chat.older === null || chat.loadingOlder) {
        return;
      }
      update(id, (current) => ({ ...current, loadingOlder: true }));
      try {
        const page = await sessions.messages(id, chat.older, PAGE);
        update(id, (current) => ({
          ...current,
          items: [...page.items.map(fromStored), ...current.items],
          older: page.next,
          loadingOlder: false,
        }));
      } catch (error) {
        update(id, (current) => ({ ...current, loadingOlder: false }));
        throw error;
      }
    },

    apply: (id, event) => update(id, (chat) => reduce(chat, event, Date.now())),

    setState: (id, state) => update(id, (chat) => ({ ...chat, state })),

    addUser: (id, text, images) =>
      update(id, (chat) => ({
        ...chat,
        items: [...chat.items, { kind: "user", key: nextKey(), text, images }],
      })),

    answered: (id, request) =>
      update(id, (chat) => ({
        ...chat,
        permissions: chat.permissions.filter((item) => item.id !== request),
      })),

    prune: (keep) =>
      set((state) => {
        const idle = Object.entries(state.chats).filter(
          ([id, chat]) => id !== keep && chat.state === "done",
        );
        const dropped = idle.slice(0, Math.max(0, idle.length - KEPT)).map(([id]) => id);
        if (dropped.length === 0) {
          return state;
        }
        const chats = { ...state.chats };
        for (const id of dropped) {
          delete chats[id];
        }
        return { chats };
      }),
  };
});
