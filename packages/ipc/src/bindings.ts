// Generated from Rust by `make bindings`. Do not edit.

export type ErrorCode = "notInstalled" | "notSignedIn" | "notFound" | "busy" | "uncommittedChanges" | "unreferencedCommits" | "nameMismatch" | "microphone" | "cancelled" | "other";

export type CommandError = { code: ErrorCode, message: string, };

export type Feed = { "type": "update", update: SessionUpdate, } | { "type": "missed" } | { "type": "quitRequested", activeSessions: number, };

export type ProviderInfo = { id: ProviderId, capabilities: Capabilities, models: Array<Model>, 
/**
 * Why it cannot be used, for example because it is not installed.
 */
problem: CommandError | null, };

export type NewSessionRequest = { projectId: ProjectId, title: string, 
/**
 * `None` uses the default chosen in onboarding. The default model is
 * only used with its own provider.
 */
provider: ProviderId | null, model: ModelId | null, permissionMode: PermissionMode | null, 
/**
 * `None` leaves the provider's default.
 */
effort: Effort | null, 
/**
 * Work in a new worktree on this new branch instead of the project folder.
 */
worktreeBranch: string | null, };

export type IssueSessionRequest = { projectId: ProjectId, 
/**
 * An open issue of the project.
 */
number: number, 
/**
 * `None` works where Kira suggests for a new session: the project folder,
 * or a worktree if another session is active in the project.
 */
workspace: Workspace | null, 
/**
 * `None` uses the saved defaults, as for a new session.
 */
provider: ProviderId | null, model: ModelId | null, permissionMode: PermissionMode | null, };

export type IssueSession = { session: SessionRecord, 
/**
 * The issue, to show in the composer. It is not sent yet, so the user can
 * edit it.
 */
firstMessage: string, };

export type PullRequestSessionRequest = { projectId: ProjectId, 
/**
 * An open pull request of the project.
 */
number: number, 
/**
 * `None` uses the saved defaults, as for a new session.
 */
provider: ProviderId | null, model: ModelId | null, };

export type GitHubTarget = { "kind": "folder", path: string, } | { "kind": "remote", name: string, };

export type MenuLabels = { about: string, hide: string, hideOthers: string, showAll: string, quit: string, edit: string, undo: string, redo: string, cut: string, copy: string, paste: string, selectAll: string, window: string, minimize: string, zoom: string, fullScreen: string, closeWindow: string, };

export type AgentCli = { 
/**
 * Provider id, as stored with sessions.
 */
id: string, 
/**
 * Name to show.
 */
name: string, 
/**
 * Its executable is on this computer.
 */
installed: boolean, };

export type AvailableUpdate = { version: string, currentVersion: string, 
/**
 * What changed, in Markdown.
 */
notes: string | null, };

export type DownloadProgress = { downloaded: number, 
/**
 * Unknown if the server does not say.
 */
total: number | null, };

export type SessionId = string;

export type ProviderId = string;

export type ModelId = string;

export type ResumeToken = string;

export type SubagentId = string;

export type ToolCallId = string;

export type PermissionId = string;

export type QuestionId = string;

export type Page<T, C> = { 
/**
 * The items of this page.
 */
items: Array<T>, 
/**
 * Pass it back to get the following page. `None` on the last one.
 */
next: C | null, };

export type Role = "user" | "assistant";

export type Message = { 
/**
 * Author.
 */
role: Role, 
/**
 * Markdown text.
 */
text: string, };

export type Subagent = { 
/**
 * Identifier, used to match the finish event.
 */
id: SubagentId, 
/**
 * Short description of its task.
 */
name: string, 
/**
 * The provider Kira runs it with, or `None` if it is the agent's own.
 */
agent: ProviderId | null, };

