// How fast Tilde speaks, as Ajustes and the 🐢 offer it. No `$lib` imports at
// runtime, so `node --test` can load this file as it is.
import type { Bilingual, Pace } from "./contract";

/** From normal down. `mark` is what fits on the 🐢. */
export const PACES: readonly { id: Pace; name: Bilingual; mark: string }[] = [
  { id: "normal", name: { es: "Normal", en: "Normal" }, mark: "" },
  { id: "slow", name: { es: "30\u00a0% más lenta", en: "30% slower" }, mark: "−30%" },
  { id: "slower", name: { es: "50\u00a0% más lenta", en: "50% slower" }, mark: "−50%" },
];

/** What one more press on the 🐢 brings: slower, slower still, and back to normal. */
export function nextPace(pace: Pace): Pace {
  return PACES[(PACES.findIndex((p) => p.id === pace) + 1) % PACES.length].id;
}
