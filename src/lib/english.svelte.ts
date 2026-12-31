import { getContext, setContext } from "svelte";

/**
 * Whether the English is showing, for the part of a screen that one "EN"
 * button answers for. Whoever draws that part makes one (`ownEnglish`), and
 * the `EnglishButton`, `En` and `English` inside it find it by themselves.
 */
export interface EnglishHelp {
  shown: boolean;
}

const KEY = Symbol("english");
const NONE: Readonly<EnglishHelp> = Object.freeze({ shown: false });

/** For the component that draws the part: call it while it is being set up. */
export function ownEnglish(): EnglishHelp {
  const help = $state<EnglishHelp>({ shown: false });
  return setContext(KEY, help);
}

/** The part of the screen this component is in; one that never shows any outside of all. */
export function englishHere(): EnglishHelp {
  return getContext<EnglishHelp | undefined>(KEY) ?? NONE;
}
