import { Channel, invoke } from "@tauri-apps/api/core";

import type {
  AgentCli,
  AgentModel,
  Answered,
  ContextUse,
  Effort,
  Feed,
  IssueSession,
  IssueSessionRequest,
  MessageMatch,
  ModelId,
  NewSessionRequest,
  Overlap,
  Page,
  PermissionDecision,
  PermissionId,
  PermissionMode,
  Removal,
  PermissionRequest,
  ProjectId,
  ProviderId,
  ProviderInfo,
  QuestionId,
  QuestionReply,
  QuestionRequest,
  RestorePoint,
  Review,
  RunningSubagent,
  SessionCounts,
  SessionCursor,
  SessionFilter,
  SessionId,
  ProviderLimits,
  PullRequestSessionRequest,
  SessionRecord,
  SubagentId,
  SlashCommand,
  StoredMessage,
  TaskSummary,
  TurnExtensions,
  Usage,
  WorkingTask,
  Workspace,
} from "./bindings";

/** Agent sessions and what goes into their messages. */
export const sessions = {
  providers: () => invoke<ProviderInfo[]>("providers"),
  /** Every known agent CLI, whether it is installed and whether Kira supports it. */
  agentClis: () => invoke<AgentCli[]>("agent_clis"),
  slashCommands: (provider: ProviderId, dir: string) =>
    invoke<SlashCommand[]>("slash_commands", { provider, dir }),
  searchFiles: (dir: string, query: string, limit: number) =>
    invoke<string[]>("search_files", { dir, query, limit }),
  /** Receives every change from now on. Calling it again replaces the listener. */
  watch: (onMessage: (message: Feed) => void) => {
    const channel = new Channel<Feed>();
    channel.onmessage = onMessage;
    return invoke<void>("watch_sessions", { channel });
  },
  /** Reads the branch of one folder again; a change reaches the watcher. */
  refreshBranch: (dir: string) => invoke<void>("refresh_branch", { dir }),
  /** Reads the branch of every session's folder again; what changed reaches the watcher. */
  refreshBranches: () => invoke<void>("refresh_branches"),
  list: (filter: Partial<SessionFilter>) =>
    invoke<Page<SessionRecord, SessionCursor>>("list_sessions", { filter }),
  /** How many sessions of a project, or of all of them, there are in each state. */
  counts: (project: ProjectId | null) => invoke<SessionCounts>("session_counts", { project }),
  /** The tasks that agents are doing now for the agents of the sessions. */
  workingTasks: () => invoke<WorkingTask[]>("working_tasks"),
  get: (id: SessionId) => invoke<SessionRecord>("get_session", { id }),
  create: (request: NewSessionRequest) => invoke<SessionRecord>("create_session", { request }),
  /** A session for an open issue, in the project folder or a new worktree. Its first message is returned, not sent. */
  startFromIssue: (request: IssueSessionRequest) =>
    invoke<IssueSession>("start_issue_session", { request }),
  /** The session that works on the branch of an open pull request, created if there is none. */
  forPullRequest: (request: PullRequestSessionRequest) =>
    invoke<SessionRecord>("pull_request_session", { request }),
  /** Recent sessions of the project that changed the same files in another folder. */
  overlaps: (id: SessionId) => invoke<Overlap[]>("session_overlaps", { id }),
  rename: (id: SessionId, title: string) => invoke<void>("rename_session", { id, title }),
  /**
   * Asks the agent for a title from the first message of a new session. It takes a while; a new
   * title reaches the watcher. One the user chose stays.
   */
  generateTitle: (id: SessionId, message: string) =>
    invoke<void>("generate_session_title", { id, message }),
  setSettings: (
    id: SessionId,
    model: ModelId,
    permissionMode: PermissionMode,
    effort: Effort | null,
  ) => invoke<void>("set_session_settings", { id, model, permissionMode, effort }),
  /**
   * Deletes the session and the worktree it owns. `discardChanges` only after the user confirmed
   * that uncommitted work can be lost; with `safe` that work makes it reject with
   * `uncommittedChanges`.
   */
  delete: (id: SessionId, removal: Removal) => invoke<void>("delete_session", { id, removal }),
  /** A page of history. Pass `next` as `before` to load older messages. */
  messages: (id: SessionId, before: number | null, limit: number) =>
    invoke<Page<StoredMessage, number>>("session_messages", { id, before, limit }),
  /** Sessions where a message contains `query`, each once, with its latest match. */
  searchMessages: (query: string, after: number | null, limit: number) =>
    invoke<Page<MessageMatch, number>>("search_messages", { query, after, limit }),
  /** Skills and MCP tools used by the turns these messages started. */
  extensions: (id: SessionId, messageIds: number[]) =>
    invoke<TurnExtensions[]>("session_extensions", { id, messageIds }),
  usage: (id: SessionId) => invoke<Usage>("session_usage", { id }),
  /** The latest usage limits of each provider's account. */
  limits: () => invoke<ProviderLimits[]>("usage_limits"),
  /** Asks a provider for the limits of its account, unless it was asked a moment ago. */
  refreshLimits: (provider: ProviderId) => invoke<void>("refresh_usage_limits", { provider }),
  /** How full the context was after the latest turn. */
  context: (id: SessionId) => invoke<ContextUse>("session_context", { id }),
  /** Uploads an image and returns the id to send it with. */
  attachImage: (bytes: Uint8Array) => invoke<number>("attach_image", bytes),
  /**
   * Resolves to the id the message was stored with. During a turn the message waits until the
   * agent reads it, which a `promptsRead` event tells. The agent gives each one in `mentions` its
   * task.
   */
  send: (id: SessionId, text: string, images: number[] = [], mentions: ProviderId[] = []) =>
    invoke<number>("send_message", { id, text, images, mentions }),
  /**
   * The tasks that started in a page of history: after message `from` and before `before`, or
   * until now.
   */
  tasks: (id: SessionId, from: number, before: number | null) =>
    invoke<TaskSummary[]>("session_tasks", { id, from, before }),
  /** What the agent of a task wrote, also while it works. `null` if nothing. */
  taskText: (id: SessionId, task: number) => invoke<string | null>("task_text", { id, task }),
  /** Stops the agent of a task; the session goes on. */
  stopTask: (id: SessionId, task: number) => invoke<void>("stop_task", { id, task }),
  /** What was chosen for the agents that do tasks in this session only. */
  guestModels: (id: SessionId) =>
    invoke<Partial<Record<ProviderId, AgentModel>>>("guest_models", { id }),
  setGuestModel: (id: SessionId, agent: ProviderId, chosen: AgentModel) =>
    invoke<void>("set_guest_model", { id, agent, chosen }),
  /**
   * Asks another agent to review the uncommitted changes, only reading. Resolves with what it found,
   * or `null` if it was stopped.
   */
  review: (id: SessionId, agent: ProviderId, chosen: AgentModel) =>
    invoke<Review | null>("review_changes", { id, agent, chosen }),
  stopReview: (id: SessionId) => invoke<void>("stop_review", { id }),
  /** Where the session can go back to, newest first. `null` without git: no undo. */
  restorePoints: (id: SessionId) => invoke<RestorePoint[] | null>("restore_points", { id }),
  /** Replaces the session's files. Ask the user to confirm first. */
  restore: (id: SessionId, point: number) => invoke<void>("restore_session", { id, point }),
  /** Resolves to the messages the agent had not read, which leave the history. */
  stop: (id: SessionId) => invoke<number[]>("stop_session", { id }),
  /** Messages sent during the turn that the agent has not read yet, oldest first. */
  queued: (id: SessionId) => invoke<number[]>("queued_messages", { id }),
  pendingPermissions: (id: SessionId) => invoke<PermissionRequest[]>("pending_permissions", { id }),
  respondPermission: (id: SessionId, request: PermissionId, decision: PermissionDecision) =>
    invoke<void>("respond_permission", { id, request, decision }),
  pendingQuestions: (id: SessionId) => invoke<QuestionRequest[]>("pending_questions", { id }),
  /** Resolves to the message the answers were stored as, or `null` if the user declined. */
  answerQuestions: (id: SessionId, request: QuestionId, reply: QuestionReply) =>
    invoke<Answered | null>("answer_questions", { id, request, reply }),
  subagents: (id: SessionId) => invoke<RunningSubagent[]>("running_subagents", { id }),
  /** Stops one running subagent; the session goes on. */
  stopSubagent: (id: SessionId, subagent: SubagentId) =>
    invoke<void>("stop_subagent", { id, subagent }),
  suggestedWorkspace: (project: ProjectId) => invoke<Workspace>("suggested_workspace", { project }),
};

/** Quits after the user confirmed it. */
export const confirmQuit = () => invoke<void>("confirm_quit");
