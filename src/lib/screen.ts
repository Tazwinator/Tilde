/**
 * The screens where the nav is a bar at the bottom, as a media query: the
 * same one as `phone:` in app.css (tests/css.test.ts holds the two together).
 */
export const PHONE = "(width < 48rem), (height < 500px)";

/** True on a phone, or in a window as small as one's. */
export function onPhone(): boolean {
  return matchMedia(PHONE).matches;
}