export type AgentEvent = { "type": "started", 
/**
 * Value to continue this conversation later, if supported.
 */
resumeToken: ResumeToken | null, } | { "type": "textDelta", 
/**
 * Text to append.
 */
text: string, } | { "type": "reasoningDelta", 
/**
 * Text to append.
 */
text: string, } | { "type": "reasoning", 
/**
 * The complete block.
 */
text: string, } | { "type": "message", 
/**
 * The complete message.
 */
message: Message, } | { "type": "toolStarted", 
/**
 * Identifier, used to match the finish event.
 */
id: ToolCallId, 
/**
 * Tool name as the provider calls it.
 */
name: string, 
/**
 * What it uses, for summaries that do not depend on the provider.
 */
kind: ToolKind, 
/**
 * One line describing what it is doing.
 */
summary: string, } | { "type": "contextSize", 
/**
 * Tokens in the context.
 */
tokens: number, } | { "type": "toolFinished", 
/**
 * The tool call that finished.
 */
id: ToolCallId, 
/**
 * Whether it succeeded.
 */
success: boolean, } | { "type": "toolDetail", 
/**
 * The tool call it belongs to.
 */
id: ToolCallId, 
/**
 * The text, in Markdown.
 */
text: string, } | { "type": "permissionRequested", 
/**
 * What it wants to do.
 */
request: PermissionRequest, } | { "type": "permissionCancelled", 
/**
 * The request that was withdrawn.
 */
id: PermissionId, } | { "type": "questionsAsked", 
/**
 * What it asks.
 */
request: QuestionRequest, } | { "type": "questionsCancelled", 
/**
 * The request that was withdrawn.
 */
id: QuestionId, } | { "type": "subagentStarted", 
/**
 * The new subagent.
 */
subagent: Subagent, } | { "type": "subagentFinished", 
/**
 * The subagent that finished.
 */
id: SubagentId, } | { "type": "usage", 
/**
 * The increment, not a running total.
 */
usage: Usage, 
/**
 * How many tokens the model can hold at once, when the provider says so. The context
 * in use is this turn's input.
 */
contextWindow: number | null, } | { "type": "limits", 
/**
 * Every window the provider reported.
 */
limits: Array<UsageLimit>, } | { "type": "promptsRead", 
/**
 * The [`Prompt::id`](crate::Prompt::id) of each one.
 */
ids: Array<number>, } | { "type": "retrying", 
/**
 * What went wrong, when the CLI says it.
 */
reason: string | null, } | { "type": "turnFollows" } | { "type": "turnCompleted" } | { "type": "failed", 
/**
 * Explanation for the user.
 */
message: string, };

export type PermissionRequest = { 
/**
 * Identifier to answer with.
 */
id: PermissionId, 
/**
 * The subagent that asks, or `None` if the main agent does.
 */
subagent: SubagentId | null, 
/**
 * Tool name as the provider calls it.
 */
tool: string, 
/**
 * One line describing the action.
 */
summary: string, 
/**
 * Everything the tool would receive, never shortened: the user must be
 * able to see exactly what they approve.
 */
detail: string, 
/**
 * Whether `detail` shows an edit, with `-` and `+` before the lines it removes and adds. In
 * anything else, such as a command, those marks are part of the text.
 */
shows_diff: boolean, };

export type PermissionDecision = "allow" | "allowAlways" | "deny";

export type QuestionRequest = { 
/**
 * Identifier to answer with.
 */
id: QuestionId, 
/**
 * The subagent that asks, or `None` if the main agent does.
 */
subagent: SubagentId | null, 
/**
 * Whether the agent is paused until it gets an answer. Otherwise it goes on, may even end
 * its turn, and reads the answers as an ordinary message of the user.
 */
blocking: boolean, 
/**
 * What it asks, in order. Never empty.
 */
questions: Array<Question>, };

export type Question = { 
/**
 * A few words that name the topic, if the provider gives them.
 */
header: string | null, 
/**
 * The question itself.
 */
text: string, 
/**
 * Suggested answers. Empty if the agent expects free text.
 */
options: Array<QuestionOption>, 
/**
 * Whether several answers can be chosen.
 */
multiple: boolean, };

export type QuestionOption = { 
/**
 * The answer.
 */
label: string, 
/**
 * What choosing it means, if the provider says so.
 */
description: string | null, };

export type QuestionReply = { "type": "answered", 
/**
 * For each question, in order, the labels chosen and the text written. Empty for a
 * question left without an answer.
 */
answers: Array<Array<string>>, } | { "type": "declined" };

export type Answered = { 
/**
 * The message they were stored as.
 */
messageId: number, 
/**
 * Each question with its answers.
 */
text: string, };

export type PermissionMode = "ask" | "acceptEdits" | "plan";

export type Effort = "low" | "medium" | "high" | "xhigh" | "max";

export type SessionState = "working" | "waiting" | "done";

export type Model = { 
/**
 * Identifier passed back to the driver.
 */
id: ModelId, 
/**
 * Human-readable name.
 */
name: string, 
/**
 * Levels of effort it accepts, a part of [`Capabilities::efforts`]. Empty if it has none.
 */
efforts: Array<Effort>, };

export type Capabilities = { 
/**
 * Earlier conversations can be continued.
 */
resume: boolean, 
/**
 * The agent spawns subagents and reports them.
 */
subagents: boolean, 
/**
 * One running subagent can be stopped without ending the session.
 */
stop_subagents: boolean, 
/**
 * Messages can carry images.
 */
images: boolean, 
/**
 * The agent offers commands the user can call with `/`.
 */
commands: boolean, 
/**
 * The agent can use the tools of Kira.
 */
tools: boolean, 
/**
 * Usage events include a monetary cost.
 */
cost: boolean, 
/**
 * Permission modes the provider can enforce.
 */
permission_modes: Array<PermissionMode>, 
/**
 * Levels of effort the provider accepts in some model. Empty if it has no such setting.
 */
efforts: Array<Effort>, };

