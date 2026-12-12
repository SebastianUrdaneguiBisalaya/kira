/** Placeholders for the GitHub page while a list or an item is read. */
import { Skeleton } from "@kira/ui/components/skeleton";

/** Rows of an issue, pull request or run list while its first page is read. */
export function ListSkeleton() {
  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-hidden" aria-hidden="true">
      {Array.from({ length: 8 }, (_, index) => (
        <div key={index} className="flex h-14 shrink-0 flex-col justify-center gap-1.5 px-3">
          <Skeleton className="h-3.5 w-3/4" />
          <Skeleton className="h-2.5 w-1/2" />
        </div>
      ))}
    </div>
  );
}

/** An issue or pull request: title, badges, actions, description and a comment. */
export function ItemDetailSkeleton() {
  return (
    <div className="flex max-w-3xl flex-col gap-3" aria-hidden="true">
      <Skeleton className="h-6 w-2/3" />
      <div className="flex items-center gap-2">
        <Skeleton className="h-5 w-16 rounded-full" />
        <Skeleton className="h-5 w-20 rounded-full" />
        <Skeleton className="h-3 w-24" />
      </div>
      <div className="flex gap-2">
        <Skeleton className="h-7 w-28" />
        <Skeleton className="h-7 w-16" />
      </div>
      <div className="flex flex-col gap-2">
        <Skeleton className="h-3.5 w-full" />
        <Skeleton className="h-3.5 w-full" />
        <Skeleton className="h-3.5 w-4/5" />
      </div>
      <Skeleton className="h-20 w-full" />
    </div>
  );
}

/** A workflow run: title, state, actions and its jobs. */
export function RunDetailSkeleton() {
  return (
    <div className="flex max-w-3xl flex-col gap-3" aria-hidden="true">
      <Skeleton className="h-6 w-1/2" />
      <div className="flex items-center gap-2">
        <Skeleton className="h-5 w-16 rounded-full" />
        <Skeleton className="h-3 w-48" />
      </div>
      <Skeleton className="h-7 w-24" />
      {Array.from({ length: 3 }, (_, index) => (
        <div key={index} className="flex flex-col gap-2 rounded-md border p-3">
          <Skeleton className="h-4 w-1/3" />
          <Skeleton className="h-3 w-full" />
          <Skeleton className="h-3 w-5/6" />
        </div>
      ))}
    </div>
  );
}
