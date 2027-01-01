import { goto } from "$app/navigation";
import type { BeforeNavigate } from "@sveltejs/kit";

/**
 * A phone has no Esc: what closes things there is Back, its gesture or its
 * button. So whatever is open over the page (a dialog, "Más", the panel of a
 * word) says how it is closed, and Back closes the last of them instead of
 * leaving the page.
 */
const open: (() => void)[] = [];

/**
 * What Chrome on Android has for this. It is told of Back before the history
 * is, and so also on the first page after Tilde was opened, where Back would
 * otherwise be the way out of it. TypeScript doesn't know it yet.
 */
declare class CloseWatcher extends EventTarget {
  onclose: (() => void) | null;
  destroy(): void;
}

/** Something has opened over the page, and `close` closes it. What comes back says that it is gone. */
export function closesOnBack(close: () => void): () => void {
  open.push(close);
  const watcher = typeof CloseWatcher === "undefined" ? null : new CloseWatcher();
  if (watcher) watcher.onclose = close;
  return () => {
    watcher?.destroy();
    const at = open.lastIndexOf(close);
    if (at !== -1) open.splice(at, 1);
  };
}

// Navigations that have been stopped. The layout is told of each one, and so is
// a page with something of its own to do on leaving: for both it is the same
// Back, which closes one thing.
const stopped = new WeakSet<object>();

/**
 * For `beforeNavigate`, before anything else: true if the page stays, because
 * Back has closed something on it, or because `hold` has stopped it.
 */
export function stays(nav: BeforeNavigate): boolean {
  if (stopped.has(nav)) return true;
  const close = nav.type === "popstate" ? open.at(-1) : undefined;
  if (!close) return false;
  stopped.add(nav);
  nav.cancel();
  close();
  return true;
}

/** True for a way out past the page's own buttons, which a thumb can hit by accident: Back, or a link. */
export function strays(nav: BeforeNavigate): boolean {
  return nav.type === "popstate" || nav.type === "link";
}

/** Stops a navigation, so that the player can be asked first. What comes back goes where they were going. */
export function hold(nav: BeforeNavigate): () => void {
  stopped.add(nav);
  nav.cancel();
  if (nav.type === "popstate") return () => history.go(nav.delta);
  const url = nav.to?.url;
  return () => url && void goto(url);
}