export type SlashCommand = { 
/**
 * What follows the `/`.
 */
name: string, 
/**
 * What it does.
 */
description: string, 
/**
 * Placeholder for what may follow it, empty if it takes nothing.
 */
argumentHint: string, };

export type Usage = { 
/**
 * Tokens sent to the model, excluding cached ones.
 */
inputTokens: number, 
/**
 * Tokens generated by the model.
 */
outputTokens: number, 
/**
 * Input tokens served from the provider's cache.
 */
cachedInputTokens: number, 
/**
 * Cost in US dollars. `None` means unknown, which is not the same as free.
 */
costUsd: number | null, };

export type UsageLimit = { 
/**
 * Length of the window in minutes.
 */
windowMinutes: number, 
/**
 * How much of it is used, from 0 to 100.
 */
usedPercent: number, 
/**
 * When the window starts over, in milliseconds since the Unix epoch.
 */
resetsAt: number | null, };

export type ContextUse = { 
/**
 * Tokens the last turn read, which is what the conversation weighs.
 */
tokens: number, 
/**
 * Size of the window, if the provider reported it.
 */
window: number | null, };

export type ProviderLimits = { 
/**
 * The provider.
 */
provider: ProviderId, 
/**
 * Its windows, shortest first.
 */
limits: Array<UsageLimit>, };

export type StatisticsRange = "day" | "week" | "month" | "quarter";

export type Statistics = { 
/**
 * Everything spent.
 */
total: Spent, 
/**
 * Part of the input served from the provider's cache, from 0 to 1. `None` without input.
 */
cachedShare: number | null, 
/**
 * Time the agents worked, in milliseconds. Agents that work together add up.
 */
workedMs: number, 
/**
 * Every period of the range, oldest first, also those without use.
 */
periods: Array<Period>, 
/**
 * What each model spent, most tokens first. Those not named go last.
 */
models: Array<ModelSpent>, 
/**
 * What was spent in each project, most tokens first. Those not named go last.
 */
projects: Array<ProjectSpent>, 
/**
 * The hours of the week with use.
 */
hours: Array<WeekHour>, 
/**
 * How the turns ended.
 */
results: TurnResults, 
/**
 * Skills and MCP tools used most.
 */
extensions: Array<ExtensionUse>, };

export type Spent = { 
/**
 * How many turns.
 */
turns: number, 
/**
 * Their tokens, and the cost of those that reported one.
 */
usage: Usage, 
/**
 * Turns that reported no cost, so it is not the whole cost if there are any.
 */
turnsWithoutCost: number, };

export type Period = { 
/**
 * When it starts, in local time: `YYYY-MM-DD` for a day, `YYYY-MM-DDTHH:00` for an hour.
 */
start: string, 
/**
 * What each model spent; empty if nothing was used.
 */
models: Array<ModelSpent>, };

export type ModelSpent = { 
/**
 * Its provider.
 */
provider: ProviderId, 
/**
 * The model; `None` for the provider's models that are not named.
 */
model: ModelId | null, 
/**
 * What it spent.
 */
spent: Spent, };

export type ProjectSpent = { 
/**
 * The project; `None` for all that are not named.
 */
project: PastProject | null, 
/**
 * What was spent in it.
 */
spent: Spent, };

export type PastProject = { 
/**
 * Its latest name.
 */
name: string, 
/**
 * Its folder.
 */
path: string, };

export type WeekHour = { 
/**
 * Day of the week, 0 for Sunday.
 */
weekday: number, 
/**
 * Hour, from 0 to 23.
 */
hour: number, 
/**
 * What the turns that ended in it spent.
 */
spent: Spent, 
/**
 * Time they took, in milliseconds.
 */
workedMs: number, };

export type TurnResults = { 
/**
 * The agent finished them.
 */
completed: number, 
/**
 * They ended with an error.
 */
failed: number, 
/**
 * They were stopped.
 */
stopped: number, 
/**
 * From before it was recorded.
 */
unknown: number, };

export type Activity = { 
/**
 * Turns of all the days.
 */
total: number, 
/**
 * Days in a row with use until today. A day that has none yet does not break it.
 */
streak: number, 
/**
 * Every day, oldest first.
 */
days: Array<ActivityDay>, };

export type ActivityDay = { 
/**
 * `YYYY-MM-DD`.
 */
date: string, 
/**
 * What the turns that ended in it spent.
 */
spent: Spent, 
/**
 * Time they took, in milliseconds.
 */
workedMs: number, 
/**
 * From 0, without use, to 4, close to the day with the most.
 */
level: number, };

