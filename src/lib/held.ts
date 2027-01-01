/**
 * What the player can say happened, once a miss doesn't count any more. No
 * runtime imports: `node --test` loads it as it is.
 */
import type { Bilingual, Round, UndoReason } from "./contract";

export interface Reason {
  reason: UndoReason;
  label: Bilingual;
}

const HEARD: readonly Round["type"][] = ["listen", "listen_type"];
const TYPED: readonly Round["type"][] = ["listen_type", "write", "conjugation"];

/**
 * The reasons that make sense for a round; none for a card the player graded.
 * `dontKnow`: they answered "No lo sé", so there is no answer that may be
 * right too, and a slip was one of the finger.
 */
export function reasonsFor(type: Round["type"], dontKnow = false): Reason[] {
  // nobody but the player said it was wrong
  if (type === "review_card") return [];
  const reasons: Reason[] = [];
  if (!dontKnow) reasons.push({ reason: "also_right", label: { es: "Mi respuesta también vale", en: "My answer is right too" } });
  if (HEARD.includes(type)) reasons.push({ reason: "not_heard", label: { es: "No se oía bien", en: "I couldn't hear it well" } });
  reasons.push({
    reason: "slip",
    label: TYPED.includes(type) && !dontKnow
      ? { es: "Me he equivocado al escribir", en: "I made a typing mistake" }
      : { es: "Me he equivocado al pulsar", en: "I tapped the wrong one" },
  });
  return reasons;
}
