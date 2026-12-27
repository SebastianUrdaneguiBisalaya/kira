import { DownloadFooter } from "../../features/download/download-footer";
import { Hero } from "../../features/hero/hero";
import { TopBar } from "../../features/navigation/top-bar";
import { Requirements } from "../../features/requirements/requirements";
import { Showcase } from "../../features/showcase/showcase";
import { SmallerParts } from "../../features/smaller-parts/smaller-parts";

export default function Home() {
  return (
    <>
      <TopBar />
      <main>
        <Hero />
        <Showcase />
        <SmallerParts />
        <Requirements />
      </main>
      <DownloadFooter />
    </>
  );
}
