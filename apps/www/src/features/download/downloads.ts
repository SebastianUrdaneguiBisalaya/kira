import { site } from "../../app/site";

/** Always the file of the latest published release: the names carry no version. */
const latest = (file: string) => `${site.repository}/releases/latest/download/${file}`;

/** A system without `ready` is listed but cannot be downloaded: its build is not validated yet. */
export const downloads = [
  { system: "macOS, Apple Silicon", file: "macos-apple-silicon.dmg", ready: true },
  { system: "macOS, Intel", file: "macos-intel.dmg", ready: true },
  { system: "Windows", file: "windows-x64.exe", ready: true },
  { system: "Linux", file: "linux-x64.AppImage", ready: false },
  { system: "Debian and Ubuntu", file: "linux-x64.deb", ready: false },
].map(({ system, file, ready }) => ({
  system,
  extension: file.slice(file.indexOf(".")),
  href: ready ? latest(`Kira_${file}`) : null,
}));

export const projectLinks = [
  { label: "GitHub", href: site.repository },
  { label: "Contributing", href: `${site.repository}/blob/main/CONTRIBUTING.md` },
  { label: "Security", href: `${site.repository}/blob/main/SECURITY.md` },
  { label: "License", href: `${site.repository}/blob/main/LICENSE` },
];