export type ToolKind = { "kind": "builtin" } | { "kind": "skill", 
/**
 * Its name.
 */
name: string, 
/**
 * The plugin that provides it, when the provider says so.
 */
plugin: string | null, } | { "kind": "mcp", 
/**
 * The server.
 */
server: string, 
/**
 * The tool.
 */
tool: string, 
/**
 * The plugin that provides the server, when the provider says so.
 */
plugin: string | null, };

export type ExtensionUse = { 
/**
 * What was used. Never [`ToolKind::Builtin`].
 */
tool: ToolKind, 
/**
 * How many times.
 */
count: number, };

export type ProjectId = string;

export type Project = { 
/**
 * Identifier.
 */
id: ProjectId, 
/**
 * Display name.
 */
name: string, 
/**
 * Folder on disk.
 */
path: string, 
/**
 * Milliseconds since the Unix epoch.
 */
createdAt: number, 
/**
 * Which color identifies it: a number no other project has, and which never changes.
 */
color: number, };

export type SessionRecord = { 
/**
 * Identifier.
 */
id: SessionId, 
/**
 * Project it belongs to.
 */
projectId: ProjectId, 
/**
 * Title shown in the list.
 */
title: string, 
/**
 * Provider that runs it.
 */
provider: ProviderId, 
/**
 * Model in use.
 */
model: ModelId, 
/**
 * How much the agent may do without asking.
 */
permissionMode: PermissionMode, 
/**
 * How much it thinks; `None` leaves the provider's default.
 */
effort: Effort | null, 
/**
 * Where it is in its lifecycle.
 */
state: SessionState, 
/**
 * Project folder or worktree the agent works in.
 */
workingDir: string, 
/**
 * Branch last seen checked out in its folder; `None` without git or with a detached `HEAD`.
 */
branch: string | null, 
/**
 * Value to continue the conversation with the provider.
 */
resumeToken: ResumeToken | null, 
/**
 * Milliseconds since the Unix epoch.
 */
createdAt: number, 
/**
 * Last activity, in milliseconds since the Unix epoch.
 */
updatedAt: number, };

export type SessionCursor = { 
/**
 * `updated_at` of that session.
 */
updatedAt: number, 
/**
 * Its id, to order sessions updated in the same millisecond.
 */
id: SessionId, };

export type SessionFilter = { 
/**
 * Only this project.
 */
projectId: ProjectId | null, 
/**
 * Only titles containing this text.
 */
query: string | null, 
/**
 * Only sessions in one of these states. Empty means any state.
 */
states: Array<SessionState>, 
/**
 * Only sessions after this position.
 */
after: SessionCursor | null, 
/**
 * Page size, at most [`MAX_PAGE`](kira_core::MAX_PAGE). Zero means the maximum.
 */
limit: number, };

export type SessionCounts = { 
/**
 * Those that need the user.
 */
waiting: number, 
/**
 * Those whose agent is working.
 */
working: number, 
/**
 * Those whose last turn finished.
 */
done: number, };

export type StoredMessage = { 
/**
 * Increases with time, so it also pages through history.
 */
id: number, 
/**
 * Author and text.
 */
message: Message, 
/**
 * The guest agent it was for or came from; `None` for the session's own.
 */
agent: ProviderId | null, 
/**
 * The agents it mentions that were given no task by the end of the turn.
 */
notStarted: Array<ProviderId>, 
/**
 * Milliseconds since the Unix epoch.
 */
createdAt: number, };

export type TaskState = "working" | "done" | "failed" | "cancelled" | "interrupted";

export type TaskSummary = { 
/**
 * Which one.
 */
id: number, 
/**
 * The latest message of the session when it started, so the chat shows it after that one. 0
 * if there was none.
 */
messageId: number, 
/**
 * What it is, in a few words.
 */
title: string, 
/**
 * The agent that does it.
 */
agent: ProviderId, 
/**
 * How far it got.
 */
state: TaskState, 
/**
 * Why it failed.
 */
error: string | null, 
/**
 * The branch with its work, if it has one.
 */
branch: string | null, };

export type WorkingTask = { 
/**
 * Which one.
 */
id: number, 
/**
 * The session whose agent gave it.
 */
sessionId: SessionId, 
/**
 * What it is, in a few words.
 */
title: string, 
/**
 * The agent that does it.
 */
agent: ProviderId, };

export type MessageMatch = { 
/**
 * The latest message that contains it. Also pages through the matches.
 */
messageId: number, 
/**
 * The session.
 */
sessionId: SessionId, 
/**
 * Its title.
 */
title: string, 
/**
 * The project it belongs to.
 */
projectId: ProjectId, 
/**
 * The part of the message around the text.
 */
fragment: Fragment, };

