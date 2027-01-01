/**
 * The letters that an English keyboard lacks, for the boxes where Spanish is
 * typed. Each has a button (`Letters.svelte`), and with the keyboard alone an
 * apostrophe gives the letter before it its mark: "an'o" is "año".
 */

/** In the order of the buttons: the "ñ" first, as it is missed the most. */
export const LETTERS = ["ñ", "á", "é", "í", "ó", "ú", "ü"] as const;

const MARKED: Readonly<Record<string, string>> = { n: "ñ", a: "á", e: "é", i: "í", o: "ó", u: "ú", ú: "ü" };

/** What a letter becomes with an apostrophe after it; null if it takes no mark. */
export function marked(letter: string): string | null {
  const small = letter.toLowerCase();
  const to = MARKED[small];
  if (!to) return null;
  return letter === small ? to : to.toUpperCase();
}

type Box = Pick<HTMLInputElement | HTMLTextAreaElement, "value" | "selectionStart" | "selectionEnd" | "setRangeText" | "dispatchEvent">;

/** Writes a letter where the cursor is, or over what is selected, as the keyboard would. */
export function write(box: Box, letter: string): void {
  box.setRangeText(letter, box.selectionStart ?? box.value.length, box.selectionEnd ?? box.value.length, "end");
  box.dispatchEvent(new Event("input", { bubbles: true }));
}

/**
 * An apostrophe, typed: gives the letter before the cursor its mark. False if
 * there is none that takes one, and then it is an apostrophe like any other.
 * (No Spanish word has any.)
 */
export function markBefore(box: Box): boolean {
  const at = box.selectionStart;
  if (!at || at !== box.selectionEnd) return false;
  const to = marked(box.value.charAt(at - 1));
  if (!to) return false;
  box.setRangeText(to, at - 1, at, "end");
  box.dispatchEvent(new Event("input", { bubbles: true }));
  return true;
}
