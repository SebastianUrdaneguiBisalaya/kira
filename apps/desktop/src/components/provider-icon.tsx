import { ClaudeAI, OpenAIDark, OpenAILight } from "@ridemountainpig/svgl-react";
import type { ComponentType, SVGProps } from "react";

type Icon = ComponentType<SVGProps<SVGSVGElement>>;

/** The icon of each provider's model, for light and dark backgrounds. */
const icons: Record<string, { light: Icon; dark: Icon }> = {
  claude: { light: ClaudeAI, dark: ClaudeAI },
  codex: { light: OpenAILight, dark: OpenAIDark },
};

/** The mark of the company behind a provider's models. Nothing for a provider without one. */
export function ProviderIcon({ provider, className }: { provider: string; className?: string }) {
  const found = icons[provider];
  if (!found) {
    return null;
  }
  return (
    <>
      <found.light aria-hidden="true" className={`${className ?? ""} dark:hidden`} />
      <found.dark aria-hidden="true" className={`${className ?? ""} hidden dark:block`} />
    </>
  );
}
