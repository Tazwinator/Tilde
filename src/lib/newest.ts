import { updated } from "$app/state";

/**
 * Loads the page again if the server has another Tilde by now than the one
 * this page came with. A page can stay open for days, on a phone above all,
 * and an old one doesn't know the rounds that a newer server sends. Only call
 * it where nothing is under way that a reload would end.
 */
export async function loadNewest(): Promise<void> {
  if (await updated.check()) location.reload();
}
