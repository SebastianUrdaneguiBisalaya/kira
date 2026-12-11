import { useEffect, useMemo, useState } from "react";
import { Diff, Hunk, parseDiff } from "react-diff-view";

import { git } from "@kira/ipc";
import type { Diff as DiffText, FileChange } from "@kira/ipc";

import { useText } from "../preferences/store";

import "react-diff-view/style/index.css";

/** The diff of one changed file. Loaded on first use, with its library and its styles. */
export default function DiffView({ dir, change }: { dir: string; change: FileChange }) {
  const t = useText();
  const [diff, setDiff] = useState<DiffText | null>(null);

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

  if (!diff) {
    return <p className="text-xs text-muted-foreground">{t("panel.diff.loading")}</p>;
  }
  return (
    <div className="flex flex-col gap-2">
      {diff.truncated && <p className="text-xs text-warning">{t("panel.diff.truncated")}</p>}
      {file && file.hunks.length > 0 ? (
        <div className="kira-diff [scrollbar-gutter:stable] overflow-x-auto rounded-md border text-xs">
          <Diff viewType="unified" diffType={file.type} hunks={file.hunks}>
            {(hunks) => hunks.map((hunk) => <Hunk key={hunk.content} hunk={hunk} />)}
          </Diff>
        </div>
      ) : (
        <p className="text-xs text-muted-foreground">{t("panel.diff.empty")}</p>
      )}
    </div>
  );
}
