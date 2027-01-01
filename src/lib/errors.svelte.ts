import { describe } from "./errors";

/**
 * The one error the app is currently showing. Pages that can recover handle
 * their own failures; anything else (an unhandled rejection from a call that
 * nobody caught) lands here and the layout shows it with a way out.
 */
export const failure = $state<{ message: string | null }>({ message: null });

export function reportError(e: unknown): void {
  failure.message = describe(e);
}
