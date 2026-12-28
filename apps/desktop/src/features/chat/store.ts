/** What the chat shows of each session that was opened: its timeline, approvals, subagents and usage. */
import { create } from "zustand";

import { sessions } from "@kira/ipc";
import type {
  AgentEvent,
  Answered,
  ContextUse,
  ExtensionUse,
  Page,
  PermissionRequest,
  ProviderId,
  QuestionRequest,
  RestorePoint,
  SessionId,
  SessionState,
  StoredMessage,
  Subagent,
  TaskSummary,
  TurnExtensions,
  Usage,
} from "@kira/ipc";

/** One thing in the timeline. `key` is stable, so lists keep their rows while text streams in. */
export type Item =
  /** `messageId` is the id the history stored it with; `null` until the send answers. */
  | {
      kind: "user";
      key: string;
      text: string;
      images: number;
      messageId: number | null;
      /** The guest agent it was for, in older versions; `null` for the session's own. */
      guest: ProviderId | null;
      /** The agents it mentions that were given no task. */
      notStarted: ProviderId[];
    }
  /** `guest` is the guest agent that wrote it, in older versions; `null` for the session's own. */
  | { kind: "assistant"; key: string; text: string; streaming: boolean; guest: ProviderId | null }
  | { kind: "reasoning"; key: string; text: string; startedAt: number; seconds: number | null }
  | {
      kind: "tool";
      key: string;
      id: string;
      name: string;
      summary: string;
      status: "running" | "done" | "failed";
      /** What the call printed, or a skill's instructions; shown when the user opens it. */
      detail: string | null;
      /** The detail is Markdown (a skill's instructions), not plain output. */
      markdown: boolean;
    }
  /** A task the agent gave to another one. */
  | { kind: "task"; key: string; task: TaskSummary }
  | { kind: "failure"; key: string; message: string };

/** A message of the user, in the timeline or waiting for the agent. */
export type UserItem = Extract<Item, { kind: "user" }>;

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
  /** Messages sent during the turn that the agent has not read yet, oldest first. */
  queued: UserItem[];
  /** Messages read before their send answered with their id. Empty when no send is in progress. */
  early: number[];
  /** Cursor of the older page, `null` when the whole history is loaded. */
  older: number | null;
  loadingOlder: boolean;
  state: SessionState;
  /** Set while the provider fails and the agent tries again, with what went wrong if it is known. */
  retry: { reason: string | null } | null;
  /** When the agent last gave a sign of life, in milliseconds since the Unix epoch. */
  activeAt: number;
  permissions: PermissionRequest[];
  /** Questions of the agent the user has not answered. Some outlive the turn. */
  questions: QuestionRequest[];
  subagents: Subagent[];
  /** When each running subagent started, in milliseconds since the Unix epoch. */
  subagentSince: Record<string, number>;
  totals: Totals;
  /** Skills and MCP tools each turn used, by the id of the message that started it. */
  extensions: Record<number, ExtensionUse[]>;
  /** The restore point saved before each message, by message id. `null` without git. */
  points: Record<number, number> | null;
}

/** Messages per page of history. */
const PAGE = 40;
/** Opened sessions kept in memory besides the open one and the active ones. */
const KEPT = 4;

let counter = 0;
const nextKey = () => `item-${++counter}`;

/** Moves to the timeline the waiting messages the agent read. */
function markRead(chat: Chat, ids: number[], now: number): Chat {
  const isRead = (item: UserItem) => item.messageId !== null && ids.includes(item.messageId);
  const sending = chat.queued.some((item) => item.messageId === null);
  const read = chat.queued.filter(isRead);
  if (read.length === 0 && !sending) {
    return chat;
  }
  return {
    ...chat,
    items: read.length > 0 ? [...closeReasoning(chat.items, now), ...read] : chat.items,
    queued: chat.queued.filter((item) => !isRead(item)),
    early: sending ? [...chat.early, ...ids] : [],
  };
}

/** The questions that can still be answered after the turn: those the agent did not stop for. */
const lasting = (questions: QuestionRequest[], tasks: Subagent[]) =>
  questions.filter((item) => !item.blocking || asksFor(tasks, item));

/** The agents that work on tasks of the session's agent: its turn can end before they do. */
const tasksOf = (subagents: Subagent[]) => subagents.filter((item) => item.agent !== null);

