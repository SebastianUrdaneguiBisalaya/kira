import { useCallback, useEffect, useRef, useState } from "react";

import { statistics } from "@kira/ipc";
import type { Activity, Statistics, StatisticsRange } from "@kira/ipc";

import { useSessions } from "../sessions/store";

/** Sessions change in bursts, so a new read waits for them to settle. */
const SETTLE = 500;

interface Read {
  range: StatisticsRange;
  spent: Statistics;
  activity: Activity;
}

/**
 * What the page shows, read again when the range or a session changes. The last read stays while
 * the next one arrives, with `stale` set if it is of another range.
 */
export function useStatistics(range: StatisticsRange) {
  const [read, setRead] = useState<Read | null>(null);
  const [failed, setFailed] = useState(false);
  // Only the last read asked for is shown, whatever order they arrive in.
  const latest = useRef(0);

  const load = useCallback(() => {
    latest.current += 1;
    const own = latest.current;
    Promise.all([statistics.of(range), statistics.activity()]).then(
      ([spent, activity]) => {
        if (own === latest.current) {
          setRead({ range, spent, activity });
          setFailed(false);
        }
        return undefined;
      },
      (error: unknown) => {
        console.error(error);
        if (own === latest.current) {
          setFailed(true);
        }
      },
    );
  }, [range]);

  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    load();
    const unsubscribe = useSessions.subscribe((state, previous) => {
      if (state.version !== previous.version) {
        clearTimeout(timer);
        timer = setTimeout(load, SETTLE);
      }
    });
    return () => {
      latest.current += 1;
      clearTimeout(timer);
      unsubscribe();
    };
  }, [load]);

  return { read, failed, retry: load, stale: read !== null && read.range !== range };
}
