// What goes wrong is said in Spanish, by the command that failed or by the
// frontend's own files. This is its English, for the "EN" beside it. No `$lib`
// imports, so `node --test` can load this file as it is; tests/english.test.ts
// finds the messages in the code that aren't here.

// The ones the code has to recognise. The first two are said by
// crates/tilde-app/src/lib.rs, in these same words.
export const SESSION_GONE = "Esta sesión ya no está abierta: Tilde se ha reiniciado o has cambiado de progreso. Empieza otra.";
export const CANNOT_UNDO = "Esta respuesta ya no se puede deshacer.";
export const UNREACHABLE = "No se puede conectar con Tilde.";
export const TILDE_IS_SLOW = "Tilde tarda en contestar.";
export const LOST_ANSWERS = "Lo último que respondiste no se ha podido guardar: Tilde se ha reiniciado o has cambiado de progreso.";

/** `{}` is whatever the message puts there. */
export const ERRORS: Record<string, string> = {
  // the connection
  [UNREACHABLE]: "Can't connect to Tilde.",
  [TILDE_IS_SLOW]: "Tilde is taking long to answer.",
  "Tilde ha fallado ({}).": "Tilde has failed ({}).",
  "Tilde no ha respondido ({}).": "Tilde hasn't answered ({}).",
  "Tilde ha fallado al hacer eso.": "Tilde failed while doing that.",
  "Tilde no ha preparado la sesión.": "Tilde did not make the session.",
  "Tilde necesita la contraseña.": "Tilde needs the password.",
  "No existe esa orden.": "There is no such command.",
  [SESSION_GONE]: "This session isn't open any more: Tilde has restarted, or you have changed your progress. Start another.",
  [LOST_ANSWERS]: "The last thing you answered could not be saved: Tilde has restarted, or you have changed your progress.",
  // progress
  "No se pudo guardar tu progreso: {}": "Your progress could not be saved: {}",
  "No queda espacio en el disco; no se pudo guardar tu progreso.": "The disk is full; your progress could not be saved.",
  "Otro programa está usando tu progreso; inténtalo de nuevo en un momento.": "Another program is using your progress; try again in a moment.",
  "Tu progreso está dañado y no se pudo guardar. Cierra y vuelve a abrir Tilde: lo apartará sin borrar nada y recuperará tu última copia.":
    "Your progress is damaged and could not be saved. Close Tilde and open it again: it will set the damaged file aside, delete nothing and bring back your last backup.",
  "Este progreso lo guardó una versión más nueva de Tilde (esquema {}; esta versión conoce hasta el {}). Actualiza Tilde para abrirlo.":
    "This progress was saved by a newer version of Tilde (schema {}; this version knows them up to {}). Update Tilde to open it.",
  [CANNOT_UNDO]: "This answer can't be undone any more.",
  "Tilde no puede abrir tu progreso o no puede escribir en él. Mira si tienes permiso para escribir en este archivo y en su carpeta: {}":
    "Tilde can't open your progress, or can't write to it. Check that you are allowed to write to this file and its folder: {}",
  // putting a backup in the place of a damaged file, at the start
  "Tu progreso no se puede leer, y ahora mismo tampoco se puede recuperar tu última copia. No se ha borrado nada. {}":
    "Your progress can't be read, and right now your last backup can't be brought back either. Nothing was deleted. {}",
  "Tu progreso no se puede leer, y no se ha podido empezar a recuperarlo. No se ha borrado nada. {}":
    "Your progress can't be read, and bringing it back could not be started. Nothing was deleted. {}",
  "Tu progreso no se puede leer, y no se ha podido apartar. No se ha borrado nada. {}":
    "Your progress can't be read, and the file could not be set aside. Nothing was deleted. {}",
  "No se ha podido poner tu última copia en su sitio. {}": "Your last backup could not be put in its place. {}",
  "No se pudo guardar que ya has leído el aviso: {}": "That you have read the message could not be saved: {}",
  // backups
  "Indica la ruta completa de la carpeta.": "Give the full path of the folder.",
  "No se pudo crear la carpeta: {}": "The folder could not be made: {}",
  "No se puede escribir en esa carpeta: {}": "Tilde can't write in that folder: {}",
  "No se pudo crear la carpeta de copias: {}": "The backup folder could not be made: {}",
  "No se pudo recordar la carpeta: {}": "The folder could not be remembered: {}",
  "Tilde ya no sabe qué carpeta elegiste para las copias. Elígela otra vez.": "Tilde no longer knows which folder you chose for the backups. Choose it again.",
  "No se encuentra la carpeta de copias. ¿Está conectado el disco?": "The backup folder can't be found. Is the drive connected?",
  "En la carpeta de copias ya no están las de este equipo. ¿Está conectado el disco? Si las has borrado tú, elige la carpeta otra vez.":
    "This computer's backups are no longer in the backup folder. Is the drive connected? If you deleted them yourself, choose the folder again.",
  "No existe esa copia.": "There is no such backup.",
  "No se pudo leer la copia: {}": "The backup could not be read: {}",
  "No se pudo escribir la copia: {}": "The backup could not be written: {}",
  "No se pudo preparar la copia: {}": "The backup could not be prepared: {}",
  "No se pudo copiar tu progreso: {}": "Your progress could not be backed up: {}",
  "No queda espacio en el disco para hacer la copia.": "The disk is too full to make the backup.",
  "Antes de actualizar tu progreso hay que guardar una copia, y no se ha podido. Tu progreso sigue como estaba. {}":
    "A backup has to be made before your progress is updated, and that didn't work. Your progress is as it was. {}",
  "Tu progreso está dañado y no se puede copiar. Cierra y vuelve a abrir Tilde: lo apartará sin borrar nada y recuperará tu última copia.":
    "Your progress is damaged and can't be backed up. Close Tilde and open it again: it will set the damaged file aside, delete nothing and bring back your last backup.",
  "Este archivo no es una copia de seguridad de Tilde.": "This file is not a Tilde backup.",
  "La copia no contiene ningún progreso (falta user.db).": "There is no progress in this backup (user.db is missing).",
  "La copia está dañada: {}": "The backup is damaged: {}",
  "La copia está incompleta (falta {}).": "The backup is incomplete ({} is missing).",
  "La copia está incompleta (falta la tabla {}).": "The backup is incomplete (the table {} is missing).",
  "La copia es demasiado grande para ser de Tilde.": "The backup is too big to be one of Tilde's.",
  "Esta copia la hizo una versión más nueva de Tilde. Actualiza Tilde para abrirla.": "This backup was made by a newer version of Tilde. Update Tilde to open it.",
  "No queda espacio en el disco para preparar la copia.": "The disk is too full to prepare the backup.",
  "El archivo no ha llegado entero. Inténtalo otra vez.": "Not all of the file arrived. Try again.",
  "No se pudo guardar una copia del progreso actual antes de restaurar: {}": "Your present progress could not be backed up before restoring: {}",
  "No se pudo guardar una copia antes de reiniciar: {}": "No backup could be made before starting over: {}",
  "No se ha podido copiar.": "It could not be copied.",
  // things that aren't there, or not any more
  "No existe el tiempo «{}».": "There is no tense “{}”.",
  "No existe la lección «{}».": "There is no lesson “{}”.",
  "No existe esa historia.": "There is no such story.",
  "No existe esa misión.": "There is no such mission.",
  "No existe ese texto.": "There is no such text.",
  "Ese tema ya no existe.": "That topic is gone.",
  "Esa palabra ya no está en el diccionario.": "That word is no longer in the dictionary.",
  "Eso ya no está en tu lista.": "That is no longer on your list.",
  // what the player typed
  "Eso ya está en tu lista.": "That is on your list already.",
  "Escribe primero lo que has oído.": "Type what you heard first.",
  "No entiendo cómo ha ido.": "I don't understand how it went.",
  "Ponle un nombre.": "Give it a name.",
  "Ponle un título.": "Give it a title.",
  "Escribe al menos una frase.": "Write at least one sentence.",
  "El título es muy largo: caben {} letras.": "The title is too long: there is room for {} letters.",
  "Son muchas frases: caben {}.": "That's too many sentences: there is room for {}.",
  "Esta frase es muy larga; mejor en dos: «{}…».": "This sentence is too long; better as two: “{}…”.",
};

const PATTERNS = Object.entries(ERRORS).map(([es, en]) => {
  const parts = es.split("{}").map((part) => part.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
  return { es: new RegExp(`^${parts.join("([^]*)")}$`), en };
});

/** What to show of anything that was thrown. */
export function describe(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return String(e);
}

/** The English of an error on screen; null for one that has none. */
export function errorInEnglish(message: string): string | null {
  for (const { es, en } of PATTERNS) {
    const found = es.exec(message);
    if (!found) continue;
    let at = 0;
    return en.replace(/\{\}/g, () => found[++at] ?? "");
  }
  return null;
}