export type Fragment = { 
/**
 * What comes before.
 */
before: string, 
/**
 * The text as the message has it.
 */
found: string, 
/**
 * What comes after.
 */
after: string, };

export type RestorePoint = { 
/**
 * Increases with time.
 */
id: number, 
/**
 * Message it was saved before, or `None` if it was saved before a
 * restore.
 */
messageId: number | null, 
/**
 * The snapshot in git.
 */
commit: string, 
/**
 * Milliseconds since the Unix epoch.
 */
createdAt: number, };

export type TurnExtensions = { 
/**
 * The user's message that started the turn.
 */
messageId: number, 
/**
 * Skills and MCP tools, most used first.
 */
uses: Array<ExtensionUse>, };

export type Theme = "light" | "dark" | "system";

export type Locale = "en" | "es";

export type InterfaceFont = "manrope" | "inter" | "geist";

export type CodeFont = "cascadiaCode" | "jetBrainsMono" | "geistMono";

export type HeadingFont = "spaceGrotesk" | "cascadiaCode" | "manrope" | "inter" | "geist";

export type FontSize = "small" | "medium" | "large" | "extraLarge";

export type HeatmapPalette = "green" | "blue" | "purple" | "orange";

export type Tint = "neutral" | "rose" | "coral" | "sand" | "lime" | "green" | "teal" | "blue" | "indigo" | "lavender" | "plum";

export type AgentModel = { 
/**
 * Model of that agent.
 */
model: ModelId, 
/**
 * How much it thinks. `None` leaves it to the provider.
 */
effort: Effort | null, };

export type Settings = { 
/**
 * Notify when a session finishes or needs approval, and about new issues
 * and pull requests.
 */
notifications: boolean, 
/**
 * Look for new issues and pull requests every minute.
 */
githubCheck: boolean, 
/**
 * Let the agent of a new session write its title.
 */
generateTitles: boolean, 
/**
 * Editor to open projects in, if one was chosen.
 */
editor: string | null, 
/**
 * Colors of the interface.
 */
theme: Theme, 
/**
 * Color that tints the interface.
 */
tint: Tint, 
/**
 * How much of that color it gets, as a percentage of the designed amount.
 */
tintStrength: number, 
/**
 * Typeface of the interface text.
 */
interfaceFont: InterfaceFont, 
/**
 * Typeface of code and the terminal.
 */
codeFont: CodeFont, 
/**
 * Typeface of headings.
 */
headingFont: HeadingFont, 
/**
 * Size of the interface text.
 */
fontSize: FontSize, 
/**
 * Colors of the contribution heatmap.
 */
heatmapPalette: HeatmapPalette, 
/**
 * Chosen language. `None` follows the system.
 */
locale: Locale | null, 
/**
 * Provider of `session_model`.
 */
sessionProvider: ProviderId | null, 
/**
 * Model new sessions start with, if one was chosen.
 */
sessionModel: ModelId | null, 
/**
 * Permission mode new sessions start with.
 */
sessionPermissionMode: PermissionMode, 
/**
 * Effort new sessions of `session_provider` start with. `None` leaves
 * it to the provider.
 */
sessionEffort: Effort | null, 
/**
 * Agents not offered for new sessions. The sessions they already have
 * stay and can go on.
 */
disabledAgents: Array<ProviderId>, 
/**
 * What each agent uses when it helps in another agent's session. One not
 * listed was never chosen.
 */
agentModels: { [key in ProviderId]: AgentModel }, 
/**
 * Speech model dictation uses.
 */
dictationModel: DictationModel, 
/**
 * Language dictation listens for, if its model lets it be chosen.
 */
dictationLanguage: DictationLanguage, 
/**
 * Onboarding was completed, so it is not shown again.
 */
onboarded: boolean, };

export type Editor = { 
/**
 * Identifier to open it with.
 */
id: string, 
/**
 * Display name.
 */
name: string, };

export type News = { 
/**
 * New issues.
 */
issues: Array<Issue>, 
/**
 * New pull requests.
 */
pullRequests: Array<PullRequest>, 
/**
 * The user's open pull requests whose checks just finished.
 */
finishedChecks: Array<FinishedChecks>, };

export type GhState = "missing" | "signedOut" | "signedIn";

export type Tools = { 
/**
 * `git` can be run.
 */
git: boolean, 
/**
 * The GitHub CLI.
 */
gh: GhState, };

export type FinishedChecks = { 
/**
 * The pull request.
 */
pullRequest: PullRequest, 
/**
 * Every check passed; otherwise at least one failed.
 */
passed: boolean, };

export type SessionUpdate = { 
/**
 * Session that changed.
 */
sessionId: SessionId, 
/**
 * What changed.
 */
change: Change, };

