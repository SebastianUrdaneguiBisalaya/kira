import { FeaturePane } from "./feature-pane";
import { panes } from "./panes";

/** What the app does, one screen for each feature, the words changing side on each. */
export function Showcase() {
  return (
    <section id="features" aria-label="Features" className="bg-[#101012]">
      {panes.map((pane, index) => (
        <FeaturePane key={pane.id} pane={pane} reversed={index % 2 === 1} />
      ))}
    </section>
  );
}
