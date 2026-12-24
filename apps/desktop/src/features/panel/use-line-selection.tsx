import { PlusIcon } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import { getChangeKey, isDelete, isNormal } from "react-diff-view";
import type { ChangeData, ChangeEventArgs, EventMap, GutterOptions } from "react-diff-view";

import { useText } from "../preferences/store";
import type { DiffLine } from "./code-range";

/** Where the selection started and where it is now, as positions in `lines`. */
interface Selection {
  /** The diff it was made on: it means nothing on another one. */
  lines: DiffLine[];
  anchor: number;
  head: number;
}

/**
 * Selects lines of the diff from their numbers: a click takes one and dragging takes several. With
 * the keyboard, the arrows move between lines, Shift extends and Enter chooses. A selection stays
 * within its hunk, because the lines between two hunks are not shown.
 */
export function useLineSelection(
  lines: DiffLine[],
  indexes: Map<string, number>,
  onSelect: (lines: DiffLine[]) => void,
) {
  const t = useText();
  const [selection, setSelection] = useState<Selection | null>(null);
  // What the listeners read: they outlive the render that added them.
  const latest = useRef<Selection | null>(null);
  const dragging = useRef<AbortController | null>(null);

  const select = useCallback((next: Selection | null) => {
    latest.current = next;
    setSelection(next);
  }, []);
  const finish = useCallback(() => {
    const done = latest.current;
    select(null);
    if (done) {
      onSelect(linesIn(done));
    }
  }, [onSelect, select]);

  useEffect(() => () => dragging.current?.abort(), []);

  const extend = useCallback(
    ({ change }: ChangeEventArgs) => {
      const head = change ? indexes.get(getChangeKey(change)) : undefined;
      const current = latest.current;
      if (
        dragging.current &&
        current?.lines === lines &&
        head !== undefined &&
        lines[head]?.hunk === lines[current.anchor]?.hunk
      ) {
        select({ lines, anchor: current.anchor, head });
      }
    },
    [indexes, lines, select],
  );
  const gutterEvents = useMemo<EventMap>(
    () => ({
      onMouseEnter: extend,
      onMouseDown: ({ change }, event) => {
        const index = change ? indexes.get(getChangeKey(change)) : undefined;
        if (event.button !== 0 || index === undefined) {
          return;
        }
        // Dragging selects lines, not text.
        event.preventDefault();
        window.getSelection()?.removeAllRanges();
        select({ lines, anchor: index, head: index });
        const drag = new AbortController();
        dragging.current = drag;
        window.addEventListener(
          "mouseup",
          () => {
            dragging.current = null;
            finish();
          },
          { once: true, signal: drag.signal },
        );
      },
    }),
    [indexes, lines, extend, select, finish],
  );
  const codeEvents = useMemo<EventMap>(() => ({ onMouseEnter: extend }), [extend]);

  const onKeyDown = useCallback(
    (event: KeyboardEvent<HTMLButtonElement>, index: number) => {
      if (event.key !== "ArrowDown" && event.key !== "ArrowUp") {
        return;
      }
      event.preventDefault();
      const next = index + (event.key === "ArrowDown" ? 1 : -1);
      const line = lines[next];
      if (!line) {
        return;
      }
      if (!event.shiftKey) {
        select(null);
      } else if (line.hunk === lines[index]?.hunk) {
        const current = latest.current;
        select({ lines, anchor: current?.lines === lines ? current.anchor : index, head: next });
      } else {
        return;
      }
      event.currentTarget
        .closest("table")
        ?.querySelector<HTMLElement>(`[data-line="${line.key}"]`)
        ?.focus();
    },
    [lines, select],
  );
  const onPress = useCallback(
    (index: number) => {
      if (latest.current?.lines !== lines) {
        select({ lines, anchor: index, head: index });
      }
      finish();
    },
    [lines, select, finish],
  );

  const renderGutter = useCallback(
    ({ change, side, inHoverState, renderDefault }: GutterOptions) => {
      const index = indexes.get(getChangeKey(change));
      // One button per line, on the number the comment will name.
      if (index === undefined || side !== (isDelete(change) ? "old" : "new")) {
        return renderDefault();
      }
      const label = t("review.comment", { line: numberOf(change) });
      return (
        <button
          type="button"
          data-line={getChangeKey(change)}
          aria-label={label}
          title={label}
          // Tab stops once per hunk; the arrows move inside it.
          tabIndex={lines[index - 1]?.hunk === lines[index]?.hunk ? -1 : 0}
          className="flex w-full cursor-pointer items-center justify-end rounded-sm outline-none focus-visible:ring-2 focus-visible:ring-ring"
          onKeyDown={(event) => onKeyDown(event, index)}
          // The mouse is handled by the whole cell; this is only Enter and Space.
          onClick={(event) => event.detail === 0 && onPress(index)}
        >
          {inHoverState ? (
            <PlusIcon className="size-[1.5em] rounded-sm bg-primary text-primary-foreground" />
          ) : (
            renderDefault()
          )}
        </button>
      );
    },
    [indexes, lines, onKeyDown, onPress, t],
  );

  const selected = useMemo(
    () => (selection?.lines === lines ? linesIn(selection).map((line) => line.key) : []),
    [lines, selection],
  );
  return { selected, gutterEvents, codeEvents, renderGutter };
}

const linesIn = ({ lines, anchor, head }: Selection) =>
  lines.slice(Math.min(anchor, head), Math.max(anchor, head) + 1);

const numberOf = (change: ChangeData) =>
  isNormal(change) ? change.newLineNumber : change.lineNumber;
