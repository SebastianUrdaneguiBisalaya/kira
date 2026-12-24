import { MessageSquarePlusIcon } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";

import { Button } from "@kira/ui/components/button";

import { useText } from "../preferences/store";
import { rangeOf } from "./code-range";
import type { DiffLine } from "./code-range";
import { placeOf } from "./review-message";

/** The lines whose code is selected as text, and how far down the last touched one is. */
interface SelectedCode {
  /** The diff it was selected on: it means nothing on another one. */
  diff: DiffLine[];
  chosen: DiffLine[];
  top: number;
}

/** Whether some text of `cell` is inside `range`: one that ends where a line starts leaves it out. */
function covers(range: Range, cell: Element) {
  if (!range.intersectsNode(cell)) {
    return false;
  }
  const shared = document.createRange();
  shared.selectNodeContents(cell);
  if (range.compareBoundaryPoints(Range.START_TO_START, shared) > 0) {
    shared.setStart(range.startContainer, range.startOffset);
  }
  if (range.compareBoundaryPoints(Range.END_TO_END, shared) < 0) {
    shared.setEnd(range.endContainer, range.endOffset);
  }
  return shared.toString() !== "";
}

/** Reads the text selection. `null` if it has no code of this diff. */
function read(area: Element, diff: DiffLine[], indexes: Map<string, number>): SelectedCode | null {
  const selection = window.getSelection();
  if (!selection || selection.isCollapsed || selection.rangeCount === 0) {
    return null;
  }
  const range = selection.getRangeAt(0);
  if (!range.intersectsNode(area)) {
    return null;
  }
  const cells = [...area.querySelectorAll("td.diff-code[data-change-key]")].filter((cell) =>
    covers(range, cell),
  );
  const lines = cells.flatMap((cell) => {
    const index = indexes.get(cell.getAttribute("data-change-key") ?? "");
    const line = index === undefined ? undefined : diff[index];
    return line ? [line] : [];
  });
  // The lines between two hunks are not shown, so a comment stays within the first one.
  const chosen = lines.filter((line) => line.hunk === lines[0]?.hunk);
  // Next to where the pointer was released: the other end may be out of sight.
  const row = selection.focusNode === range.startContainer ? cells[0] : cells[chosen.length - 1];
  if (!row) {
    return null;
  }
  return {
    diff,
    chosen,
    top: row.getBoundingClientRect().top - area.getBoundingClientRect().top,
  };
}

/** Holds the diff, and offers to comment on the lines whose code is selected as text. */
export function SelectedCodeButton({
  lines,
  indexes,
  onSelect,
  children,
}: {
  lines: DiffLine[];
  indexes: Map<string, number>;
  onSelect: (lines: DiffLine[]) => void;
  children: ReactNode;
}) {
  const t = useText();
  const [area, setArea] = useState<HTMLDivElement | null>(null);
  const [selected, setSelected] = useState<SelectedCode | null>(null);

  useEffect(() => {
    if (!area) {
      return;
    }
    const listeners = new AbortController();
    const { signal } = listeners;
    // Read once the selection is made, not on every line it passes over.
    const update = () => setSelected(read(area, lines, indexes));
    const clear = () => {
      if (window.getSelection()?.isCollapsed ?? true) {
        setSelected(null);
      }
    };
    document.addEventListener("mouseup", update, { signal });
    document.addEventListener("keyup", update, { signal });
    document.addEventListener("selectionchange", clear, { signal });
    return () => listeners.abort();
  }, [area, lines, indexes]);

  const current = selected?.diff === lines ? selected : null;
  const range = useMemo(() => (current ? rangeOf(current.chosen) : null), [current]);
  const comment = useCallback(() => {
    if (current) {
      window.getSelection()?.removeAllRanges();
      setSelected(null);
      onSelect(current.chosen);
    }
  }, [current, onSelect]);

  return (
    <div ref={setArea} className="relative">
      {children}
      {current && range && (
        <Button
          size="xs"
          className="absolute right-2 z-10 shadow-md"
          style={{ top: current.top }}
          // Pressing it would drop the selection before the click.
          onMouseDown={(event) => event.preventDefault()}
          onClick={comment}
        >
          <MessageSquarePlusIcon />
          {t("comment.submit")} · {placeOf(range)}
        </Button>
      )}
    </div>
  );
}
