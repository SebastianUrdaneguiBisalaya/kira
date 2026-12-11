import { ChevronDownIcon, PencilIcon, Trash2Icon } from "lucide-react";

import type { SessionRecord } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@kira/ui/components/dropdown-menu";

import { useText } from "../preferences/store";
import { useSessionActions } from "./actions";

/** The open session's title in the header, with its rename and delete actions. */
export function SessionMenu({ session }: { session: SessionRecord }) {
  const t = useText();
  const rename = useSessionActions((state) => state.rename);
  const remove = useSessionActions((state) => state.remove);
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        render={
          <Button
            variant="ghost"
            size="sm"
            aria-label={t("session.menu.options")}
            className="max-w-full gap-1 font-medium"
          />
        }
      >
        <span className="truncate">{session.title}</span>
        <ChevronDownIcon className="size-3.5 shrink-0" />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="center">
        <DropdownMenuItem onClick={() => rename(session)}>
          <PencilIcon />
          {t("session.menu.rename")}
        </DropdownMenuItem>
        <DropdownMenuItem variant="destructive" onClick={() => remove(session)}>
          <Trash2Icon />
          {t("session.menu.delete")}
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