export type Change = { "kind": "created" } | { "kind": "state", 
/**
 * The new state.
 */
state: SessionState, } | { "kind": "branch" } | { "kind": "title" } | { "kind": "event", 
/**
 * What it did.
 */
event: AgentEvent, } | { "kind": "extensions", 
/**
 * What it used.
 */
extensions: TurnExtensions, } | { "kind": "task", 
/**
 * The task as it is now.
 */
task: TaskSummary, } | { "kind": "notStarted", 
/**
 * The message.
 */
messageId: number, 
/**
 * Those agents.
 */
agents: Array<ProviderId>, };

export type RunningSubagent = { 
/**
 * Which one.
 */
subagent: Subagent, 
/**
 * How long it has been running.
 */
elapsed: { secs: number, nanos: number }, };

export type Finding = { 
/**
 * Path of the file, as the reviewer wrote it.
 */
path: string, 
/**
 * First line.
 */
line: number, 
/**
 * Last line; never before the first.
 */
endLine: number, 
/**
 * The lines are removed ones, numbered as in the old file.
 */
removed: boolean, 
/**
 * What is wrong.
 */
comment: string, };

export type Review = { 
/**
 * The problems, as the reviewer ordered them.
 */
findings: Array<Finding>, 
/**
 * The changes were too long, so the reviewer was not given all of them.
 */
partial: boolean, };

export type Overlap = { 
/**
 * The other session, the latest one in its folder.
 */
session: SessionId, 
/**
 * Its title.
 */
title: string, 
/**
 * The files, from the top of the repository. Never empty.
 */
files: Array<string>, };

export type Workspace = "projectFolder" | "newWorktree";

export type LeftoverWorktree = { 
/**
 * Its folder.
 */
path: string, 
/**
 * Its branch, or its folder's name when it has none.
 */
name: string, 
/**
 * Name of the folder of the repository it belongs to, if it can be read.
 */
project: string | null, 
/**
 * Space its files take, in bytes.
 */
size: number, 
/**
 * What deleting it would lose.
 */
state: LeftoverState, };

export type LeftoverState = "clean" | "unsaved" | "unknown";

export type Status = { 
/**
 * Checked out branch, or `None` when on a detached commit.
 */
branch: string | null, 
/**
 * Files that differ from the last commit.
 */
changes: Array<FileChange>, 
/**
 * There are more changes than the ones listed.
 */
truncated: boolean, 
/**
 * The branch has at least one commit.
 */
hasCommits: boolean, 
/**
 * The remote branch this one tracks, such as `origin/main`; `None` if it
 * was never published.
 */
upstream: string | null, 
/**
 * Commits here that the upstream lacks. Zero without an upstream.
 */
ahead: number, 
/**
 * Commits in the upstream that are not here, as of the last fetch. Zero
 * without an upstream.
 */
behind: number, };

export type FileChange = { 
/**
 * Path from the top of the working tree.
 */
path: string, 
/**
 * Previous path of a renamed file.
 */
oldPath: string | null, 
/**
 * What happened to it.
 */
kind: ChangeKind, 
/**
 * Lines added, unknown for binary or very large files.
 */
added: number | null, 
/**
 * Lines removed, unknown for binary or very large files.
 */
removed: number | null, };

export type ChangeKind = "added" | "modified" | "deleted" | "renamed" | "untracked" | "conflicted";

export type Diff = { 
/**
 * The patch text.
 */
text: string, 
/**
 * The end was left out because it was too long.
 */
truncated: boolean, };

export type Selection = "all" | { "files": Array<string> };

export type Branch = { 
/**
 * Its name.
 */
name: string, 
/**
 * It is checked out in this working tree.
 */
current: boolean, };

export type Worktree = { 
/**
 * Its folder.
 */
path: string, 
/**
 * Checked out branch, if not detached.
 */
branch: string | null, 
/**
 * The original folder, which cannot be removed.
 */
main: boolean, };

export type Removal = "safe" | "discardChanges";

export type UploadPreview = { 
/**
 * Paths, leaving out what `.gitignore` excludes.
 */
files: Array<string>, 
/**
 * There are more than the ones listed.
 */
truncated: boolean, };

export type Visibility = "private" | "public";

export type NewRepository = { 
/**
 * Its page.
 */
url: string, 
/**
 * What is left to type to upload the project, for who prefers a terminal.
 */
commands: Array<string>, };

export type RemoteRepository = { 
/**
 * `owner/name`.
 */
fullName: string, 
/**
 * Short description, if any.
 */
description: string | null, 
/**
 * Keywords.
 */
topics: Array<string>, 
/**
 * Page on GitHub.
 */
url: string, 
/**
 * Website set on the repository.
 */
homepage: string | null, 
/**
 * Only visible to invited people.
 */
private: boolean, 
/**
 * Copied from another repository.
 */
fork: boolean, 
/**
 * Read-only.
 */
archived: boolean, 
/**
 * Main programming language.
 */
language: string | null, 
/**
 * `None` while it has no commits.
 */
defaultBranch: string | null, 
/**
 * Last push, in RFC 3339.
 */
pushedAt: string | null, 
/**
 * Open issues.
 */
openIssues: number, 
/**
 * Open pull requests.
 */
openPullRequests: number, };

