import { Skeleton } from "@kira/ui/components/skeleton";

/** Placeholders for session rows while the first page is read. */
export function SkeletonRows({ count }: { count: number }) {
  return (
    <div className="flex flex-col gap-1 py-1" aria-hidden="true">
      {Array.from({ length: count }, (_, index) => (
        <div key={index} className="flex flex-col justify-center gap-1.5 px-2 py-1.5">
          <div className="flex items-center justify-between">
            <Skeleton className="h-2.5 w-1/4" />
            <Skeleton className="h-2.5 w-6" />
          </div>
          <Skeleton className="h-3 w-3/4" />
          <Skeleton className="h-2.5 w-1/3" />
        </div>
      ))}
    </div>
  );
}
