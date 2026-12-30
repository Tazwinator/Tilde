/**
 * What the player can say happened, once a miss doesn't count any more. No
 * runtime imports: `node --test` loads it as it is.
 */
import type { Round, UndoReason } from "./contract";

export interface Reason {
  reason: UndoReason;
  label: string;
}

const HEARD: readonly Round["type"][] = ["listen", "listen_type"];
const TYPED: readonly Round["type"][] = ["listen_type", "write", "conjugation"];

/** The reasons that make sense for a round; none for a card the player graded. */
export function reasonsFor(type: Round["type"]): Reason[] {
  // nobody but the player said it was wrong
  if (type === "review_card") return [];
  const reasons: Reason[] = [{ reason: "also_right", label: "Mi respuesta también vale" }];
  if (HEARD.includes(type)) reasons.push({ reason: "not_heard", label: "No se oía bien" });
  reasons.push({
    reason: "slip",
    label: TYPED.includes(type) ? "Me he equivocado al escribir" : "Me he equivocado al pulsar",
  });
  return reasons;
}
