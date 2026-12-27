import { TriangleAlertIcon } from "lucide-react";

import { Button } from "@kira/ui/components/button";

import { waitingSession } from "./sample-data";

/** Another session waiting for approval, told over the window, with the answers. */
export function SessionToast() {
  return (
    <div className="absolute top-12 right-3 flex w-[356px] items-start gap-2 rounded-lg border bg-popover p-4 text-popover-foreground shadow-lg">
      <TriangleAlertIcon className="size-4 shrink-0" />
      <div className="flex min-w-0 flex-1 flex-col gap-2 text-xs">
        <p className="truncate font-medium">{waitingSession.title}</p>
        <p className="text-muted-foreground">Waiting for your approval</p>
        <pre className="rounded-lg border border-input bg-input/30 p-2.5 font-mono">
          bun test tests/cart.test.ts
        </pre>
        <div className="flex gap-2">
          <Button size="xs">Allow</Button>
          <Button size="xs" variant="secondary">
            Deny
          </Button>
          <Button size="xs" variant="ghost">
            Go to session
          </Button>
        </div>
      </div>
    </div>
  );
}