export type Profile = { 
/**
 * Their account name.
 */
login: string, 
/**
 * Their display name, if they set one.
 */
name: string | null, 
/**
 * Their description, if they wrote one.
 */
bio: string | null, };

export type Contributions = { 
/**
 * Over the whole year.
 */
total: number, 
/**
 * Every day of the year, oldest first.
 */
days: Array<ContributionDay>, };

export type ContributionDay = { 
/**
 * `YYYY-MM-DD`.
 */
date: string, 
/**
 * Commits, issues, pull requests and reviews that day.
 */
count: number, 
/**
 * From 0 (none) to 4 (most), relative to the user's own year, as GitHub
 * shades it.
 */
level: number, };

export type Filter = "open" | "closed" | "all";

export type ItemState = "open" | "closed" | "merged";

export type ItemKind = "issue" | "pullRequest";

export type Label = { 
/**
 * Its text.
 */
name: string, 
/**
 * Hex color without `#`, as set on GitHub.
 */
color: string, };

export type Issue = { 
/**
 * Number in the repository.
 */
number: number, 
/**
 * Title.
 */
title: string, 
/**
 * State.
 */
state: ItemState, 
/**
 * Who opened it, unless the account was deleted.
 */
author: string | null, 
/**
 * Labels.
 */
labels: Array<Label>, 
/**
 * Last activity, in RFC 3339.
 */
updatedAt: string, 
/**
 * Page on GitHub.
 */
url: string, };

export type IssueDetail = { 
/**
 * Markdown description.
 */
body: string, 
/**
 * Latest comments, oldest first.
 */
comments: Array<Comment>, 
/**
 * Number in the repository.
 */
number: number, 
/**
 * Title.
 */
title: string, 
/**
 * State.
 */
state: ItemState, 
/**
 * Who opened it, unless the account was deleted.
 */
author: string | null, 
/**
 * Labels.
 */
labels: Array<Label>, 
/**
 * Last activity, in RFC 3339.
 */
updatedAt: string, 
/**
 * Page on GitHub.
 */
url: string, };

export type Comment = { 
/**
 * Who wrote it.
 */
author: string | null, 
/**
 * Markdown text.
 */
body: string, 
/**
 * When, in RFC 3339.
 */
createdAt: string, };

export type PullRequest = { 
/**
 * Not ready for review.
 */
isDraft: boolean, 
/**
 * Branch with the changes.
 */
headRefName: string, 
/**
 * Branch they would be merged into.
 */
baseRefName: string, 
/**
 * Latest commit of the changes. Merging requires it.
 */
headCommit: string, 
/**
 * Number in the repository.
 */
number: number, 
/**
 * Title.
 */
title: string, 
/**
 * State.
 */
state: ItemState, 
/**
 * Who opened it, unless the account was deleted.
 */
author: string | null, 
/**
 * Labels.
 */
labels: Array<Label>, 
/**
 * Last activity, in RFC 3339.
 */
updatedAt: string, 
/**
 * Page on GitHub.
 */
url: string, };

export type PullRequestDetail = { 
/**
 * Markdown description.
 */
body: string, 
/**
 * Latest comments, oldest first.
 */
comments: Array<Comment>, 
/**
 * Lines added.
 */
additions: number, 
/**
 * Lines removed.
 */
deletions: number, 
/**
 * CI results of the latest commit.
 */
checks: Array<Check>, 
/**
 * Someone reviewed it, so it may have comments on its lines.
 */
reviewed: boolean, 
/**
 * Not ready for review.
 */
isDraft: boolean, 
/**
 * Branch with the changes.
 */
headRefName: string, 
/**
 * Branch they would be merged into.
 */
baseRefName: string, 
/**
 * Latest commit of the changes. Merging requires it.
 */
headCommit: string, 
/**
 * Number in the repository.
 */
number: number, 
/**
 * Title.
 */
title: string, 
/**
 * State.
 */
state: ItemState, 
/**
 * Who opened it, unless the account was deleted.
 */
author: string | null, 
/**
 * Labels.
 */
labels: Array<Label>, 
/**
 * Last activity, in RFC 3339.
 */
updatedAt: string, 
/**
 * Page on GitHub.
 */
url: string, };

export type Check = { 
/**
 * Its name.
 */
name: string, 
/**
 * How it went.
 */
result: CheckResult, };

export type CheckResult = "passed" | "failed" | "pending";

