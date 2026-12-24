import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { ReactNode } from "react";
import { Diff, Hunk, parseDiff } from "react-diff-view";

import { git } from "@kira/ipc";
import type { Diff as DiffText, FileChange, SessionId } from "@kira/ipc";

import { useText } from "../preferences/store";
import { isCurrent, linesOf, rangeOf } from "./code-range";
import type { DiffLine } from "./code-range";
import { ReviewCommentCard } from "./review-comment";
import { useReview } from "./review-store";
import type { ReviewComment } from "./review-store";
import { SelectedCodeButton } from "./selected-code-button";
import { useLineSelection } from "./use-line-selection";

import "react-diff-view/style/index.css";

/**
 * The diff of one changed file, whose lines can be commented on. Loaded on first use, with its
 * library and its styles.
 */
export default function DiffView({
  session,
  dir,
  change,
}: {
  session: SessionId;
  dir: string;
  change: FileChange;
}) {
  const t = useText();
  const [diff, setDiff] = useState<DiffText | null>(null);
  const table = useRef<HTMLDivElement>(null);
  const sessionComments = useReview((state) => state.comments[session]);
  const start = useReview((state) => state.start);
  const path = change.path;

  useEffect(() => {
    let current = true;
    git.diff(dir, change).then(
      (found) => current && setDiff(found),
      (error: unknown) => console.error(error),
    );
    return () => {
      current = false;
    };
  }, [dir, change]);

  const file = useMemo(() => {
    if (!diff) {
      return null;
    }
    try {
      return parseDiff(diff.text)[0] ?? null;
    } catch {
      return null;
    }
  }, [diff]);
  const lines = useMemo(() => linesOf(file?.hunks ?? []), [file]);
  const indexes = useMemo(() => new Map(lines.map((line, index) => [line.key, index])), [lines]);

  const comment = useCallback(
    (chosen: DiffLine[]) => {
      const range = rangeOf(chosen);
      if (range) {
        start(session, path, range);
      }
    },
    [start, session, path],
  );
  const { selected, gutterEvents, codeEvents, renderGutter } = useLineSelection(
    lines,
    indexes,
    comment,
  );
  /** Gives the focus back to the line once its editor closes. */
  const onClose = useCallback(
    ({ last }: ReviewComment) =>
      table.current?.querySelector<HTMLElement>(`[data-line="${last}"]`)?.focus(),
    [],
  );

  const { widgets, outdated, edited } = useMemo(() => {
    const byLine: Record<string, ReactNode[]> = {};
    const old: ReviewComment[] = [];
    const keys: string[] = [];
    for (const item of sessionComments ?? []) {
      if (item.path !== path) {
        continue;
      }
      if (!isCurrent(item, lines, indexes)) {
        old.push(item);
        continue;
      }
      (byLine[item.last] ??= []).push(
        <ReviewCommentCard
          key={item.id}
          session={session}
          comment={item}
          outdated={false}
          onClose={onClose}
        />,
      );
      if (item.draft !== null) {
        const from = indexes.get(item.first) ?? 0;
        const to = indexes.get(item.last) ?? from;
        keys.push(...lines.slice(from, to + 1).map((line) => line.key));
      }
    }
    return { widgets: byLine, outdated: old, edited: keys };
  }, [sessionComments, path, lines, indexes, session, onClose]);
  const highlighted = useMemo(() => [...edited, ...selected], [edited, selected]);

  if (!diff) {
    return <p className="text-xs text-muted-foreground">{t("panel.diff.loading")}</p>;
  }
  return (
    <div className="flex flex-col gap-2">
      {diff.truncated && <p className="text-xs text-warning">{t("panel.diff.truncated")}</p>}
      {outdated.map((item) => (
        <ReviewCommentCard
          key={item.id}
          session={session}
          comment={item}
          outdated
          onClose={onClose}
        />
      ))}
      {file && file.hunks.length > 0 ? (
        <SelectedCodeButton lines={lines} indexes={indexes} onSelect={comment}>
          <div
            ref={table}
            className="kira-diff [scrollbar-gutter:stable] overflow-x-auto rounded-md border text-xs"
          >
            <Diff
              viewType="unified"
              diffType={file.type}
              hunks={file.hunks}
              widgets={widgets}
              selectedChanges={highlighted}
              gutterEvents={gutterEvents}
              codeEvents={codeEvents}
              renderGutter={renderGutter}
            >
              {(hunks) => hunks.map((hunk) => <Hunk key={hunk.content} hunk={hunk} />)}
            </Diff>
          </div>
        </SelectedCodeButton>
      ) : (
        <p className="text-xs text-muted-foreground">{t("panel.diff.empty")}</p>
      )}
    </div>
  );
}
