import { Hero } from "../features/hero/hero";
import { CommandBar } from "../features/navigation/command-bar";

export default function Home() {
  return (
    <>
      <main>
        <Hero />
      </main>
      <CommandBar />
    </>
  );
}
