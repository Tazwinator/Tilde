<script lang="ts">
  import { onMount, type Snippet } from "svelte";
  import En from "$lib/components/En.svelte";
  import Letters from "$lib/components/Letters.svelte";
  import type { Verdict } from "$lib/grading";
  import { activates } from "$lib/keys";
  import { onTouch } from "$lib/screen";

  // The box that an answer is typed into, and the ways to hand it in, for
  // every round that has one.
  let {
    typed = $bindable(),
    verdict,
    ariaLabel,
    placeholder,
    onCheck,
    onDontKnow,
    quiet = false,
    children,
  }: {
    typed: string;
    /** null until it is answered */
    verdict: Verdict | null;
    ariaLabel: string;
    placeholder: string;
    /** something has been typed, and that is the answer */
    onCheck: () => void;
    /** "No lo sé": a miss, but nobody has to make something up for it */
    onDontKnow: () => void;
    /** the sidecar's: small, and the box keeps the focus for the page's keys */
    quiet?: boolean;
    /** what is said about the answer, once there is one */
    children?: Snippet;
  } = $props();

  let box = $state<HTMLTextAreaElement>();

  // a typing round is ready to be typed into
  onMount(() => box?.focus());

  /** For who has left the box for a button: back to typing. */
  export function focus() {
    if (verdict === null) box?.focus();
  }

  function check() {
    if (verdict !== null || typed.trim() === "") return;
    onCheck();
    // the keyboard of a phone would cover what is said about the answer
    if (onTouch()) box?.blur();
  }

  function dontKnow() {
    if (verdict !== null) return;
    onDontKnow();
    if (onTouch()) box?.blur();
  }

  // A box that grows with the sentence has lines, but an answer has only one:
  // Enter hands it in. By what it would do rather than by its key, which a
  // phone's keyboard doesn't always tell.
  function onBeforeInput(e: InputEvent) {
    if (e.inputType !== "insertLineBreak" && e.inputType !== "insertParagraph") return;
    e.preventDefault();
    check();
  }

  // Enter with the focus nowhere in particular
  function onKey(e: KeyboardEvent) {
    if (!quiet && e.key === "Enter" && activates(e)) check();
  }
</script>

<svelte:window onkeydown={onKey} />

<!-- The box shakes, not the text area: WebKit moves the text of an animated
  one down. The text area lies over a copy of its text, which makes the box as
  high as it takes to read all of it. -->
<div class="grid {quiet ? 'text-2xl' : 'text-2xl font-bold phone:text-xl'}" class:anim-shake={verdict === "wrong" && !quiet}>
  <div
    class="invisible col-start-1 row-start-1 border-2 text-center break-words whitespace-pre-wrap {quiet ? 'px-5 py-4 phone:py-3' : 'px-6 py-5 phone:px-3 phone:py-3'}"
    aria-hidden="true"
  >{typed || placeholder}&#8203;</div>
  <textarea
    bind:this={box}
    bind:value={typed}
    rows="1"
    disabled={verdict !== null && !quiet}
    readonly={verdict !== null}
    autocomplete="off"
    autocapitalize="off"
    {...{ autocorrect: "off" }}
    spellcheck="false"
    enterkeyhint="done"
    lang="es"
    class="col-start-1 row-start-1 w-full scroll-mb-16 resize-none overflow-hidden border-2 text-center break-words outline-none transition-colors disabled:opacity-100 disabled:[-webkit-text-fill-color:currentcolor]
      {quiet ? 'rounded-2xl px-5 py-4 phone:py-3' : 'rounded-3xl px-6 py-5 phone:px-3 phone:py-3'}
      {verdict === null
      ? 'border-white/15 bg-white/5 focus:border-grape-400'
      : verdict === 'wrong'
        ? 'border-coral-500 bg-coral-500/15'
        : 'border-lime-500 bg-lime-500/15'}"
    placeholder={verdict === null ? placeholder : ""}
    aria-label={ariaLabel}
    onbeforeinput={onBeforeInput}
  ></textarea>
</div>

{#if verdict === null}
  <div class="mt-3 phone:mt-2"><Letters {box} {quiet} /></div>
  <div class="mt-4 flex phone:mt-3 {quiet ? 'justify-center gap-2' : 'gap-3'}">
    <button
      type="button"
      class="pressable {quiet
        ? 'px-3 py-1 text-base text-white/50 underline underline-offset-4 hover:text-white/80 touch:py-2.5'
        : 'flex-1 rounded-3xl bg-white/10 px-3 py-3.5 text-lg font-bold text-white/70 hover:bg-white/20 hover:text-white'}"
      onclick={dontKnow}
    >
      {quiet ? "no lo sé" : "No lo sé"}<En text="I don't know" plain small />
    </button>
    <!-- in the sidecar Enter does it, but not everybody has one -->
    <button
      type="button"
      class="pressable disabled:opacity-40 {quiet
        ? 'touch-only rounded-full bg-white/10 px-10 py-2.5 text-lg hover:bg-white/20'
        : 'flex-2 rounded-3xl bg-gradient-to-r from-grape-500 to-fuchsia-500 px-3 py-3.5 text-xl font-extrabold shadow-lg shadow-grape-500/30 hover:brightness-110'}"
      disabled={typed.trim() === ""}
      onclick={check}
    >
      {quiet ? "comprobar" : "Comprobar"} <span class="key-hint">(Enter)</span><En text="Check" plain small />
    </button>
  </div>
{:else}
  {@render children?.()}
{/if}
