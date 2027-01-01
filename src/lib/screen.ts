/**
 * The screens that a page behaves differently on, and not only looks it: each
 * as the media query of a variant in app.css (tests/css.test.ts holds the two
 * together).
 */

/** What `touch:` is in app.css: fingers, on a screen of any size. */
export const TOUCH = "(pointer: coarse)";

/** True where the keyboard is on the screen, and covers a good part of it. */
export function onTouch(): boolean {
  return matchMedia(TOUCH).matches;
}

/** What `stacked:` is in app.css: too narrow for a list with a card beside it. */
export const STACKED = "(width < 64rem), (height < 500px)";

/** True where a page has one column, and a card takes the place of its list. */
export function isStacked(): boolean {
  return matchMedia(STACKED).matches;
}
