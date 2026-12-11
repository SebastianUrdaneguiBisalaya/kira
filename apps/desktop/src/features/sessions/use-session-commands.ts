import { PencilIcon, Trash2Icon } from "lucide-react";
import { useMemo } from "react";

import { usePaletteCommands } from "../palette/use-palette-commands";
import { useText } from "../preferences/store";
import { useSessionActions } from "./actions";
import { useSelectedSession } from "./navigation";
import { useSession } from "./use-session";

/** Puts rename and delete of the open session in the palette. */
export function useSessionCommands() {
  const t = useText();
  const session = useSession(useSelectedSession());
  const rename = useSessionActions((state) => state.rename);
  const remove = useSessionActions((state) => state.remove);
  const commands = useMemo(
    () =>
      session
        ? [
            {
              id: "rename-session",
              group: "actions" as const,
              label: t("session.menu.rename"),
              icon: PencilIcon,
              run: () => rename(session),
            },
            {
              id: "delete-session",
              group: "actions" as const,
              label: t("session.menu.delete"),
              icon: Trash2Icon,
              run: () => remove(session),
            },
          ]
        : [],
    [session, t, rename, remove],
  );
  usePaletteCommands(commands);
}
