import { invoke } from "@tauri-apps/api/core";
import {
  isPermissionGranted,
  requestPermission,
  sendNotification,
} from "@tauri-apps/plugin-notification";

/** System notifications. Their texts come from the caller, already translated. */
export const notifications = {
  show: (title: string, body: string) => sendNotification({ title, body }),
  isAllowed: () => isPermissionGranted(),
  /** Asks the system once; later it only answers what the user chose. */
  requestPermission: async () => (await requestPermission()) === "granted",
  /** Only the system can allow or block them; this takes the user there. */
  openSystemSettings: () => invoke<void>("open_notification_settings"),
};
