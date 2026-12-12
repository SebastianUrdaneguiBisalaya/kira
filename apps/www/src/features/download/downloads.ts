import { site } from "../../app/site";

/** Always the file of the latest published release: the names carry no version. */
const latest = (file: string) => `${site.repository}/releases/latest/download/${file}`;

export const downloads = [
  { system: "macOS, Apple Silicon", file: "macos-apple-silicon.dmg" },
  { system: "macOS, Intel", file: "macos-intel.dmg" },
  { system: "Windows", file: "windows-x64.exe" },
  { system: "Linux", file: "linux-x64.AppImage" },
  { system: "Debian and Ubuntu", file: "linux-x64.deb" },
].map(({ system, file }) => ({
  system,
  extension: file.slice(file.indexOf(".")),
  href: latest(`Kira_${file}`),
}));

export const projectLinks = [
  { label: "GitHub", href: site.repository },
  { label: "Contributing", href: `${site.repository}/blob/main/CONTRIBUTING.md` },
  { label: "Security", href: `${site.repository}/blob/main/SECURITY.md` },
  { label: "License", href: `${site.repository}/blob/main/LICENSE` },
];