/** When each of these subagents started. */
const sinceOf = (chat: Chat, subagents: Subagent[]) =>
  Object.fromEntries(
    Object.entries(chat.subagentSince).filter(([id]) => subagents.some((item) => item.id === id)),
  );

const asksFor = (tasks: Subagent[], request: { subagent: string | null }) =>
  tasks.some((item) => item.id === request.subagent);

/** The ids of the messages waiting, without those still being sent. */
const waitingIds = (chat: Chat) =>
  chat.queued.flatMap((item) => (item.messageId === null ? [] : [item.messageId]));

const fromStored = ({ id, message, agent, notStarted }: StoredMessage): Item =>
  message.role === "user"
    ? {
        kind: "user",
        key: `stored-${id}`,
        text: message.text,
        images: 0,
        messageId: id,
        guest: agent,
        notStarted,
      }
    : {
        kind: "assistant",
        key: `stored-${id}`,
        text: message.text,
        streaming: false,
        guest: agent,
      };

const taskItem = (task: TaskSummary): Item => ({ kind: "task", key: `task-${task.id}`, task });

/** A page of history with its tasks, each after the message it started from. Both are in order. */
function withTasks(stored: StoredMessage[], tasks: TaskSummary[]): Item[] {
  let placed = 0;
  /** The tasks not placed yet that started before a message. */
  const before = (messageId: number) => {
    const from = placed;
    while (placed < tasks.length && (tasks[placed]?.messageId ?? 0) < messageId) {
      placed += 1;
    }
    return tasks.slice(from, placed).map(taskItem);
  };
  const items = stored.flatMap((message) => [...before(message.id), fromStored(message)]);
  return [...items, ...tasks.slice(placed).map(taskItem)];
}

/** The tasks that started in a page of history, read before `before`. */
const tasksIn = (id: SessionId, page: Page<StoredMessage, number>, before: number | null) =>
  // The first page also has those that started before any message.
  sessions.tasks(id, page.next === null ? 0 : (page.items[0]?.id ?? 0), before);

/** Shows a task as it is now: a new one goes at the end. One that ended never works again. */
function applyTask(items: Item[], task: TaskSummary): Item[] {
  const next = taskItem(task);
  return items.some((item) => item.key === next.key)
    ? items.map((item) =>
        item.kind === "task" &&
        item.key === next.key &&
        (item.task.state === "working" || task.state !== "working")
          ? next
          : item,
      )
    : task.state === "working"
      ? addAside(items, [next])
      : items;
}

/**
 * Adds something that is not of the session's agent. What that agent is writing stays last: the
 * next piece of it goes to the last item, and it is saved when it ends, so the history has it later.
 */
function addAside(items: Item[], added: Item[]): Item[] {
  const last = items.at(-1);
  const writing =
    (last?.kind === "assistant" && last.streaming) ||
    (last?.kind === "reasoning" && last.seconds === null);
  return writing ? [...items.slice(0, -1), ...added, last] : [...items, ...added];
}

function totalsOf(usage: Usage, context: ContextUse): Totals {
  return {
    input: usage.inputTokens,
    output: usage.outputTokens,
    cached: usage.cachedInputTokens,
    cost: usage.costUsd,
    window: context.window,
    context: context.tokens,
  };
}

/** What the turns started by these stored messages used. */
async function turnExtensions(
  id: SessionId,
  stored: StoredMessage[],
): Promise<Record<number, ExtensionUse[]>> {
  const ids = stored.filter((item) => item.message.role === "user").map((item) => item.id);
  if (ids.length === 0) {
    return {};
  }
  const turns = await sessions.extensions(id, ids);
  return Object.fromEntries(turns.map((turn) => [turn.messageId, turn.uses]));
}

/** The restore point of each message; `null` when the session has no git. */
function pointsOf(points: RestorePoint[] | null): Record<number, number> | null {
  if (!points) {
    return null;
  }
  const byMessage: Record<number, number> = {};
  for (const point of points) {
    if (point.messageId !== null) {
      byMessage[point.messageId] = point.id;
    }
  }
  return byMessage;
}

type Tool = Extract<Item, { kind: "tool" }>;

