import { Dialog, DialogContent, DialogHeader, DialogTitle } from "@kira/ui/components/dialog";

import { useText } from "../features/preferences/store";
import { useLayout } from "./store";

/** The settings dialog. Only the shell for now: its content comes later. */
export function SettingsDialog() {
  const t = useText();
  const open = useLayout((state) => state.settingsOpen);
  const setOpen = useLayout((state) => state.setSettingsOpen);

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t("settings.title")}</DialogTitle>
        </DialogHeader>
      </DialogContent>
    </Dialog>
  );
}
