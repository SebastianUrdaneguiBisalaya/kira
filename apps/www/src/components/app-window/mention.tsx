import { Badge } from "@kira/ui/components/badge";

import type { AgentIcon } from "./task-card";

/** An agent as the chat shows it inside a message. */
export function Mention({ name, Icon }: { name: string; Icon: AgentIcon }) {
  return (
    <Badge variant="outline" className="bg-background align-baseline">
      <Icon aria-hidden="true" />
      {name}
    </Badge>
  );
}
