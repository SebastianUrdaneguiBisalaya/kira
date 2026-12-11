/** The command palette: whether it is open and the commands the features registered. */
import type { ComponentType } from "react";
import { create } from "zustand";

import type { ActionId } from "#lib/keymap";

/** Something the palette can run. */
export interface Command {
  /** Unique; a command registered again with the same id replaces the old one. */
  id: string;
  group: "actions" | "pages";
  /** Already translated. */
  label: string;
  icon?: ComponentType;
  /** The keymap action whose shortcut is shown next to it. */
  action?: ActionId;
  run: () => void;
}

interface PaletteState {
  open: boolean;
  commands: Command[];
  setOpen: (open: boolean) => void;
  /** Adds commands; the returned function removes them. */
  register: (commands: Command[]) => () => void;
}

export const usePalette = create<PaletteState>()((set) => ({
  open: false,
  commands: [],
  setOpen: (open) => set({ open }),
  register: (added) => {
    const ids = new Set(added.map((command) => command.id));
    set((state) => ({
      commands: [...state.commands.filter((command) => !ids.has(command.id)), ...added],
    }));
    return () =>
      set((state) => ({ commands: state.commands.filter((command) => !ids.has(command.id)) }));
  },
}));
