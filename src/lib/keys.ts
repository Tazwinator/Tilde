/**
 * True when a key press is headed for a text field the player is typing in.
 * Window-level shortcuts (Space to replay, digits to pick) must leave those
 * keys alone, or a dictation answer can't contain a space.
 */
export function typingInto(e: KeyboardEvent): boolean {
  const t = e.target;
  return (
    t instanceof HTMLInputElement ||
    t instanceof HTMLTextAreaElement ||
    (t instanceof HTMLElement && t.isContentEditable)
  );
}

type Key = Pick<KeyboardEvent, "key" | "repeat" | "ctrlKey" | "altKey" | "metaKey">;

/**
 * True for a key that is pressed once and by itself. One still held down from
 * the question before would answer every question left, and a shortcut is for
 * the browser: Ctrl+1 goes to the first tab, and is not 1.
 */
function pressed(e: Key): boolean {
  return !e.repeat && !e.ctrlKey && !e.altKey && !e.metaKey;
}

/**
 * The option a digit key picks (0-based), or null if there is no such option.
 * A round can come with fewer than four options, and then "4" picks nothing
 * rather than an answer that isn't on screen. Four is the most any round shows.
 */
export function optionFromKey(e: Key, count: number): number | null {
  if (!pressed(e) || !/^[1-9]$/.test(e.key)) return null;
  const n = Number(e.key);
  return n <= count && n <= 4 ? n - 1 : null;
}

/**
 * What a key press chooses on a question that has, apart from its numbered
 * options, one more choice on a key of its own (`other`: the placement quiz's
 * "No lo sé"): the option's index, `other.choice`, or null for nothing.
 */
export function choiceFromKey(e: Key, count: number, other: { readonly key: string; readonly choice: number }): number | null {
  return pressed(e) && e.key === other.key ? other.choice : optionFromKey(e, count);
}

/**
 * The keys of a round that is played by picking up tiles, in the order the
 * tiles are dealt. The digits are enough for nearly every one; the row of
 * letters below them carries on for the longest sentences.
 */
const TILE_KEYS = "1234567890qwertyuiop";

/** The key that picks up the tile at `index` (0-based), as printed on it; "" for one too many. */
export function tileKey(index: number): string {
  return TILE_KEYS.charAt(index);
}

/** The tile a key press picks up (0-based), or null for none. Caps Lock makes no difference. */
export function tileFromKey(e: Key, count: number): number | null {
  if (!pressed(e) || e.key.length !== 1) return null;
  const index = TILE_KEYS.indexOf(e.key.toLowerCase());
  return index !== -1 && index < count ? index : null;
}

type Press = Key & Pick<KeyboardEvent, "code" | "target">;

/**
 * True when Enter or Space belongs to the control it lands on: a focused
 * button clicks itself, a link is followed, a text field takes the character.
 *
 * It goes by `tagName` rather than `instanceof`, so it runs without a DOM.
 */
export function onControl(e: Pick<KeyboardEvent, "target">): boolean {
  const t = e.target as { tagName?: string; isContentEditable?: boolean } | null;
  if (!t) return false;
  return !!t.isContentEditable || ["BUTTON", "A", "INPUT", "TEXTAREA", "SELECT"].includes((t.tagName ?? "").toUpperCase());
}

/**
 * True when Enter or Space, pressed anywhere on the page, should do the
 * screen's main action. Not a key held down from the screen before (it would
 * skip a card nobody read), not a shortcut with Ctrl/Alt/Meta, and not a
 * press that belongs to the control it lands on.
 */
export function activates(e: Press): boolean {
  if (e.key !== "Enter" && e.key !== " " && e.code !== "Space") return false;
  return pressed(e) && !onControl(e);
}

/**
 * True when a key press asks to hear a dictation again. Plain Space is a space
 * in the box, and Ctrl+Space belongs to some systems (a Mac changes the
 * keyboard's language with it): hence two.
 */
export function replaysDictation(e: Pick<KeyboardEvent, "key" | "code" | "repeat" | "ctrlKey">): boolean {
  return e.ctrlKey && !e.repeat && (e.code === "Space" || e.key === "Enter");
}
