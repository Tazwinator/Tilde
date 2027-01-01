import { api } from "./api";
import { browserStore, createOutbox } from "./outbox";

/**
 * What the player has answered and Tilde doesn't have yet: how many answers,
 * and what keeps them. `Unsent.svelte` shows it on every page.
 */
export const unsent = $state<{ answers: number; trouble: string | null }>({ answers: 0, trouble: null });

/** The app's one outbox: it lives here, not in a page, so that leaving a session doesn't stop it. */
export const outbox = createOutbox({
  api,
  clock: {
    setTimeout: (fn, ms) => setTimeout(fn, ms),
    clearTimeout: (id) => clearTimeout(id as ReturnType<typeof setTimeout>),
  },
  store: browserStore(() => localStorage),
  onChange(answers, trouble) {
    unsent.answers = answers;
    unsent.trouble = trouble;
  },
});
