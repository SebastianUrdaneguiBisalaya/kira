import { useCallback, useId, useMemo, useState } from "react";

import { Slider } from "@kira/ui/components/slider";

import { paintTintStrength } from "../preferences/paint-tint-strength";
import { save, usePreferences, useText } from "../preferences/store";

/** The slider reports a list when it was given one. */
const first = (value: number | readonly number[]) =>
  typeof value === "number" ? value : (value[0] ?? 100);

/** How strong the chosen color is. The app repaints while dragging and saves on release. */
export function TintStrengthSlider() {
  const t = useText();
  const labelId = useId();
  const saved = usePreferences((state) => state.saved?.tintStrength ?? 100);
  const neutral = usePreferences((state) => (state.saved?.tint ?? "neutral") === "neutral");
  const [dragged, setDragged] = useState<number | null>(null);
  const percent = dragged ?? saved;
  // A list, so the component draws one thumb and not one for each end.
  const value = useMemo(() => [percent], [percent]);

  const onValueChange = useCallback((next: number | readonly number[]) => {
    setDragged(first(next));
    paintTintStrength(first(next));
  }, []);
  const onValueCommitted = useCallback((next: number | readonly number[]) => {
    setDragged(null);
    save({ tintStrength: first(next) });
  }, []);

  return (
    <div className="flex items-center gap-3">
      <span id={labelId} className="sr-only">
        {t("settings.appearance.tintStrength")}
      </span>
      <Slider
        aria-labelledby={labelId}
        className="w-40"
        min={40}
        max={180}
        step={5}
        value={value}
        disabled={neutral}
        onValueChange={onValueChange}
        onValueCommitted={onValueCommitted}
      />
      <span className="w-10 text-right text-xs text-muted-foreground tabular-nums">{percent}%</span>
    </div>
  );
}
