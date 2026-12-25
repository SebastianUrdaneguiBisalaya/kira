import { TriangleAlertIcon } from "lucide-react";

import { Button } from "@kira/ui/components/button";

import { project } from "./sample-data";

/** Another session waiting for approval, told over the window. */
export function SessionToast() {
  return (
    <div className="absolute top-12 right-3 flex w-[356px] items-center gap-2 rounded-lg border bg-popover p-4 text-popover-foreground shadow-lg">
      <TriangleAlertIcon className="size-4 shrink-0" />
      <div className="min-w-0 flex-1 text-xs">
        <p className="truncate font-medium">{project.sessions[1].title}</p>
        <p className="text-muted-foreground">Waiting for your approval</p>
      </div>
      <Button size="xs">Go to session</Button>
    </div>
  );
}
