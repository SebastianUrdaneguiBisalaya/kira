import { AppWindow } from "#components/app-window/app-window";

import { DownloadFooter } from "../../features/download/download-footer";
import { Hero } from "../../features/hero/hero";
import { CommandBar } from "../../features/navigation/command-bar";
import { Requirements } from "../../features/requirements/requirements";
import { Showcase } from "../../features/showcase/showcase";
import { SmallerParts } from "../../features/smaller-parts/smaller-parts";
import { Workflow } from "../../features/workflow/workflow";

export default function Home() {
  return (
    <>
      <main>
        <Hero>
          <div
            data-hero="window"
            className="h-svh w-full px-2 py-3 motion-reduce:pb-[5.5rem] sm:px-4"
          >
            <AppWindow />
          </div>
        </Hero>
        <Workflow />
        <Showcase />
        <SmallerParts />
        <Requirements />
      </main>
      <DownloadFooter />
      <CommandBar />
    </>
  );
}
