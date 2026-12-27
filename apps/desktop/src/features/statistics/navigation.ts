/** The statistics page's place in the route. Apart from the page, so opening the app does not read its charts. */
import { useMatch, useNavigate } from "@tanstack/react-router";
import { useCallback } from "react";

import type { StatisticsRange } from "@kira/ipc";

/** The times the page can cover, shortest first. */
export const ranges: StatisticsRange[] = ["day", "week", "month", "quarter"];

const DEFAULT_RANGE: StatisticsRange = "month";

/** The range a search asks for, or the default one. */
export function rangeOf(value: unknown): StatisticsRange {
  return ranges.find((range) => range === value) ?? DEFAULT_RANGE;
}

/** The statistics page is the one open. */
export function useOnStatistics() {
  return (
    useMatch({ from: "/home/statistics", shouldThrow: false, select: () => true }) !== undefined
  );
}

/** Opens the statistics page; if it is already open, its range stays. Stable. */
export function useOpenStatistics() {
  const navigate = useNavigate();
  return useCallback(
    () =>
      void navigate({
        to: "/statistics",
        search: (previous) => ({ range: rangeOf(previous.range) }),
      }),
    [navigate],
  );
}
