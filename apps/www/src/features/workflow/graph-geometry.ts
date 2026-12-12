/** Where everything of the commit graph goes, in the pixels of its track. */

export type Lane = "main" | "first" | "second" | "third";

export type Line = { lane: Lane; d: string };

export type Dot = {
  x: number;
  y: number;
  radius: number;
  lane: Lane;
  /** Filled by default; a ring marks something that asks for attention. */
  ring?: "main" | "first" | "warning";
};

export type Label = { x: number; y: number; text: string; warning?: boolean };

export type Graph = { lines: Line[]; dots: Dot[]; labels: Label[]; steps: number[] };

export type Track = { width: number; height: number; narrow: boolean };

/**
 * One main line and three branches that leave it. Columns are a sixth of the track, one for each
 * step, plus room at both ends.
 */
export function layoutGraph({ width, height, narrow }: Track): Graph {
  const column = width / (narrow ? 6.3 : 7.75);
  const left = narrow ? 28 : column * 1.4;
  const x = (index: number) => left + column * index;
  // Low enough for the highest branch to pass under the heading, which stays in place.
  const main = height * 0.66;
  const [first, second, third] = [height * 0.56, height * 0.47, height * 0.38];
  const late = x(2) + column * 0.74;

  /** Leaves the main line at `from`, runs at `y` until `to`, and may merge back. */
  const branch = (from: number, y: number, to: number, merges: boolean) =>
    `M${from} ${main}C${from + 46} ${main} ${from + 34} ${y} ${from + 80} ${y}H${to}` +
    (merges ? `C${to + 46} ${y} ${to + 34} ${main} ${to + 80} ${main}` : "");

  const commits = (lane: Lane, y: number, columns: number[]): Dot[] =>
    columns.map((index) => ({ x: x(index), y, radius: 6, lane }));

  return {
    steps: [0, 1, 2, 3, 4, 5].map(x),
    lines: [
      { lane: "main", d: `M0 ${main}H${width}` },
      { lane: "first", d: branch(x(1), first, x(5) - 80, true) },
      { lane: "second", d: branch(x(2), second, x(5) + column * 0.45, true) },
      { lane: "third", d: branch(late, third, width, false) },
    ],
    dots: [
      { x: x(0), y: main, radius: 8, lane: "main", ring: "main" },
      { x: x(1), y: main, radius: 8, lane: "main" },
      { x: x(2), y: main, radius: 8, lane: "main" },
      { x: late, y: main, radius: 8, lane: "main" },
      ...commits("first", first, [1.55, 1.9, 2.4, 2.9]),
      ...commits("second", second, [2.6, 3.35, 3.8, 4.6]),
      ...commits("third", third, [3.3, 3.75, 4.3, 4.9, 5.5]),
      { x: x(3), y: second, radius: 9, lane: "second", ring: "warning" },
      { x: x(4), y: first, radius: 9, lane: "first", ring: "first" },
      { x: x(5), y: main, radius: 9, lane: "main", ring: "first" },
      { x: x(5) + column * 0.45 + 80, y: main, radius: 8, lane: "main" },
    ],
    labels: [
      { x: x(0) - 4, y: main - 22, text: "issue #12" },
      { x: x(1) + 84, y: first - 16, text: "feat/12-coupon-codes" },
      { x: x(2) + 84, y: second - 16, text: "fix/15-cart-rounding" },
      { x: late + 84, y: third - 16, text: "feat/18-order-history" },
      { x: x(3) - 28, y: second + 34, text: "waiting", warning: true },
      { x: x(4) - 14, y: first - 20, text: "pull request #21" },
    ],
  };
}
