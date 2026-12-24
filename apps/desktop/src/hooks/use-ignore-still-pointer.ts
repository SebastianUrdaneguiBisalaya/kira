import { useCallback, useRef } from "react";
import type { PointerEvent } from "react";

/**
 * For the `onPointerMoveCapture` of a list that selects what is under the pointer. When the arrow
 * keys scroll the list, another row arrives under a pointer that rests on it, and the browser
 * reports it as a move: this stops that one, which would take the selection away from the keyboard.
 */
export function useIgnoreStillPointer() {
  const last = useRef<{ x: number; y: number } | null>(null);
  return useCallback((event: PointerEvent) => {
    const { clientX: x, clientY: y } = event;
    const before = last.current;
    last.current = { x, y };
    // The first one may only be the list opening under the pointer.
    if (before === null || (before.x === x && before.y === y)) {
      event.stopPropagation();
    }
  }, []);
}
