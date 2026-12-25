import { MessageSquareIcon, TriangleAlertIcon } from "lucide-react";
import { useCallback, useMemo, useState } from "react";

import type { FileChange, Selection } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import { Checkbox } from "@kira/ui/components/checkbox";

import { useText } from "../preferences/store";
import { useLive } from "../sessions/live";
import { CommitForm } from "./commit-form";
import { useDiff } from "./diff-store";
import { Overlaps } from "./overlaps";
import { ReviewAgents } from "./review-agents";
import { ReviewBar } from "./review-bar";
import { useReview } from "./review-store";
import { PanelSection } from "./section";

const letters = {
  added: "A",
  modified: "M",
  deleted: "D",
  renamed: "R",
  untracked: "U",
  conflicted: "!",
} as const;

/** What a commit takes: everything when nothing is left out, else the chosen files. */
function selectionOf(changes: FileChange[], included: FileChange[]): Selection {
  if (included.length === changes.length) {
    return "all";
  }
  // A rename needs both of its paths.
  return {
    files: included.flatMap((change) =>
      change.oldPath ? [change.oldPath, change.path] : [change.path],
    ),
  };
}

/**
 * The files that differ from the last commit, with their lines. One can be opened to see its diff
 * over the messages, which have the room the panel lacks; the checked ones are what the commit
 * below takes.
 */
export function ChangesSection() {
  const t = useText();
  const session = useLive((state) => state.session);
  const changes = useLive((state) => state.changes);
  const truncated = useLive((state) => state.truncated);
  const openPath = useDiff((state) => state.shown?.path);
  const showDiff = useDiff((state) => state.show);
  const comments = useReview((state) => (session ? state.comments[session.id] : undefined));
  // Files with comments that wait to be sent, unfinished ones included.
  const commented = useMemo(
    () => new Set(comments?.filter((item) => item.body || item.draft).map((item) => item.path)),
    [comments],
  );
  const overlaps = useLive((state) => state.overlaps);
  const overlapped = useMemo(() => new Set(overlaps.flatMap((item) => item.files)), [overlaps]);
  // Files left out, so a file that appears is included by default.
  const [excluded, setExcluded] = useState<ReadonlySet<string>>(new Set());

  const included = useMemo(
    () => changes.filter((change) => !excluded.has(change.path)),
    [changes, excluded],
  );
  const selection = useMemo(() => selectionOf(changes, included), [changes, included]);
  const toggle = useCallback((path: string, checked: boolean) => {
    setExcluded((current) => {
      const next = new Set(current);
      if (checked) {
        next.delete(path);
      } else {
        next.add(path);
      }
      return next;
    });
  }, []);
  const toggleAll = useCallback(
    (checked: boolean) => setExcluded(checked ? new Set() : new Set(changes.map((c) => c.path))),
    [changes],
  );

  if (!session) {
    return null;
  }
  return (
    <PanelSection title={t("panel.changes")}>
      {changes.length === 0 ? (
        <p className="text-xs text-muted-foreground">{t("panel.changes.none")}</p>
      ) : (
        <>
          <label className="flex items-center gap-2 px-1.5 text-xs text-muted-foreground">
            <Checkbox
              checked={included.length === changes.length}
              indeterminate={included.length > 0 && included.length < changes.length}
              onCheckedChange={toggleAll}
            />
            {t("panel.changes.selectAll")}
          </label>
          <ul className="flex flex-col">
            {changes.map((change) => (
              <li key={change.path} className="flex items-center gap-1">
                <Checkbox
                  className="ml-1.5"
                  aria-label={t("panel.changes.include", { path: change.path })}
                  checked={!excluded.has(change.path)}
                  onCheckedChange={(checked) => toggle(change.path, checked)}
                />
                <Button
                  variant={change.path === openPath ? "secondary" : "ghost"}
                  size="sm"
                  aria-current={change.path === openPath}
                  className="h-auto min-w-0 flex-1 justify-start gap-2 px-1.5 py-1 text-xs font-normal"
                  onClick={() => showDiff(session.id, change.path)}
                >
                  <span
                    title={t(`panel.kind.${change.kind}`)}
                    className="w-3 shrink-0 text-center font-mono text-muted-foreground"
                  >
                    {letters[change.kind]}
                  </span>
                  <span className="min-w-0 flex-1 truncate text-left">{change.path}</span>
                  {overlapped.has(change.path) && (
                    <TriangleAlertIcon
                      aria-label={t("panel.overlap.file")}
                      className="text-warning"
                    />
                  )}
                  {commented.has(change.path) && (
                    <MessageSquareIcon aria-label={t("review.commented")} />
                  )}
                  {change.added !== null && <span className="text-success">+{change.added}</span>}
                  {change.removed !== null && (
                    <span className="text-destructive">−{change.removed}</span>
                  )}
                </Button>
              </li>
            ))}
          </ul>
        </>
      )}
      <Overlaps />
      {truncated && <p className="text-xs text-warning">{t("panel.changes.truncated")}</p>}
      {changes.length > 0 && <ReviewAgents session={session} />}
      <ReviewBar session={session.id} />
      {changes.length > 0 && (
        <CommitForm dir={session.workingDir} selection={selection} count={included.length} />
      )}
    </PanelSection>
  );
}
