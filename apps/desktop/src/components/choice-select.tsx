/** A select of fixed choices, the control most settings rows use. */
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectLabel,
  SelectTrigger,
  SelectValue,
} from "@kira/ui/components/select";

/** One choice. */
export interface Choice<T> {
  value: T;
  label: string;
}

/** Choices under a heading. */
export interface ChoiceGroup<T> {
  id: string;
  label: string;
  items: Choice<T>[];
}

/** Picks one of `items`, or of `groups` when the choices come under headings. */
export function ChoiceSelect<T extends string | null>({
  label,
  value,
  items,
  groups,
  disabled,
  onChange,
}: {
  /** Names the control for assistive technology; the row shows it. */
  label: string;
  value: T;
  items: Choice<T>[];
  groups?: ChoiceGroup<T>[];
  disabled?: boolean;
  onChange: (value: T) => void;
}) {
  const option = (item: Choice<T>) => (
    <SelectItem key={item.value ?? ""} value={item.value}>
      {item.label}
    </SelectItem>
  );
  return (
    <Select
      items={items}
      value={value}
      disabled={disabled}
      onValueChange={(next) => {
        // Only one of the choices: the select may report `null` for none.
        const chosen = items.find((item) => item.value === next);
        if (chosen) {
          onChange(chosen.value);
        }
      }}
    >
      <SelectTrigger aria-label={label} className="w-52">
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {groups
          ? groups.map((group) => (
              <SelectGroup key={group.id}>
                <SelectLabel>{group.label}</SelectLabel>
                {group.items.map(option)}
              </SelectGroup>
            ))
          : items.map(option)}
      </SelectContent>
    </Select>
  );
}
