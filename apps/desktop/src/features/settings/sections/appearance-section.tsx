import { useMemo } from "react";

import { ChoiceSelect } from "#components/choice-select";
import { localeNames, locales } from "@kira/i18n";
import type { Locale } from "@kira/i18n";
import type {
  CodeFont,
  FontSize,
  HeadingFont,
  HeatmapPalette,
  InterfaceFont,
  Theme,
} from "@kira/ipc";

import { save, usePreferences, useText } from "../../preferences/store";
import { SettingRow, SettingsSection } from "../setting-row";
import { TintPicker } from "../tint-picker";
import { TintStrengthSlider } from "../tint-strength-slider";

const themes: Theme[] = ["system", "dark", "light"];
const interfaceFonts: { value: InterfaceFont; label: string }[] = [
  { value: "manrope", label: "Manrope" },
  { value: "inter", label: "Inter" },
  { value: "geist", label: "Geist" },
];
const codeFonts: { value: CodeFont; label: string }[] = [
  { value: "cascadiaCode", label: "Cascadia Code" },
  { value: "jetBrainsMono", label: "JetBrains Mono" },
  { value: "geistMono", label: "Geist Mono" },
];
const headingFonts: { value: HeadingFont; label: string }[] = [
  { value: "spaceGrotesk", label: "Space Grotesk" },
  { value: "cascadiaCode", label: "Cascadia Code" },
  { value: "manrope", label: "Manrope" },
  { value: "inter", label: "Inter" },
  { value: "geist", label: "Geist" },
];
const fontSizes: FontSize[] = ["small", "medium", "large", "extraLarge"];
const palettes: HeatmapPalette[] = ["green", "blue", "purple", "orange"];

/** Theme, color, language, fonts, text size and heatmap colors. */
export function AppearanceSection() {
  const t = useText();
  const theme = usePreferences((state) => state.saved?.theme ?? state.theme);
  const locale = usePreferences((state) => state.saved?.locale ?? null);

  const interfaceFont = usePreferences((state) => state.saved?.interfaceFont ?? "manrope");
  const codeFont = usePreferences((state) => state.saved?.codeFont ?? "cascadiaCode");
  const headingFont = usePreferences((state) => state.saved?.headingFont ?? "spaceGrotesk");
  const fontSize = usePreferences((state) => state.saved?.fontSize ?? "medium");
  const palette = usePreferences((state) => state.saved?.heatmapPalette ?? "green");

  const sizeItems = useMemo(
    () => fontSizes.map((value) => ({ value, label: t(`settings.appearance.fontSize.${value}`) })),
    [t],
  );
  const paletteItems = useMemo(
    () => palettes.map((value) => ({ value, label: t(`settings.appearance.heatmap.${value}`) })),
    [t],
  );
  const themeItems = useMemo(
    () => themes.map((value) => ({ value, label: t(`theme.${value}`) })),
    [t],
  );
  const localeItems = useMemo(
    () => [
      { value: null, label: t("settings.appearance.systemLanguage") },
      ...locales.map((value): { value: Locale | null; label: string } => ({
        value,
        label: localeNames[value],
      })),
    ],
    [t],
  );

  return (
    <SettingsSection title={t("settings.appearance")}>
      <SettingRow title={t("theme.label")} description={t("settings.appearance.theme.hint")}>
        <ChoiceSelect
          label={t("theme.label")}
          value={theme}
          items={themeItems}
          onChange={(value) => save({ theme: value })}
        />
      </SettingRow>
      <div className="min-w-0 border-t">
        <SettingRow
          title={t("settings.appearance.tint")}
          description={t("settings.appearance.tint.hint")}
        />
        <TintPicker />
      </div>
      <SettingRow
        title={t("settings.appearance.tintStrength")}
        description={t("settings.appearance.tintStrength.hint")}
      >
        <TintStrengthSlider />
      </SettingRow>
      <SettingRow title={t("language.label")} description={t("settings.appearance.language.hint")}>
        <ChoiceSelect
          label={t("language.label")}
          value={locale}
          items={localeItems}
          onChange={(value) => save({ locale: value })}
        />
      </SettingRow>
      <SettingRow
        title={t("settings.appearance.interfaceFont")}
        description={t("settings.appearance.interfaceFont.hint")}
      >
        <ChoiceSelect
          label={t("settings.appearance.interfaceFont")}
          value={interfaceFont}
          items={interfaceFonts}
          onChange={(value) => save({ interfaceFont: value })}
        />
      </SettingRow>
      <SettingRow
        title={t("settings.appearance.codeFont")}
        description={t("settings.appearance.codeFont.hint")}
      >
        <ChoiceSelect
          label={t("settings.appearance.codeFont")}
          value={codeFont}
          items={codeFonts}
          onChange={(value) => save({ codeFont: value })}
        />
      </SettingRow>
      <SettingRow
        title={t("settings.appearance.headingFont")}
        description={t("settings.appearance.headingFont.hint")}
      >
        <ChoiceSelect
          label={t("settings.appearance.headingFont")}
          value={headingFont}
          items={headingFonts}
          onChange={(value) => save({ headingFont: value })}
        />
      </SettingRow>
      <SettingRow
        title={t("settings.appearance.fontSize")}
        description={t("settings.appearance.fontSize.hint")}
      >
        <ChoiceSelect
          label={t("settings.appearance.fontSize")}
          value={fontSize}
          items={sizeItems}
          onChange={(value) => save({ fontSize: value })}
        />
      </SettingRow>
      <SettingRow
        title={t("settings.appearance.heatmap")}
        description={t("settings.appearance.heatmap.hint")}
      >
        <ChoiceSelect
          label={t("settings.appearance.heatmap")}
          value={palette}
          items={paletteItems}
          onChange={(value) => save({ heatmapPalette: value })}
        />
      </SettingRow>
    </SettingsSection>
  );
}
