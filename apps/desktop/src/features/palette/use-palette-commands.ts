import { useEffect } from "react";

import { usePalette } from "./store";
import type { Command } from "./store";

/** Makes `commands` available in the palette while the caller is mounted. Pass a memoized list. */
export function usePaletteCommands(commands: Command[]) {
  const register = usePalette((state) => state.register);
  useEffect(() => register(commands), [register, commands]);
}