const withStatus = (tool: Tool, status: Tool["status"]): Item => ({
  kind: "tool",
  key: tool.key,
  id: tool.id,
  name: tool.name,
  summary: tool.summary,
  status,
  detail: tool.detail,
  markdown: tool.markdown,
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

/** A chat whose agent is done: a turn that was stopped reports no end for what it was doing. */
const settle = (chat: Chat): Chat => ({
  ...chat,
  items: chat.items.map((item) =>
    item.kind === "tool" && item.status === "running" ? withStatus(item, "failed") : item,
  ),
  permissions: [],
  questions: lasting(chat.questions, []),
});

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
      const answer: Item = {
        kind: "assistant",
        key: nextKey(),
        text: event.text,
        streaming: true,
        guest: null,
      };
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
        guest: null,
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
        detail: null,
        markdown: event.kind.kind === "skill",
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
    case "toolDetail": {
      const items = chat.items.map((item) =>
        item.kind === "tool" && item.id === event.id ? { ...item, detail: event.text } : item,
      );
      return { ...chat, items };
    }
    case "permissionRequested":
      return { ...chat, permissions: [...chat.permissions, event.request] };
    case "permissionCancelled":
      return { ...chat, permissions: chat.permissions.filter((item) => item.id !== event.id) };
    case "questionsAsked":
      return { ...chat, questions: [...chat.questions, event.request] };
    case "questionsCancelled":
      return { ...chat, questions: chat.questions.filter((item) => item.id !== event.id) };
    case "subagentStarted":
      return {
        ...chat,
        subagents: [...chat.subagents, event.subagent],
        subagentSince: { ...chat.subagentSince, [event.subagent.id]: now },
      };
    case "subagentFinished":
      return {
        ...chat,
        subagents: chat.subagents.filter((item) => item.id !== event.id),
        subagentSince: Object.fromEntries(
          Object.entries(chat.subagentSince).filter(([id]) => id !== event.id),
        ),
      };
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
        // The turn's own input adds up its requests; the context comes from `contextSize`.
        context: chat.totals.context,
      };
      return { ...chat, totals };
    }
    case "contextSize":
      return { ...chat, totals: { ...chat.totals, context: event.tokens } };
    case "limits":
      // They belong to the account, not to this chat: see the limits store.
      return chat;
    case "turnCompleted": {
      const tasks = tasksOf(chat.subagents);
      return {
        ...chat,
        items: closeReasoning(chat.items, now).map((item) =>
          item.kind === "tool" && item.status === "running" ? withStatus(item, "done") : item,
        ),
        permissions: chat.permissions.filter((item) => asksFor(tasks, item)),
        questions: lasting(chat.questions, tasks),
        subagents: tasks,
        subagentSince: sinceOf(chat, tasks),
      };
    }
    case "failed": {
      const tasks = tasksOf(chat.subagents);
      return {
        ...chat,
        items: [
          ...closeReasoning(chat.items, now).map((item) =>
            item.kind === "tool" && item.status === "running" ? withStatus(item, "failed") : item,
          ),
          { kind: "failure", key: nextKey(), message: event.message },
        ],
        permissions: chat.permissions.filter((item) => asksFor(tasks, item)),
        questions: lasting(chat.questions, tasks),
        subagents: tasks,
        subagentSince: sinceOf(chat, tasks),
      };
    }
    case "promptsRead":
      return markRead(chat, event.ids, now);
    case "retrying":
      return { ...chat, retry: { reason: event.reason } };
    case "turnFollows":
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
  /**
   * Loads the history back to a message. Resolves to the key of its item, or `null` if it is not
   * there anymore.
   */
  reveal: (id: SessionId, messageId: number) => Promise<string | null>;
  /** Shows a task that started or ended. */
  applyTask: (id: SessionId, task: TaskSummary) => void;
  /** Records the agents a message mentions that were given no task. */
  setNotStarted: (id: SessionId, messageId: number, agents: ProviderId[]) => void;
  /** Applies what the agent did. Ignored for sessions that were never opened. */
  apply: (id: SessionId, event: AgentEvent) => void;
  setState: (id: SessionId, state: SessionState) => void;
  /**
   * Shows the message being sent: in the timeline, or waiting if the agent is in a turn. Returns
   * its key and whether it waits.
   */
  addUser: (id: SessionId, text: string, images: number) => { key: string; waits: boolean };
  /** Ties a message to the id the history gave it. */
  attachMessage: (id: SessionId, key: string, messageId: number) => void;
  /** Removes a waiting message that could not be sent. */
  dropQueued: (id: SessionId, key: string) => void;
  /** Takes out the messages the agent never read, and returns their text. */
  withdraw: (id: SessionId, messageIds: number[]) => string;
  /** Records what a turn used. */
  setExtensions: (id: SessionId, turn: TurnExtensions) => void;
  /** Reads the restore points again. */
  loadPoints: (id: SessionId) => Promise<void>;
  /** Removes an approval the user answered. */
  answered: (id: SessionId, request: string) => void;
  /** Removes questions the user settled, and shows the answers: `null` if there are none. */
  settleQuestions: (id: SessionId, request: string, answers: Answered | null) => Promise<void>;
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
      const [page, record, usage, context, permissions, questions, running, points, queued] =
        await Promise.all([
          sessions.messages(id, null, PAGE),
          sessions.get(id),
          sessions.usage(id),
          sessions.context(id),
          sessions.pendingPermissions(id),
          sessions.pendingQuestions(id),
          sessions.subagents(id),
          sessions.restorePoints(id),
          sessions.queued(id),
        ]);
      const [extensions, tasks] = await Promise.all([
        turnExtensions(id, page.items),
        tasksIn(id, page, null),
      ]);
      // Another call may have opened it while this one was reading.
      if (get().chats[id]) {
        return;
      }
      const items = withTasks(page.items, tasks);
      const waits = (item: Item): item is UserItem =>
        item.kind === "user" && item.messageId !== null && queued.includes(item.messageId);
      const chat: Chat = {
        items: items.filter((item) => !waits(item)),
        queued: items.filter(waits),
        early: [],
        older: page.next,
        loadingOlder: false,
        state: record.state,
        retry: null,
        activeAt: Date.now(),
        permissions,
        questions,
        subagents: running.map((item) => item.subagent),
        subagentSince: Object.fromEntries(
          running.map((item) => [item.subagent.id, Date.now() - item.elapsed.secs * 1000]),
        ),
        totals: totalsOf(usage, context),
        extensions,
        points: pointsOf(points),
      };
      set((state) => ({ chats: { ...state.chats, [id]: chat } }));
      // One may have ended while the rest was read, and nobody would say so again.
      if (tasks.some((task) => task.state === "working")) {
        for (const task of await tasksIn(id, page, null)) {
          get().applyTask(id, task);
        }
      }
    },

    loadOlder: async (id) => {
      const chat = get().chats[id];
      if (!chat || chat.older === null || chat.loadingOlder) {
        return;
      }
      update(id, (current) => ({ ...current, loadingOlder: true }));
      try {
        const page = await sessions.messages(id, chat.older, PAGE);
        const [extensions, tasks] = await Promise.all([
          turnExtensions(id, page.items),
          tasksIn(id, page, chat.older),
        ]);
        update(id, (current) => ({
          ...current,
          extensions: { ...extensions, ...current.extensions },
          items: [...withTasks(page.items, tasks), ...current.items],
          older: page.next,
          loadingOlder: false,
        }));
      } catch (error) {
        update(id, (current) => ({ ...current, loadingOlder: false }));
        throw error;
      }
    },

    reveal: async (id, messageId) => {
      for (;;) {
        const chat = get().chats[id];
        if (!chat) {
          return null;
        }
        const stored = [...chat.items, ...chat.queued].find(
          (item) =>
            item.key === `stored-${messageId}` ||
            (item.kind === "user" && item.messageId === messageId),
        );
        if (stored) {
          return stored.key;
        }
        if (chat.older === null || messageId >= chat.older) {
          break;
        }
        // Each page starts where the one before ends, so they cannot be read in parallel.
        // oxlint-disable-next-line no-await-in-loop
        await (chat.loadingOlder ? olderLoaded(id) : get().loadOlder(id));
      }
      // Answers received while the session was open do not know their id: the text tells them.
      const page = await sessions.messages(id, messageId + 1, 1);
      const answer = page.items.find((item) => item.id === messageId);
      let live: string | null = null;
      for (const item of get().chats[id]?.items ?? []) {
        if (item.kind === "assistant" && item.text === answer?.message.text) {
          // The latest one, because the search gives the latest match.
          live = item.key;
        }
      }
      return live;
    },

    applyTask: (id, task) =>
      update(id, (chat) => ({ ...chat, items: applyTask(chat.items, task) })),

    setNotStarted: (id, messageId, agents) =>
      update(id, (chat) => ({
        ...chat,
        items: chat.items.map((item) =>
          item.kind === "user" && item.messageId === messageId
            ? { ...item, notStarted: agents }
            : item,
        ),
      })),

    apply: (id, event) =>
      update(id, (chat) => {
        // They belong to the account: they say nothing of what this agent does.
        if (event.type === "limits") {
          return chat;
        }
        // Whatever it does next means that it is not trying again anymore.
        const now = Date.now();
        return reduce({ ...chat, retry: null, activeAt: now }, event, now);
      }),

    setState: (id, state) =>
      update(id, (chat) => ({
        // Once the agent is done nothing waits for it.
        ...(state === "done" ? settle(markRead(chat, waitingIds(chat), Date.now())) : chat),
        state,
        retry: null,
        activeAt: Date.now(),
      })),

    addUser: (id, text, images) => {
      const key = nextKey();
      const waits = (get().chats[id]?.state ?? "done") !== "done";
      const item: UserItem = {
        kind: "user",
        key,
        text,
        images,
        messageId: null,
        guest: null,
        notStarted: [],
      };
      update(id, (chat) =>
        waits
          ? { ...chat, queued: [...chat.queued, item] }
          : { ...chat, items: [...chat.items, item] },
      );
      return { key, waits };
    },

    attachMessage: (id, key, messageId) =>
      update(id, (chat) => {
        const attach = <T extends Item>(item: T): T =>
          item.key === key && item.kind === "user" ? { ...item, messageId } : item;
        if (!chat.queued.some((item) => item.key === key)) {
          return { ...chat, items: chat.items.map(attach) };
        }
        const attached = { ...chat, queued: chat.queued.map(attach) };
        // The agent may have read it, or finished, before the send answered.
        const read = chat.state === "done" || chat.early.includes(messageId);
        return read
          ? markRead(attached, [messageId], Date.now())
          : {
              ...attached,
              early: attached.queued.some((item) => item.messageId === null) ? chat.early : [],
            };
      }),

    dropQueued: (id, key) =>
      update(id, (chat) => ({ ...chat, queued: chat.queued.filter((item) => item.key !== key) })),

    withdraw: (id, messageIds) => {
      const chat = get().chats[id];
      if (!chat || messageIds.length === 0) {
        return "";
      }
      // The session is done by now, so they may have moved to the timeline.
      const isUnread = (item: Item): item is UserItem =>
        item.kind === "user" && item.messageId !== null && messageIds.includes(item.messageId);
      const unread = [...chat.items.filter(isUnread), ...chat.queued.filter(isUnread)];
      update(id, (current) => ({
        ...current,
        items: current.items.filter((item) => !isUnread(item)),
        queued: current.queued.filter((item) => !isUnread(item)),
      }));
      return unread.map((item) => item.text).join("\n\n");
    },

    setExtensions: (id, turn) =>
      update(id, (chat) => ({
        ...chat,
        extensions: { ...chat.extensions, [turn.messageId]: turn.uses },
      })),

    loadPoints: async (id) => {
      const points = pointsOf(await sessions.restorePoints(id));
      update(id, (chat) => ({ ...chat, points }));
    },

    answered: (id, request) =>
      update(id, (chat) => ({
        ...chat,
        permissions: chat.permissions.filter((item) => item.id !== request),
      })),

    settleQuestions: async (id, request, answers) => {
      // An agent that did not stop to ask reads the answers later, like any other message.
      const waits = answers !== null && (await sessions.queued(id)).includes(answers.messageId);
      update(id, (chat) => {
        const questions = chat.questions.filter((item) => item.id !== request);
        if (!answers) {
          return { ...chat, questions };
        }
        const item: UserItem = {
          kind: "user",
          key: nextKey(),
          text: answers.text,
          images: 0,
          messageId: answers.messageId,
          guest: null,
          notStarted: [],
        };
        return waits && chat.state !== "done"
          ? { ...chat, questions, queued: [...chat.queued, item] }
          : { ...chat, questions, items: addAside(chat.items, [item]) };
      });
    },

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

/** Resolves when the page of history being read has arrived, or could not be read. */
const olderLoaded = (id: SessionId) =>
  new Promise<void>((resolve) => {
    const stop = useChat.subscribe((state) => {
      if (!state.chats[id]?.loadingOlder) {
        stop();
        resolve();
      }
    });
  });
