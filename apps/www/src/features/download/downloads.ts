import { site } from "../../app/site";

export const releases = `${site.repository}/releases`;

export const downloads = [
  { system: "macOS, Apple Silicon", file: ".dmg" },
  { system: "macOS, Intel", file: ".dmg" },
  { system: "Windows", file: ".exe" },
  { system: "Linux", file: ".AppImage" },
  { system: "Debian and Ubuntu", file: ".deb" },
];

export const projectLinks = [
  { label: "GitHub", href: site.repository },
  { label: "Contributing", href: `${site.repository}/blob/main/CONTRIBUTING.md` },
  { label: "Security", href: `${site.repository}/blob/main/SECURITY.md` },
  { label: "License", href: `${site.repository}/blob/main/LICENSE` },
];
