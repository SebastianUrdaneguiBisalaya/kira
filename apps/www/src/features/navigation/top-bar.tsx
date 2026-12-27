import Link from "next/link";

import { KiraMark } from "#components/kira-mark";
import { buttonVariants } from "@kira/ui/components/button";
import { cn } from "@kira/ui/lib/utils";

import { site } from "../../app/site";

const link =
  "flex h-11 items-center rounded-md text-muted-foreground transition-colors hover:text-foreground";

/** The navigation, always at the top. A phone keeps only the documentation and the download. */
export function TopBar() {
  return (
    <header className="sticky top-0 z-50 bg-background px-[max(5vw,1.25rem)]">
      <div className="mx-auto flex h-16 max-w-[1240px] items-center gap-5 text-[0.9375rem] sm:gap-7">
        <a
          href="#top"
          aria-label="Kira, back to the top"
          className="mr-auto flex h-11 items-center gap-2.5 rounded-md text-lg font-bold"
        >
          <KiraMark className="size-5" />
          Kira
        </a>
        <nav aria-label="Main" className="flex items-center gap-5 sm:gap-7">
          <a href="#features" className={cn(link, "max-sm:hidden")}>
            Features
          </a>
          <a href="#shortcuts" className={cn(link, "max-sm:hidden")}>
            Shortcuts
          </a>
          <Link href="/docs" className={link}>
            Docs
          </Link>
          <a
            href={site.repository}
            target="_blank"
            rel="noreferrer"
            className={cn(link, "max-sm:hidden")}
          >
            GitHub
          </a>
        </nav>
        <a
          href="#download"
          className={cn(
            buttonVariants({ variant: "outline" }),
            "h-11 rounded-[10px] px-4 text-[0.9375rem] font-semibold",
          )}
        >
          Download
        </a>
      </div>
    </header>
  );
}
