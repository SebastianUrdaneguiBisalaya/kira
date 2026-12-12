/** Sets how much of the chosen color the interface gets, as a percentage of the designed amount. */
export function paintTintStrength(percent: number) {
  document.documentElement.style.setProperty("--tint-k", String(percent / 100));
}
