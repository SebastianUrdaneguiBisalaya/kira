import { memo, useCallback, useState } from "react";
import type { KeyboardEvent, PointerEvent, ReactNode } from "react";

import { Tooltip, TooltipContent, TooltipTrigger } from "@kira/ui/components/tooltip";

/** Colors by level, from none to the most: theme tokens, so both themes and the chosen palette get their own shades. */
const shades = ["bg-muted", "bg-heat/25", "bg-heat/50", "bg-heat/75", "bg-heat"];

/** The level of the cells with the most. */
export const TOP_LEVEL = shades.length - 1;

const Cell = memo(function Cell({
  index,
  level,
  active,
  className,
}: {
  index: number;
  level: number;
  active: boolean;
  className: string;
}) {
  return (
    <span
      data-cell={index}
      data-active={active}
      className={`rounded-[2px] data-[active=true]:ring-1 data-[active=true]:ring-foreground ${shades[level] ?? shades[0]} ${className}`}
    />
  );
});

/**
 * A grid of shaded cells with one tooltip for all of them, which follows the pointer. With the grid
 * focused, the arrow keys go from cell to cell.
 */
export function HeatGrid({
  label,
  className,
  cellClassName,
  count,
  down,
  right,
  detailOf,
  children,
}: {
  label: string;
  className: string;
  cellClassName: string;
  /** How many cells there are. */
  count: number;
  /** Cells between one and the one under it. */
  down: number;
  /** Cells between one and the one on its right. */
  right: number;
  /** What the tooltip says of a cell. */
  detailOf: (index: number) => ReactNode;
  /** Draws the grid, with `cell` for each of its cells. */
  children: (cell: (index: number, level: number) => ReactNode) => ReactNode;
}) {
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState<number | null>(null);
  const shown = active !== null && active < count ? active : null;

  const onPointerMove = useCallback((event: PointerEvent<HTMLElement>) => {
    const target = event.target instanceof HTMLElement ? event.target : null;
    // The gap between two cells keeps the last one, so the tooltip does not blink.
    if (target && target !== event.currentTarget) {
      const cell = target.dataset.cell;
      setActive(cell === undefined ? null : Number(cell));
    }
  }, []);
  const onKeyDown = useCallback(
    (event: KeyboardEvent<HTMLElement>) => {
      const step = { ArrowUp: -down, ArrowDown: down, ArrowLeft: -right, ArrowRight: right }[
        event.key
      ];
      if (step === undefined) {
        return;
      }
      event.preventDefault();
      setOpen(true);
      setActive((from) => {
        const next = (from ?? count - 1) + step;
        return next >= 0 && next < count ? next : from;
      });
    },
    [count, down, right],
  );
  const onFocus = useCallback(() => setActive((from) => from ?? count - 1), [count]);

  return (
    <Tooltip open={open && shown !== null} onOpenChange={setOpen} trackCursorAxis="both">
      <TooltipTrigger
        closeOnClick={false}
        aria-label={label}
        className={`w-full cursor-default rounded-sm text-left outline-none focus-visible:ring-3 focus-visible:ring-ring/50 ${className}`}
        onPointerMove={onPointerMove}
        onKeyDown={onKeyDown}
        onFocus={onFocus}
      >
        {children((index, level) => (
          <Cell
            key={index}
            index={index}
            level={level}
            active={open && index === shown}
            className={cellClassName}
          />
        ))}
      </TooltipTrigger>
      <TooltipContent className="pointer-events-none" sideOffset={10}>
        {shown !== null && detailOf(shown)}
      </TooltipContent>
    </Tooltip>
  );
}
