import { CircleXIcon, GitBranchIcon, PencilIcon, RotateCcwIcon, SparklesIcon } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";

import { CommentForm } from "#components/comment-form";
import { Markdown } from "#components/markdown";
import { github } from "@kira/ipc";
import type { GitHubTarget, IssueDetail, ProjectId, PullRequestDetail, Workspace } from "@kira/ipc";
import { Badge } from "@kira/ui/components/badge";
import { Button } from "@kira/ui/components/button";

import { MergeDialog } from "../panel/pull-request/merge-dialog";
import { useText } from "../preferences/store";
import { useOpenSession } from "../sessions/navigation";
import { fixChecks } from "./fix-checks";
import { IssueDialog } from "./issue-dialog";
import { ItemDetailSkeleton } from "./skeletons";
import { startIssueSession } from "./start-session";
import type { Kind } from "./use-github-list";

type Detail = IssueDetail | PullRequestDetail;

/**
 * One issue or pull request with its description and comments, and what can be done to it: comment,
 * close, reopen, edit an issue, and ask the AI to resolve an open issue or to fix the failed checks of
 * an open pull request. Mount it with a `key` per item.
 */
export function ItemDetail({
  dir,
  projectId,
  kind,
  number,
  onChanged,
}: {
  dir: string;
  projectId: ProjectId;
  kind: Kind;
  number: number;
  /** Something changed, so the list reads again. */
  onChanged: () => void;
}) {
  const t = useText();
  const open = useOpenSession();
  const target = useMemo((): GitHubTarget => ({ kind: "folder", path: dir }), [dir]);
  const itemKind = kind === "issues" ? "issue" : "pullRequest";
  const [detail, setDetail] = useState<Detail | null>(null);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState<string | null>(null);
  const [editing, setEditing] = useState(false);

  const read = useCallback(
    () => (kind === "issues" ? github.issue(target, number) : github.pullRequest(target, number)),
    [kind, target, number],
  );
  const reload = useCallback(async () => {
    setDetail(await read());
    onChanged();
  }, [read, onChanged]);

  useEffect(() => {
    let current = true;
    read().then(
      (found) => {
        if (current) {
          setDetail(found);
        }
        return undefined;
      },
      (error: unknown) => {
        console.error(error);
        if (current) {
          setFailed(t("panel.pr.failed"));
        }
      },
    );
    return () => {
      current = false;
    };
  }, [read, t]);

  const run = useCallback(
    async (action: () => Promise<void>) => {
      setBusy(true);
      setFailed(null);
      try {
        await action();
      } catch (error) {
        console.error(error);
        // The words of GitHub or of the worktree say why it did not work.
        setFailed((error as { message?: string } | null)?.message ?? t("panel.pr.failed"));
      } finally {
        setBusy(false);
      }
    },
    [t],
  );
  const change = useCallback(
    (action: "close" | "reopen") =>
      void run(async () => {
        await github[action](target, itemKind, number);
        await reload();
      }),
    [run, target, itemKind, number, reload],
  );
  const start = useCallback(
    (workspace: Workspace | null) =>
      void run(() =>
        startIssueSession(projectId, number, workspace, t("github.resolve.prompt"), open),
      ),
    [run, projectId, number, t, open],
  );
  const fix = useCallback(
    () => void run(() => fixChecks(projectId, dir, number, open)),
    [run, projectId, dir, number, open],
  );
  const closeEditor = useCallback(() => setEditing(false), []);
  const edited = useCallback(() => void reload(), [reload]);

  if (!detail) {
    return failed ? (
      <p role="alert" className="text-sm text-destructive">
        {failed}
      </p>
    ) : (
      <ItemDetailSkeleton />
    );
  }
  const isOpen = detail.state === "open";
  return (
    <article className="flex max-w-3xl flex-col gap-3">
      <h2 className="font-heading text-lg font-semibold break-words">
        <span className="text-muted-foreground">#{detail.number}</span> {detail.title}
      </h2>
      <div className="flex flex-wrap items-center gap-2">
        <Badge variant={detail.state === "merged" ? "default" : "secondary"}>
          {t(`panel.pr.state.${detail.state}`)}
        </Badge>
        {"isDraft" in detail && detail.isDraft && (
          <Badge variant="outline">{t("panel.pr.draft")}</Badge>
        )}
        {detail.labels.map((label) => (
          <Badge key={label.name} variant="outline">
            {label.name}
          </Badge>
        ))}
        <span className="text-xs text-muted-foreground">
          {detail.author ?? t("panel.pr.unknownAuthor")}
        </span>
      </div>
      <div className="flex flex-wrap gap-2">
        {kind === "issues" && isOpen && (
          <>
            <Button size="sm" disabled={busy} onClick={() => start(null)}>
              <SparklesIcon />
              {t("github.resolve")}
            </Button>
            <Button
              variant="outline"
              size="sm"
              disabled={busy}
              onClick={() => start("newWorktree")}
            >
              <GitBranchIcon />
              {t("github.resolve.worktree")}
            </Button>
          </>
        )}
        {isOpen && "checks" in detail && detail.checks.some((item) => item.result === "failed") && (
          <Button size="sm" disabled={busy} onClick={fix}>
            <SparklesIcon />
            {t("github.fix")}
          </Button>
        )}
        {kind === "issues" && (
          <Button variant="outline" size="sm" onClick={() => setEditing(true)}>
            <PencilIcon />
            {t("github.edit")}
          </Button>
        )}
        {kind === "pulls" && isOpen && "isDraft" in detail && !detail.isDraft && (
          <MergeDialog target={target} pullRequest={detail} onDone={reload} />
        )}
        {isOpen && (
          <Button variant="outline" size="sm" disabled={busy} onClick={() => change("close")}>
            <CircleXIcon />
            {t("panel.pr.close")}
          </Button>
        )}
        {detail.state === "closed" && (
          <Button variant="outline" size="sm" disabled={busy} onClick={() => change("reopen")}>
            <RotateCcwIcon />
            {t("panel.pr.reopen")}
          </Button>
        )}
      </div>
      {failed && (
        <p role="alert" className="text-sm text-destructive">
          {failed}
        </p>
      )}
      {detail.body.trim() !== "" && (
        <div className="text-sm">
          <Markdown text={detail.body} html />
        </div>
      )}
      {detail.comments.length > 0 && (
        <ul aria-label={t("panel.pr.comments")} className="flex flex-col gap-2">
          {detail.comments.map((comment) => (
            <li key={`${comment.createdAt}-${comment.author}`} className="rounded-md border p-3">
              <p className="mb-1 text-xs font-medium">
                {comment.author ?? t("panel.pr.unknownAuthor")}
              </p>
              <div className="text-sm">
                <Markdown text={comment.body} html />
              </div>
            </li>
          ))}
        </ul>
      )}
      <CommentForm target={target} kind={itemKind} number={number} onDone={reload} />
      {kind === "issues" && (
        <IssueDialog
          open={editing}
          target={target}
          editing={{ number, title: detail.title, body: detail.body }}
          onClose={closeEditor}
          onDone={edited}
        />
      )}
    </article>
  );
}
