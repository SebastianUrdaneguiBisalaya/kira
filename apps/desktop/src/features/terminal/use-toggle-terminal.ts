import { useCallback } from "react";

import { useLive } from "../sessions/live";
import { useTerminals } from "./store";

/** Opens or closes the terminal panel. Without an open session there is nothing to toggle. */
export function useToggleTerminal() {
  const hasSession = useLive((state) => state.session !== null);
  const toggle = useTerminals((state) => state.toggle);
  return useCallback(() => {
    if (hasSession) {
      toggle();
    }
  }, [hasSession, toggle]);
}
