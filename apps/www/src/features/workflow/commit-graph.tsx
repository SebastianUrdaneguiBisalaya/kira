import type { Dot, Graph, Lane } from "./graph-geometry";

const strokes: Record<Lane, string> = {
  main: "stroke-foreground",
  first: "stroke-primary",
  second: "stroke-(--lane-second)",
  third: "stroke-(--lane-third)",
};

const fills: Record<Lane, string> = {
  main: "fill-foreground",
  first: "fill-primary",
  second: "fill-(--lane-second)",
  third: "fill-(--lane-third)",
};

const rings = {
  main: "fill-background stroke-foreground",
  first: "fill-background stroke-primary",
  warning: "fill-background stroke-warning",
};

/** A commit on the main line is filled with it even when another lane rings it. */
function dotClass({ lane, ring }: Dot) {
  if (!ring) return fills[lane];
  return lane === "main" && ring === "first" ? "fill-foreground stroke-primary" : rings[ring];
}

/** The drawing alone. Elements with `data-x` and `data-line` are revealed as the page scrolls. */
export function CommitGraph({ graph }: { graph: Graph }) {
  return (
    <svg aria-hidden="true" className="absolute inset-0 size-full">
      {graph.lines.map((line) => (
        <path
          key={line.lane}
          data-line=""
          pathLength={1}
          d={line.d}
          fill="none"
          strokeWidth={3.5}
          className={strokes[line.lane]}
        />
      ))}
      {graph.dots.map((dot) => (
        <circle
          key={`${dot.x}:${dot.y}`}
          data-x={dot.x}
          cx={dot.x}
          cy={dot.y}
          r={dot.radius}
          strokeWidth={dot.ring ? 2.5 : 0}
          className={`transition-opacity duration-[350ms] ${dotClass(dot)}`}
        />
      ))}
      {graph.labels.map((label) => (
        <text
          key={label.text}
          data-x={label.x}
          x={label.x}
          y={label.y}
          className={`font-mono text-[15px] transition-opacity duration-[350ms] ${label.warning ? "fill-warning" : "fill-muted-foreground"}`}
        >
          {label.text}
        </text>
      ))}
    </svg>
  );
}
