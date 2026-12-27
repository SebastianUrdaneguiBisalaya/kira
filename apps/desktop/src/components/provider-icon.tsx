import {
  ClaudeAI,
  GoogleAntigravity,
  OpenAIDark,
  OpenAILight,
  OpenCodeDark,
  OpenCodeLight,
} from "@ridemountainpig/svgl-react";
import type { ComponentType, SVGProps } from "react";

type Icon = ComponentType<SVGProps<SVGSVGElement>>;

/** The icon of each provider's model, for light and dark backgrounds. */
const icons: Record<string, { light: Icon; dark: Icon }> = {
  claude: { light: ClaudeAI, dark: ClaudeAI },
  codex: { light: OpenAILight, dark: OpenAIDark },
  antigravity: { light: GoogleAntigravity, dark: GoogleAntigravity },
  opencode: { light: OpenCodeLight, dark: OpenCodeDark },
};

/**
 * The mark of the company behind a provider's models. Nothing for a provider without one. One that
 * suits both themes is drawn once: its masks are found by id, and a hidden copy with the same ids
 * would leave the visible one blank.
 */
export function ProviderIcon({ provider, className }: { provider: string; className?: string }) {
  const found = icons[provider];
  if (!found) {
    return null;
  }
  if (found.light === found.dark) {
    return <found.light aria-hidden="true" className={className} />;
  }
  return (
    <>
      <found.light aria-hidden="true" className={`${className ?? ""} dark:hidden`} />
      <found.dark aria-hidden="true" className={`${className ?? ""} hidden dark:block`} />
    </>
  );
}
