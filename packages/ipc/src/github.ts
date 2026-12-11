import { Channel, invoke } from "@tauri-apps/api/core";

import type {
  CommitSummary,
  Filter,
  GitHubTarget,
  Issue,
  IssueDetail,
  ItemKind,
  Log,
  MergeMethod,
  NewRepository,
  News,
  Page,
  Project,
  PullRequest,
  PullRequestDetail,
  RemoteRepository,
  Rerun,
  RunDetail,
  Visibility,
  WorkflowRun,
} from "./bindings";

/** GitHub, for a local project or any repository of the account. */
export const github = {
  /**
   * Looks every minute for issues and pull requests opened in the project at
   * `dir`, while the setting is on. Watching another one replaces it.
   */
  watch: (dir: string, onNews: (news: News) => void) => {
    const channel = new Channel<News>();
    channel.onmessage = onNews;
    return invoke<void>("watch_github", { dir, channel });
  },
  unwatch: () => invoke<void>("unwatch_github"),
  check: (target: GitHubTarget) => invoke<void>("github_check", { target }),
  fullName: (target: GitHubTarget) => invoke<string>("github_full_name", { target }),
  repositories: (search: string, after: string | null, limit: number) =>
    invoke<Page<RemoteRepository, string>>("github_repositories", { search, after, limit }),
  /** Clones into a new folder inside `parent` and adds it as a project. */
  clone: (name: string, parent: string) => invoke<Project>("github_clone", { name, parent }),
  createRepository: (dir: string, name: string, visibility: Visibility, connect: boolean) =>
    invoke<NewRepository>("github_create_repository", { dir, name, visibility, connect }),
  /** Only after the user typed the repository's name to confirm. */
  deleteRepository: (target: GitHubTarget, typedName: string) =>
    invoke<void>("github_delete_repository", { target, typedName }),
  commits: (target: GitHubTarget, after: string | null, limit: number) =>
    invoke<Page<CommitSummary, string>>("github_commits", { target, after, limit }),
  issues: (target: GitHubTarget, filter: Filter, after: number | null, limit: number) =>
    invoke<Page<Issue, number>>("github_issues", { target, filter, after, limit }),
  issue: (target: GitHubTarget, number: number) =>
    invoke<IssueDetail>("github_issue", { target, number }),
  /** Resolves to the new issue's number. */
  createIssue: (target: GitHubTarget, title: string, body: string) =>
    invoke<number>("github_create_issue", { target, title, body }),
  /** `null` keeps the current title or description. */
  editIssue: (target: GitHubTarget, number: number, title: string | null, body: string | null) =>
    invoke<void>("github_edit_issue", { target, number, title, body }),
  pullRequests: (target: GitHubTarget, filter: Filter, after: number | null, limit: number) =>
    invoke<Page<PullRequest, number>>("github_pull_requests", { target, filter, after, limit }),
  pullRequest: (target: GitHubTarget, number: number) =>
    invoke<PullRequestDetail>("github_pull_request", { target, number }),
  /** Only after the user confirmed it. `reviewedCommit` is the `headCommit` they saw. */
  merge: (target: GitHubTarget, number: number, method: MergeMethod, reviewedCommit: string) =>
    invoke<void>("github_merge", { target, number, method, reviewedCommit }),
  comment: (target: GitHubTarget, kind: ItemKind, number: number, body: string) =>
    invoke<void>("github_comment", { target, kind, number, body }),
  close: (target: GitHubTarget, kind: ItemKind, number: number) =>
    invoke<void>("github_close", { target, kind, number }),
  reopen: (target: GitHubTarget, kind: ItemKind, number: number) =>
    invoke<void>("github_reopen", { target, kind, number }),
  runs: (target: GitHubTarget, after: number | null, limit: number) =>
    invoke<Page<WorkflowRun, number>>("github_runs", { target, after, limit }),
  run: (target: GitHubTarget, id: number) => invoke<RunDetail>("github_run", { target, id }),
  failedLog: (target: GitHubTarget, id: number) => invoke<Log>("github_failed_log", { target, id }),
  rerun: (target: GitHubTarget, id: number, jobs: Rerun) =>
    invoke<void>("github_rerun", { target, id, jobs }),
  cancelRun: (target: GitHubTarget, id: number) =>
    invoke<void>("github_cancel_run", { target, id }),
};
