import { Kbd } from "@kira/ui/components/kbd";

import { parts } from "./parts";

/** The rest of the app, as a ruled list. */
export function SmallerParts() {
  return (
    <section
      id="shortcuts"
      className="mx-auto max-w-[calc(1240px+10vw)] bg-background px-[max(5vw,1.25rem)] py-[clamp(5rem,13vh,9.5rem)]"
    >
      <h2 className="font-heading text-[clamp(1.875rem,min(3.6vw,7vh),3.5rem)] leading-[1.08] font-medium tracking-[-0.035em]">
        The smaller parts
      </h2>
      <dl className="mt-14 grid grid-cols-[repeat(auto-fit,minmax(min(100%,420px),1fr))] gap-x-[6vw]">
        {parts.map((part) => (
          <div
            key={part.name}
            className="grid grid-cols-[1fr_auto] items-baseline gap-x-[18px] gap-y-1.5 border-t py-[18px] min-[521px]:grid-cols-[9.2em_1fr_auto]"
          >
            <dt className="font-semibold">{part.name}</dt>
            <dd className="col-span-2 row-start-2 text-base text-muted-foreground min-[521px]:col-span-1 min-[521px]:row-start-auto">
              {part.text}
            </dd>
            {part.keys && (
              <dd className="col-start-2 row-start-1 min-[521px]:col-start-auto min-[521px]:row-start-auto">
                <Kbd className="h-auto rounded-md border bg-transparent px-2 py-[3px] font-mono text-[13px] whitespace-nowrap text-foreground">
                  {part.keys}
                </Kbd>
              </dd>
            )}
          </div>
        ))}
      </dl>
    </section>
  );
}
