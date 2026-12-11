import { useEffect, useState } from "react";

/** Runs `work` once, after the first render. Errors are logged. */
export function useOnMount(work: () => Promise<void>) {
  const [run] = useState(() => work);
  useEffect(() => {
    run().catch((error: unknown) => console.error(error));
  }, [run]);
}
