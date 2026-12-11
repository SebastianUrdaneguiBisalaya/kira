import type { PermissionMode } from "@kira/ipc";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@kira/ui/components/select";

import { useText } from "../preferences/store";

/** How much the agent may do without asking: only the modes the provider can enforce. */
export function ModeSelect({
  mode,
  modes,
  disabled,
  onChange,
}: {
  mode: PermissionMode;
  modes: PermissionMode[];
  disabled?: boolean;
  onChange: (mode: PermissionMode) => void;
}) {
  const t = useText();
  const items = modes.map((value) => ({ value, label: t(`permissionMode.${value}`) }));
  return (
    <Select
      items={items}
      value={mode}
      disabled={disabled || items.length === 0}
      onValueChange={(value) => {
        if (value) {
          onChange(value);
        }
      }}
    >
      <SelectTrigger
        size="sm"
        aria-label={t("chat.mode.label")}
        className="w-auto border-0 bg-transparent shadow-none"
      >
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {items.map((item) => (
          <SelectItem key={item.value} value={item.value}>
            {item.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}
