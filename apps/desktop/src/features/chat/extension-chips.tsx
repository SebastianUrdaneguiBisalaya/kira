import { PlugIcon, SparklesIcon } from "lucide-react";
import { memo } from "react";

import type { ExtensionUse } from "@kira/ipc";
import { Badge } from "@kira/ui/components/badge";

import { useText } from "../preferences/store";

/** Under a turn: the skills and MCP tools it used, with how many times when more than once. */
export const ExtensionChips = memo(function ExtensionChips({ uses }: { uses: ExtensionUse[] }) {
  const t = useText();
  return (
    <ul className="flex flex-wrap gap-1.5" aria-label={t("chat.extensions.label")}>
      {uses.map(({ tool, count }) => {
        if (tool.kind === "builtin") {
          return null;
        }
        const skill = tool.kind === "skill";
        const name = skill ? tool.name : `${tool.server}/${tool.tool}`;
        return (
          <li key={`${tool.kind}:${name}`}>
            <Badge
              variant="outline"
              title={t(skill ? "chat.extensions.skill" : "chat.extensions.mcp")}
            >
              {skill ? <SparklesIcon /> : <PlugIcon />}
              {name}
              {count > 1 && <span className="text-muted-foreground">×{count}</span>}
            </Badge>
          </li>
        );
      })}
    </ul>
  );
});
