"use client";

import { useMemo, useRef } from "react";

import { CommitGraph } from "./commit-graph";
import { layoutGraph } from "./graph-geometry";
import { steps } from "./steps";
import { useTrack } from "./use-track";
import { useWorkflowPan } from "./use-workflow-pan";

/** How I work: the order I do things in, drawn as one long commit graph. */
export function Workflow() {
  const section = useRef<HTMLElement>(null);
  const track = useRef<HTMLDivElement>(null);
  const size = useTrack(track);
  const graph = useMemo(() => size && layoutGraph(size), [size]);
  useWorkflowPan(section, track, size);

  return (
    <section ref={section} id="workflow" className="relative overflow-hidden bg-background">
      {/* Outside the track, so it stays while the graph moves under it. */}
      <div className="pointer-events-none absolute top-[11svh] left-[max(5vw,1.25rem)] w-[min(86vw,560px)]">
        <h2 className="font-heading text-[clamp(1.875rem,min(3.6vw,7vh),3.5rem)] leading-[1.08] font-medium tracking-[-0.035em]">
          How I work
        </h2>
        <p className="mt-5 max-w-[30em] text-pretty text-muted-foreground">
          This is the order I do things in, and the reason Kira exists. If yours is similar, it will
          fit. If it isn’t, it probably won’t.
        </p>
      </div>
      <div className="overflow-x-auto motion-safe:min-[821px]:overflow-visible">
        <div
          ref={track}
          className="relative h-[max(100svh,660px)] w-[calc(min(78vw,400px)*6.3)] min-[821px]:w-[calc(min(78vw,400px)*7.75)]"
        >
          {graph && <CommitGraph graph={graph} />}
          {graph && (
            <ol>
              {steps.map((step, index) => (
                <li
                  key={step.title}
                  data-step=""
                  style={{ left: (graph.steps[index] ?? 0) - 7 }}
                  className="absolute top-[75%] w-[calc(min(78vw,400px)-56px)] transition-opacity duration-[350ms]"
                >
                  <h3 className="mb-2 font-heading text-xl leading-[1.05] font-medium tracking-[-0.02em] min-[821px]:text-[1.5625rem]">
                    {step.title}
                  </h3>
                  <p className="text-sm text-pretty text-muted-foreground min-[821px]:text-base">
                    {step.text}
                  </p>
                </li>
              ))}
            </ol>
          )}
        </div>
      </div>
    </section>
  );
}
