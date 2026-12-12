import { AppWindow } from "#components/app-window/app-window";

import { Hero } from "../features/hero/hero";
import { CommandBar } from "../features/navigation/command-bar";
import { Showcase } from "../features/showcase/showcase";
import { Workflow } from "../features/workflow/workflow";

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
      </main>
      <CommandBar />
    </>
  );
}
