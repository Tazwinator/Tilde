<script lang="ts">
  import { onDestroy } from "svelte";
  import { open as pickFolder } from "@tauri-apps/plugin-dialog";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import { api, inBrowser } from "$lib/api";
  import { playRoundAudio, stopAudio } from "$lib/audio";
  import { copyText } from "$lib/clipboard";
  import { gameLabel } from "$lib/defs";
  import { describeDisputed, disputedAsText } from "$lib/disputed";
  import { reportError } from "$lib/errors.svelte";
  import { errorInEnglish } from "$lib/errors";
  import { plural } from "$lib/format";
  import { canRecord } from "$lib/mic";
  import { PACES } from "$lib/pace";
  import { setSfxEnabled } from "$lib/sfx";
  import En from "$lib/components/En.svelte";
  import EnglishButton from "$lib/components/EnglishButton.svelte";
  import EnglishPart from "$lib/components/EnglishPart.svelte";
  import Modal from "$lib/components/Modal.svelte";
  import PageTitle from "$lib/components/PageTitle.svelte";
  import Section from "$lib/components/Section.svelte";
  import type { BackupFolder, BackupInfo, BackupKind, Bilingual, Disputed, Settings, TtsInfo } from "$lib/contract";

  const KIND_LABEL: Record<BackupKind, Bilingual> = {
    manual: { es: "Exportada", en: "Exported" },
    auto: { es: "Automática", en: "Automatic" },
    "before-reset": { es: "Antes de reiniciar", en: "Before starting over" },
    "before-restore": { es: "Antes de restaurar", en: "Before restoring" },
    "before-update": { es: "Antes de actualizar", en: "Before an update" },
  };
  type Switch = "soundEnabled" | "speakingEnabled" | "missionsEnabled";
  const LENGTHS = [
    { id: "quick", es: "Rápida · 3 min", en: "Quick" },
    { id: "standard", es: "Normal · 6 min", en: "Normal" },
    { id: "deep", es: "Profunda · 12 min", en: "Deep" },
  ];

  let settings = $state<Settings | null>(null);
  let tts = $state<TtsInfo | null>(null);
  let credits = $state("");
  let folder = $state<BackupFolder | null>(null);
  let showAllBackups = $state(false);
  let disputed = $state<Disputed[]>([]);
  let copiedFlash = $state(false);
  let backupPath = $state<string | null>(null);
  let savedFlash = $state(false);
  /** `from`: the backup, if it is one from the list */
  let restoreFrom = $state<{ label: Bilingual; from: BackupInfo | null; run: () => Promise<void> } | null>(null);
  let showReset = $state(false);
  let showReset2 = $state(false);
  let overlay = $state<Bilingual | null>(null);
  // "Borrar todo" comes up where "Sí, confirmo" was: a double tap on that
  // must not go through both.
  let resetReady = $state(false);
  $effect(() => {
    resetReady = false;
    if (!showReset2) return;
    const timer = setTimeout(() => (resetReady = true), 1000);
    return () => clearTimeout(timer);
  });
  let fileInput: HTMLInputElement | undefined = $state();

  const shownBackups = $derived(folder ? (showAllBackups ? folder.backups : folder.backups.slice(0, 5)) : []);

  $effect(() => {
    void (async () => {
      settings = await api.getSettings();
      tts = await api.ttsInfo();
      credits = await api.contentCredits();
      disputed = await api.disputedList();
      // last: it may be on a drive that takes its time, or isn't there
      folder = await api.backupFolder();
    })();
  });

  onDestroy(stopAudio);

  function kindOf(b: BackupInfo): Bilingual {
    return KIND_LABEL[b.kind] ?? { es: b.kind, en: b.kind };
  }

  function whenAt(unixSeconds: number): string {
    return new Date(unixSeconds * 1000).toLocaleString("es-ES", { dateStyle: "medium", timeStyle: "short" });
  }

  function when(b: BackupInfo): string {
    return whenAt(b.createdAt);
  }

  async function save() {
    if (!settings) return;
    try {
      // what comes back is what was stored: the form and the sound follow that
      settings = await api.setSettings({ ...settings });
      setSfxEnabled(settings.soundEnabled);
      savedFlash = true;
      setTimeout(() => (savedFlash = false), 1500);
    } catch (e) {
      reportError(e);
      // never show a value that isn't saved
      settings = await api.getSettings();
    }
  }

  function asText(d: Disputed): string {
    return disputedAsText(d, gameLabel(d.roundType).es, whenAt(d.at));
  }

  async function copyDisputed(which: Disputed[]) {
    if (!(await copyText(which.map(asText).join("\n\n")))) {
      reportError("No se ha podido copiar.");
      return;
    }
    copiedFlash = true;
    setTimeout(() => (copiedFlash = false), 1500);
  }

  async function removeDisputed(d: Disputed) {
    try {
      await api.removeDisputed(d.id);
      disputed = disputed.filter((other) => other.id !== d.id);
    } catch (e) {
      reportError(e);
    }
  }

  async function chooseFolder() {
    const dir = await pickFolder({ directory: true, defaultPath: folder?.dir, title: "Carpeta para las copias de Tilde" });
    if (typeof dir !== "string") return;
    try {
      folder = await api.setBackupFolder(dir);
    } catch (e) {
      reportError(e);
    }
  }

  async function useDefaultFolder() {
    try {
      folder = await api.setBackupFolder(null);
    } catch (e) {
      reportError(e);
    }
  }

  /** In a browser the backup folder is on the server: hand the file over. */
  function download(path: string) {
    const a = document.createElement("a");
    a.href = api.backupDownloadUrl(path);
    a.download = "";
    a.click();
  }

  async function exportBackup() {
    try {
      backupPath = await api.exportBackup();
      if (inBrowser) download(backupPath);
      folder = await api.backupFolder();
    } catch (e) {
      reportError(e);
    }
  }

  function onRestoreFile(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    restoreFrom = {
      label: { es: file.name, en: file.name },
      from: null,
      run: () => api.importBackup(file),
    };
  }

  /** Puts another progress in place of this one, with the screen covered
   * meanwhile: whatever was done on it would be done to neither. */
  async function replace(busy: Bilingual, done: Bilingual, run: () => Promise<void>) {
    overlay = busy;
    try {
      await run();
    } catch (e) {
      overlay = null;
      reportError(e);
      return;
    }
    overlay = done;
    setTimeout(() => (location.href = "/"), 1400);
  }

  function doRestore() {
    const chosen = restoreFrom;
    restoreFrom = null;
    if (chosen) void replace({ es: "Restaurando…", en: "Restoring…" }, { es: "Progreso restaurado ✓", en: "Progress restored" }, chosen.run);
  }

  function doReset() {
    showReset2 = false;
    void replace({ es: "Guardando una copia…", en: "Making a backup…" }, { es: "Empezando de cero… 🌱", en: "Starting from zero…" }, () => api.resetProgress());
  }

  function flip(key: Switch) {
    if (!settings) return;
    settings[key] = !settings[key];
    void save();
  }