export type MergeMethod = "merge" | "squash" | "rebase";

export type NewPullRequest = { 
/**
 * Branch with the changes. It must already be pushed.
 */
head: string, 
/**
 * Branch the changes would be merged into.
 */
base: string, 
/**
 * Title.
 */
title: string, 
/**
 * Markdown description.
 */
body: string, 
/**
 * Open it as not ready for review.
 */
draft: boolean, };

export type RunState = "queued" | "running" | "passed" | "failed" | "cancelled" | "skipped";

export type WorkflowRun = { 
/**
 * Identifier used to view, re-run or cancel it.
 */
id: number, 
/**
 * What it ran for, usually a commit or pull request title.
 */
title: string, 
/**
 * Name of the workflow.
 */
workflow: string, 
/**
 * Branch it ran on.
 */
branch: string, 
/**
 * What triggered it, such as `push`.
 */
event: string, 
/**
 * Where it stands.
 */
state: RunState, 
/**
 * When it started, in RFC 3339.
 */
startedAt: string, 
/**
 * Last change, in RFC 3339. Once finished, this is when it ended.
 */
updatedAt: string, 
/**
 * Page on GitHub.
 */
url: string, };

export type RunDetail = { 
/**
 * Its jobs.
 */
jobs: Array<Job>, 
/**
 * Identifier used to view, re-run or cancel it.
 */
id: number, 
/**
 * What it ran for, usually a commit or pull request title.
 */
title: string, 
/**
 * Name of the workflow.
 */
workflow: string, 
/**
 * Branch it ran on.
 */
branch: string, 
/**
 * What triggered it, such as `push`.
 */
event: string, 
/**
 * Where it stands.
 */
state: RunState, 
/**
 * When it started, in RFC 3339.
 */
startedAt: string, 
/**
 * Last change, in RFC 3339. Once finished, this is when it ended.
 */
updatedAt: string, 
/**
 * Page on GitHub.
 */
url: string, };

export type Job = { 
/**
 * Its name.
 */
name: string, 
/**
 * Where it stands.
 */
state: RunState, 
/**
 * Its steps, in order.
 */
steps: Array<Step>, };

export type Step = { 
/**
 * Its name.
 */
name: string, 
/**
 * Where it stands.
 */
state: RunState, };

export type Log = { 
/**
 * The text.
 */
text: string, 
/**
 * The beginning was left out because it was too long.
 */
truncated: boolean, };

export type Feedback = { 
/**
 * Checks of the latest commit that did not pass.
 */
failures: Array<FailedCheck>, 
/**
 * General comments and reviews, oldest first.
 */
comments: Array<FeedbackComment>, 
/**
 * Conversations on lines that nobody marked as resolved.
 */
threads: Array<ReviewThread>, 
/**
 * There was more than what fits: the oldest comments were left out.
 */
truncated: boolean, };

export type FailedCheck = { 
/**
 * Its name.
 */
name: string, 
/**
 * Where to read more about it.
 */
url: string | null, 
/**
 * The output of its failed steps. Only GitHub Actions has it, once the
 * job has finished and until it expires.
 */
log: Log | null, };

export type FeedbackComment = { 
/**
 * Who wrote it, unless the account was deleted.
 */
author: string | null, 
/**
 * It was written by an app, not by a person.
 */
bot: boolean, 
/**
 * Markdown text.
 */
body: string, 
/**
 * When, in RFC 3339.
 */
createdAt: string, };

export type ReviewThread = { 
/**
 * The file.
 */
path: string, 
/**
 * The line, unless the conversation is about the whole file. If the code
 * changed since, the one it had then.
 */
line: number | null, 
/**
 * The code changed since.
 */
outdated: boolean, 
/**
 * What was said, oldest first. Never empty.
 */
comments: Array<FeedbackComment>, };

export type Rerun = "all" | "failed";

export type Size = { 
/**
 * Lines.
 */
rows: number, 
/**
 * Columns.
 */
cols: number, };

export type ModelStatus = { 
/**
 * Which one.
 */
model: DictationModel, 
/**
 * The user can choose the language, instead of it always being detected.
 */
choosesLanguage: boolean, 
/**
 * Ready to dictate.
 */
installed: boolean, 
/**
 * Size of the download in bytes.
 */
size: number, };

export type ModelProgress = { 
/**
 * Bytes received.
 */
downloaded: number, 
/**
 * Bytes expected.
 */
total: number, };

export type DictationLanguage = "english" | "spanish" | "auto";

export type DictationModel = "parakeet" | "whisper";

export type DictationEvent = { "type": "phrase", 
/**
 * Its text, to be added to what was already written.
 */
text: string, } | { "type": "failed", 
/**
 * Why.
 */
message: string, } | { "type": "finished" };