</script>

<PageTitle is="Ajustes" />

{#snippet toggle(key: Switch, label: string)}
  {@const on = settings?.[key] ?? false}
  <button
    role="switch"
    aria-checked={on}
    aria-label={label}
    class="relative h-9 min-h-0 w-16 shrink-0 rounded-full transition-colors after:absolute after:-inset-2 {on ? 'bg-lime-500' : 'bg-white/15'}"
    onclick={() => flip(key)}
  >
    <span class="absolute top-1 h-7 w-7 rounded-full bg-white shadow transition-all {on ? 'left-8' : 'left-1'}"></span>
  </button>
{/snippet}

<div class="flex flex-col gap-6">
  <EnglishPart>
    <header class="flex items-start gap-3">
      <h1 class="min-w-0 flex-1 text-4xl font-extrabold phone:text-3xl">Ajustes ⚙️<En text="Settings" /></h1>
      <span class="mt-1.5"><EnglishButton /></span>
    </header>
  </EnglishPart>

  {#if settings}
    <!-- Definition language -->
    <Section title={{ es: "Idioma de las definiciones", en: "Language of the definitions" }}>
      <p class="mt-1 text-base text-white/60">
        ¿Traducciones en inglés o definiciones en español? Las definiciones vienen del Wikcionario; si una palabra aún no
        tiene, sale en inglés.
        <En
          text="What a word means can be said in English or in Spanish. The Spanish definitions come from Wiktionary; a word that has none yet shows its English."
        />
      </p>
      <div class="mt-4 flex gap-3 max-sm:flex-col">
        <button
          class="pressable rounded-2xl px-6 py-3 text-lg font-extrabold transition-colors
            {settings.definitionLang === 'en' ? 'bg-grape-500 text-white' : 'bg-white/10 text-white/60 hover:bg-white/20'}"
          onclick={() => {
            settings!.definitionLang = "en";
            void save();
          }}
        >
          🇬🇧 Inglés primero<En text="English first" plain small />
        </button>
        <button
          class="pressable rounded-2xl px-6 py-3 text-lg font-extrabold transition-colors
            {settings.definitionLang === 'es' ? 'bg-grape-500 text-white' : 'bg-white/10 text-white/60 hover:bg-white/20'}"
          onclick={() => {
            settings!.definitionLang = "es";
            void save();
          }}
        >
          🇪🇸 Español primero<En text="Spanish first" plain small />
        </button>
      </div>
    </Section>

    <!-- Session length -->
    <Section title={{ es: "Sesión por defecto", en: "The session that «Jugar» starts" }}>
      <div class="mt-4 flex gap-3 max-sm:flex-col">
        {#each LENGTHS as opt (opt.id)}
          <button
            class="pressable rounded-2xl px-5 py-3 text-lg font-bold transition-colors
              {settings.sessionLength === opt.id ? 'bg-grape-500 text-white' : 'bg-white/10 text-white/60 hover:bg-white/20'}"
            onclick={() => {
              settings!.sessionLength = opt.id;
              void save();
            }}
          >
            {opt.es}<En text={opt.en} plain small />
          </button>
        {/each}
      </div>
    </Section>

    <!-- Sound -->
    <Section title={{ es: "🔊 Sonidos", en: "Sounds" }}>
      {#snippet control()}{@render toggle("soundEnabled", "Activar o desactivar sonidos")}{/snippet}
      <p class="mt-1 text-base text-white/60">Chispitas al acertar, y un sonido suave al fallar.<En text="A little sparkle when you are right, and a soft sound when you are not." /></p>
    </Section>

    <!-- Pace of the voice -->
    <Section title={{ es: "🐢 Velocidad de la voz", en: "Speed of the voice" }}>
      <p class="mt-1 text-base text-white/60">
        Tilde habla así en todas partes. En las historias y al escuchar en una sesión, puedes cambiarla con la&nbsp;🐢.
        <En text="Tilde speaks like this everywhere. In the stories, and when you listen in a session, you can change it with the 🐢." />
      </p>
      <div class="mt-4 flex gap-3 max-sm:flex-col">
        {#each PACES as pace (pace.id)}
          <button
            class="pressable rounded-2xl px-5 py-3 text-lg font-bold transition-colors
              {settings.speechPace === pace.id ? 'bg-grape-500 text-white' : 'bg-white/10 text-white/60 hover:bg-white/20'}"
            aria-pressed={settings.speechPace === pace.id}
            onclick={() => {
              settings!.speechPace = pace.id;
              void save();
            }}
          >
            {pace.name.es}<En text={pace.name.en} plain small />
          </button>
        {/each}
      </div>
      <button
        class="pressable mt-3 rounded-2xl bg-white/10 px-4 py-2 text-base font-bold hover:bg-white/20"
        onclick={() => playRoundAudio(null, "¿Así me entiendes mejor, o hablo demasiado rápido?")}
      >
        🔊 Probar<En text="Try it" plain small />
      </button>
    </Section>

    <!-- Speaking -->
    <Section title={{ es: "🎙️ Hablar en las sesiones", en: "Speaking in the sessions" }}>
      {#snippet control()}{#if canRecord}{@render toggle("speakingEnabled", "Activar o desactivar las frases en voz alta")}{/if}{/snippet}
      <p class="mt-1 text-base text-white/60">
        {#if canRecord}
          A veces Tilde te pide decir una frase en voz alta. La grabación no se guarda.
          <En text="Now and then Tilde asks you to say a sentence aloud. The recording isn't kept." />
        {:else if inBrowser}
          Aquí no hay micrófono. El navegador solo lo da si la dirección empieza por «https».
          <En text="There is no microphone here. The browser only gives one if the address starts with «https»." />
        {:else}
          Por ahora solo funciona con Tilde en el navegador.<En text="For now this only works with Tilde in the browser." />
        {/if}
      </p>
    </Section>

    <!-- Missions -->
    <Section title={{ es: "🗣️ Misiones en Inicio", en: "Missions on Home" }}>
      {#snippet control()}{@render toggle("missionsEnabled", "Activar o desactivar las misiones en Inicio")}{/snippet}
      <p class="mt-1 text-base text-white/60">
        De vez en cuando, Inicio te propone algo pequeño para decir en la vida real. En «Vida real» están siempre.
        <En text="Now and then Home suggests something small to say in real life. They are always there under «Vida real»." />
      </p>
    </Section>

    <!-- Voice -->
    <Section title={{ es: "🔈 La voz de Tilde", en: "Tilde's voice" }}>
      <p class="mt-1 text-base text-white/60">
        {#if tts?.engine === "none"}
          No hay ninguna voz instalada.<En text="There is no voice installed." />
        {:else}
          Español de España · Motor: <strong>{tts?.engine ?? "…"}</strong> · Voz: <strong>{tts?.voice ?? "…"}</strong>
          <En text="Spanish from Spain · engine and voice" />
        {/if}
      </p>
    </Section>

    <!-- Backup -->
    <Section title={{ es: "💾 Copias de seguridad", en: "Backups" }}>
      <p class="mt-1 text-base text-white/60">
        Tilde guarda una copia sola al terminar cada sesión. Se quedan las 10 últimas, una de cada día de la última semana
        y una de cada semana de los dos últimos meses. También guarda una antes de restaurar, de reiniciar o de que una
        versión nueva cambie tu progreso.
        <En
          text="Tilde makes a backup by itself at the end of every session. It keeps the last 10, one for each day of the last week and one for each week of the last two months. It also makes one before restoring, before starting over and before a new version changes your progress."
        />
      </p>

      {#if folder}
        <div class="mt-4 rounded-2xl bg-white/5 p-4">
          <p class="text-sm font-bold uppercase tracking-wide text-white/40">Carpeta<En text="Folder" small /></p>
          <p class="mt-1 break-all font-mono text-base">{folder.dir}</p>
          {#if folder.unreachable}
            <p class="mt-2 break-words rounded-2xl bg-coral-500/15 p-3 text-base font-bold text-coral-500" role="alert">
              ⚠️ {folder.unreachable} Mientras tanto, las copias se guardan en la carpeta de Tilde.
              <En text={`${errorInEnglish(folder.unreachable) ?? folder.unreachable} Meanwhile the backups go to Tilde's own folder.`} plain />
            </p>
          {/if}
          {#if inBrowser}
            <p class="mt-2 text-sm text-white/50">
              Está en el servidor de Tilde. Para tener una copia en otro sitio, descárgala aquí abajo.
              <En text="It is on Tilde's server. To have a backup somewhere else too, download it below." small />
            </p>
          {:else}
            <p class="mt-2 text-sm text-white/50">
              ¿Una copia también fuera de este ordenador? Elige una carpeta sincronizada (Syncthing, Nextcloud, Dropbox…). Si la
              usas en varios ordenadores, aquí verás las copias de todos. Pero cada uno tiene su progreso: no se juntan.
              <En
                text="A backup outside this computer too? Choose a folder that is synced (Syncthing, Nextcloud, Dropbox…). If you use it on several computers, you will see the backups of all of them here. But each has its own progress: they aren't put together."
                small
              />
            </p>
            <div class="mt-3 flex flex-wrap gap-2">
              <button class="pressable rounded-xl bg-white/10 px-4 py-2 font-bold hover:bg-white/20" onclick={chooseFolder}>
                📂 Cambiar carpeta<En text="Change folder" plain small />
              </button>
              <button
                class="pressable rounded-xl bg-white/10 px-4 py-2 font-bold hover:bg-white/20"
                onclick={() => void revealItemInDir(folder!.dir).catch(reportError)}
              >
                Mostrar<En text="Show it" plain small />
              </button>
              {#if !folder.isDefault}
                <button class="pressable rounded-xl px-4 py-2 font-bold text-white/60 hover:bg-white/10" onclick={useDefaultFolder}>
                  Volver a la predeterminada<En text="Back to the usual one" plain small />
                </button>
              {/if}
            </div>
          {/if}
        </div>
      {/if}

      <div class="mt-4 flex flex-wrap gap-3">
        <button class="pressable rounded-2xl bg-white/10 px-6 py-3 text-lg font-bold hover:bg-white/20" onclick={exportBackup}>
          ⬆️ Exportar ahora<En text="Make a backup now" plain small />
        </button>
        <input bind:this={fileInput} type="file" accept=".zip,.db" class="hidden" aria-label="Archivo de copia de seguridad" onchange={onRestoreFile} />
        <button class="pressable rounded-2xl bg-white/10 px-6 py-3 text-lg font-bold hover:bg-white/20" onclick={() => fileInput?.click()}>
          ⬇️ Restaurar desde archivo…<En text="Go back to one from a file…" plain small />
        </button>
      </div>
      {#if backupPath}
        <p class="anim-pop mt-3 break-all rounded-2xl bg-lime-500/10 p-3 font-mono text-base text-lime-500">{backupPath}</p>
      {/if}

      {#if folder?.lastError}
        <p class="mt-4 break-words rounded-2xl bg-coral-500/15 p-3 text-base font-bold text-coral-500" role="alert">
          ⚠️ {folder.lastError.elsewhere ? "La última copia automática está en la carpeta de Tilde, porque en la tuya no se pudo guardar" : "La última copia automática no se pudo guardar"}
          ({whenAt(folder.lastError.at)}): {folder.lastError.message}
          <En
            text={`${folder.lastError.elsewhere ? "The last automatic backup is in Tilde's own folder, because it could not be saved in yours" : "The last automatic backup could not be saved"}: ${errorInEnglish(folder.lastError.message) ?? folder.lastError.message}`}
            plain
          />
        </p>
      {/if}

      {#if folder && folder.backups.length > 0}
        <h3 class="mt-6 text-lg font-extrabold">Copias en la carpeta<En text="Backups in the folder" /></h3>
        <ul class="mt-2 flex flex-col gap-2">
          {#each shownBackups as b (b.path)}
            <li class="flex flex-wrap items-center gap-x-3 gap-y-1 rounded-2xl bg-white/5 px-4 py-2.5">
              <span class="font-bold">{when(b)}</span>
              <span class="rounded-full bg-white/10 px-2.5 py-0.5 text-sm text-white/60">{kindOf(b).es}<En text={kindOf(b).en} plain small /></span>
              {#if b.words !== null}
                <span class="text-sm text-white/50">{plural(b.words, "palabra", "palabras")}<En text={plural(b.words, "word", "words")} small /></span>
              {/if}
              {#if b.from === "other"}
                <span class="break-all rounded-full bg-mango-500/15 px-2.5 py-0.5 text-sm font-bold text-mango-500">
                  🖥️ {b.computer ?? "otro ordenador"}<En text={b.computer ? "another computer's" : "another computer"} plain small />
                </span>
              {:else if b.from === "unknown"}
                <span class="rounded-full bg-mango-500/15 px-2.5 py-0.5 text-sm font-bold text-mango-500">
                  🖥️ no dice de qué ordenador<En text="it doesn't say from which computer" plain small />
                </span>
              {/if}
              {#if b.damaged}
                <span class="rounded-full bg-coral-500/15 px-2.5 py-0.5 text-sm font-bold text-coral-500">dañada<En text="damaged" plain small /></span>
              {/if}
              <span class="ml-auto flex gap-3">
                {#if inBrowser}
                  <a
                    class="pressable rounded-xl px-3 py-1.5 font-bold text-white/60 hover:bg-white/10 phone:py-2.5"
                    href={api.backupDownloadUrl(b.path)}
                    download
                  >
                    Descargar<En text="Download" plain small />
                  </a>
                {/if}
                {#if !b.damaged}
                  <button
                    class="pressable rounded-xl px-3 py-1.5 font-bold text-grape-400 hover:bg-white/10 phone:py-2.5"
                    onclick={() =>
                      (restoreFrom = {
                        label: { es: `${kindOf(b).es} · ${when(b)}`, en: `${kindOf(b).en} · ${when(b)}` },
                        from: b,
                        run: () => api.restoreBackup(b.path),
                      })}
                  >
                    Restaurar<En text="Restore" plain small />
                  </button>
                {/if}
              </span>
            </li>
          {/each}
        </ul>
        {#if folder.backups.length > 5}
          <button class="mt-2 text-base font-bold text-white/50 hover:text-white/80 phone:py-2.5" onclick={() => (showAllBackups = !showAllBackups)}>
            {showAllBackups ? "Ver menos" : `Ver todas (${folder.backups.length})`}<En text={showAllBackups ? "Show fewer" : "Show all"} plain small />
          </button>
        {/if}
      {/if}
    </Section>

    {#if disputed.length > 0}
      <!-- Questions the player found unfair -->
      <Section title={{ es: "🙋 Preguntas dudosas", en: "Doubtful questions" }}>
        <p class="mt-1 text-base text-white/60">
          Las que marcaste con «Mi respuesta también vale» o «No se oía bien». No cuentan como fallos. Cópialas para avisar
          del error, o quítalas.
          <En
            text="The ones you marked with «My answer is right too» or «I couldn't hear it well». They don't count as misses. Copy them to report the mistake, or take them off the list."
          />
        </p>
        {#if disputed.length > 1}
          <button
            class="pressable mt-4 rounded-2xl bg-white/10 px-6 py-3 text-lg font-bold hover:bg-white/20"
            onclick={() => void copyDisputed(disputed)}
          >
            📋 Copiar todas ({disputed.length})<En text="Copy them all" plain small />
          </button>
        {/if}
        <ul class="mt-4 flex flex-col gap-2">
          {#each disputed as d (d.id)}
            {@const t = describeDisputed(d)}
            <li class="rounded-2xl bg-white/5 px-4 py-3">
              <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
                <span class="font-bold">{gameLabel(d.roundType).es}<En text={gameLabel(d.roundType).en} small /></span>
                <span class="text-sm text-white/50">{whenAt(d.at)}</span>
                <span class="rounded-full bg-white/10 px-2.5 py-0.5 text-sm text-white/60">{t.reason.es}<En text={t.reason.en} plain small /></span>
                <span class="ml-auto flex gap-1">
                  <button class="pressable rounded-xl px-3 py-1.5 font-bold text-grape-400 hover:bg-white/10 phone:py-2.5" onclick={() => void copyDisputed([d])}>
                    Copiar<En text="Copy" plain small />
                  </button>
                  <button class="pressable rounded-xl px-3 py-1.5 font-bold text-white/60 hover:bg-white/10 phone:py-2.5" onclick={() => void removeDisputed(d)}>
                    Quitar<En text="Take off" plain small />
                  </button>
                </span>
              </div>
              {#if t.asked.es}<p class="mt-1 break-words text-lg">{t.asked.es}<En text={t.asked.en} /></p>{/if}
              {#if t.expected}
                <p class="break-words text-base text-white/60">
                  Tilde esperaba: <strong class="text-lime-500">{t.expected}</strong><En text="what Tilde expected" small />
                </p>
              {/if}
              {#if t.given}
                <p class="break-words text-base text-white/60">
                  Tu respuesta: <strong class="text-white/90">{t.given}</strong><En text="your answer" small />
                </p>
              {/if}
            </li>
          {/each}
        </ul>
      </Section>
    {/if}

    {#if credits}
      <Section title={{ es: "📚 De dónde vienen los datos", en: "Where the data comes from" }}>
        <p class="mt-2 text-base text-white/60 [overflow-wrap:anywhere]" lang="en">{credits}</p>
      </Section>
    {/if}

    <!-- The first quiz, once more -->
    <Section title={{ es: "🎯 Tu punto de partida", en: "Your starting point" }}>
      <p class="mt-1 text-base text-white/60">
        ¿Salen palabras que ya sabes de sobra, o damos por sabidas otras que no? Repite las preguntas del primer día. Lo que has aprendido con Tilde no se toca.
        <En text="Do words come up that you know perfectly well, or do we take some as known that you don't know? Take the first day's quiz again. What you have learned with Tilde stays as it is." />
      </p>
      <a class="pressable mt-4 inline-block rounded-2xl bg-white/10 px-6 py-3 text-lg font-bold hover:bg-white/20" href="/placement?again">
        Repetir las preguntas<En text="Take the quiz again" plain small />
      </a>
    </Section>

    <!-- Danger zone -->
    <Section title={{ es: "⚠️ Zona de peligro", en: "Danger zone" }} danger>
      <p class="mt-1 text-base text-white/60">
        Borra todo tu progreso. Antes guardamos una copia en tu carpeta, por si cambias de idea.
        <En text="Deletes all your progress. A backup is saved in your folder first, in case you change your mind." />
      </p>
      <button
        class="pressable mt-4 rounded-2xl bg-coral-500 px-6 py-3 text-lg font-extrabold text-white hover:brightness-110"
        onclick={() => (showReset = true)}
      >
        Reiniciar progreso<En text="Start over" plain small />
      </button>
    </Section>
  {:else}
    <p class="text-lg text-white/50">Cargando ajustes…</p>
  {/if}

  {#if savedFlash || copiedFlash}
    <div class="pointer-events-none fixed right-0 bottom-[calc(2rem+var(--bottom))] left-[var(--nav-w)] z-50 flex justify-center px-4">
      <div class="anim-pop rounded-full bg-lime-500 px-8 py-3 text-xl font-black text-night-900 shadow-2xl" role="status">
        {copiedFlash ? "¡Copiado! ✓" : "¡Guardado! ✓"}
      </div>
    </div>
  {/if}
</div>

<Modal open={restoreFrom !== null} title={{ es: "¿Restaurar esta copia?", en: "Restore this backup?" }} onclose={() => (restoreFrom = null)}>
  <p class="text-lg text-white/70">
    Se reemplazará tu progreso actual por el de <strong>{restoreFrom?.label.es}</strong>. Antes guardaremos una copia de lo que tienes ahora, por si acaso.
    <En text={`Your progress as it is now will be replaced by the one in: ${restoreFrom?.label.en}. A backup of what you have now is saved first, just in case.`} />
  </p>
  {#if restoreFrom?.from?.from === "other"}
    <p class="mt-3 text-lg font-bold text-mango-500">
      Es el progreso de otro ordenador{restoreFrom.from.computer ? ` (${restoreFrom.from.computer})` : ""}. Sustituye al de aquí: no se suman.
      <En text="It is another computer's progress. It replaces the one here: they aren't added up." plain />
    </p>
  {:else if restoreFrom?.from?.from === "unknown"}
    <p class="mt-3 text-lg font-bold text-mango-500">
      Esta copia no dice de qué ordenador es. Mira bien la fecha.<En text="This backup doesn't say which computer it is from. Have a good look at the date." plain />
    </p>
  {/if}
  <div class="mt-6 flex gap-3">
    <button class="pressable flex-1 rounded-2xl bg-white/10 py-3 text-lg font-bold hover:bg-white/20" onclick={() => (restoreFrom = null)}>
      Cancelar<En text="Cancel" plain small />
    </button>
    <button class="pressable flex-1 rounded-2xl bg-lime-500 py-3 text-lg font-extrabold text-night-900 hover:brightness-110" onclick={doRestore}>
      Restaurar<En text="Restore" plain small />
    </button>
  </div>
</Modal>

<Modal open={showReset} title={{ es: "¿Reiniciar todo el progreso?", en: "Start all over?" }} onclose={() => (showReset = false)} danger>
  <p class="text-lg text-white/70">
    Esto borra todo lo que Tilde sabe de ti: palabras y repasos, XP, insignias, misiones, tus textos, tus frases, las
    preguntas dudosas y los ajustes. Nos gustaría que siguieras jugando, pero es tu decisión. ¿Confirmas?
    <En
      text="This deletes everything Tilde knows about you: words and reviews, XP, badges, missions, your own texts, your sentences, the doubtful questions and the settings. We'd like you to go on playing, but it is up to you. Are you sure?"
    />
  </p>
  <div class="mt-6 flex gap-3">
    <button class="pressable flex-1 rounded-2xl bg-white/10 py-3 text-lg font-bold hover:bg-white/20" onclick={() => (showReset = false)}>
      Mejor no<En text="Better not" plain small />
    </button>
    <button
      class="pressable flex-1 rounded-2xl bg-coral-500 py-3 text-lg font-extrabold text-white hover:brightness-110"
      onclick={() => {
        showReset = false;
        showReset2 = true;
      }}
    >
      Sí, confirmo<En text="Yes, I'm sure" plain small />
    </button>
  </div>
</Modal>

<Modal open={showReset2} title={{ es: "Última confirmación", en: "Last check" }} onclose={() => (showReset2 = false)} danger>
  <p class="text-lg text-white/70">
    De verdad, de verdad. Solo podrás volver atrás restaurando la copia «Antes de reiniciar».
    <En text="Really, really. The only way back will be to restore the backup called «Antes de reiniciar» (before starting over)." />
  </p>
  <div class="mt-6 flex gap-3">
    <button class="pressable flex-1 rounded-2xl bg-white/10 py-3 text-lg font-bold hover:bg-white/20" onclick={() => (showReset2 = false)}>
      ¡Cancelar!<En text="Cancel!" plain small />
    </button>
    <button
      class="pressable flex-1 rounded-2xl bg-coral-500 py-3 text-lg font-extrabold text-white transition-opacity hover:brightness-110 disabled:opacity-40"
      disabled={!resetReady}
      onclick={doReset}
    >
      Borrar todo<En text="Delete everything" plain small />
    </button>
  </div>
</Modal>

{#if overlay}
  <div class="fixed inset-0 z-[9500] flex items-center justify-center bg-night-900/90">
    <p class="anim-pop text-center text-3xl font-extrabold text-white/80" role="status">{overlay.es}<En text={overlay.en} shown /></p>
  </div>
{/if}
