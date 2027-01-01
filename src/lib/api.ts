import { invoke as tauriInvoke, isTauri, type InvokeArgs } from "@tauri-apps/api/core";
import type {
  BackupFolder,
  Badge,
  Disputed,
  Gift,
  How,
  ImportReport,
  LessonInfo,
  LessonText,
  LifeDone,
  Missions,
  Notice,
  OwnAdded,
  OwnLookup,
  OwnWord,
  Phrase,
  Piece,
  PieceLine,
  Place,
  PlacementAnswer,
  PlacementQuiz,
  PlacementResult,
  Profile,
  Progress,
  Round,
  RoundFeedback,
  RoundResult,
  SaidWord,
  SentencePage,
  SessionKind,
  SessionStart,
  SessionSummary,
  Settings,
  StatsData,
  Story,
  StoryDone,
  StoryInfo,
  StuckWord,
  TenseList,
  TopicDetail,
  Topics,
  TopicShare,
  TtsInfo,
  UndoReason,
  WordDetail,
  WordHit,
} from "./contract";
import { httpInvoke } from "./http";
import { startClip } from "./speaker";
import { toBase64 } from "./voice";

// Thin typed wrapper over the commands in crates/tilde-app/src/lib.rs.
// Inside the desktop app they are Tauri commands; in a browser the same
// commands answer over HTTP from tilde-server (crates/tilde-server), as
// `POST /api/<command>` with the same arguments as JSON.

/** True in a browser talking to tilde-server, false in the desktop app.
 * Screens use it to hide what only the desktop can do (native folder
 * pickers, "show in folder"). */
export const inBrowser = !isTauri();

// The slowest of the everyday commands is speech: two engines with a 10 s
// limit each.
const TIMEOUT_MS = 30_000;
/** For a whole backup or a film's subtitles: a big one, over a phone's
 * connection, onto a slow disk. Whoever gives up on those too soon is told
 * that it failed, and it is done all the same. */
const LONG_MS = 10 * 60_000;
/** For what is sent again by itself when no answer comes (outbox.ts). */
const SENDING_MS = 10_000;

/** `invoke`, but a call that never answers (a command that crashed) fails
 * after a while instead of leaving a spinner up forever. */
async function invoke<T>(cmd: string, args?: InvokeArgs, timeoutMs = TIMEOUT_MS): Promise<T> {
  if (inBrowser) return httpInvoke<T>(cmd, args, timeoutMs);
  let timer: ReturnType<typeof setTimeout> | undefined;
  const timeout = new Promise<never>((_, reject) => {
    timer = setTimeout(() => reject(new Error(`Tilde no ha respondido (${cmd}).`)), timeoutMs);
  });
  try {
    return await Promise.race([tauriInvoke<T>(cmd, args), timeout]);
  } finally {
    clearTimeout(timer);
  }
}

export const api = {
  async profile(): Promise<Profile> {
    return invoke<Profile>("profile_get");
  },

  /** `canRecord`: this page has a microphone, so the session may ask the
   * player to say something. */
  async startSession(kind: SessionKind, canRecord = false): Promise<SessionStart> {
    return invoke<SessionStart>("session_start", { kind, canRecord });
  },

  async submitRound(sessionId: number, roundId: number, result: RoundResult): Promise<RoundFeedback> {
    return invoke<RoundFeedback>("round_submit", { sessionId, roundId, result }, SENDING_MS);
  },

  /** Takes back the miss just shown; the reason can follow in a second call. */
  async undoRound(sessionId: number, roundId: number, reason: UndoReason | null): Promise<RoundFeedback> {
    return invoke<RoundFeedback>("round_undo", { sessionId, roundId, reason }, SENDING_MS);
  },

  async finishSession(sessionId: number): Promise<SessionSummary> {
    return invoke<SessionSummary>("session_finish", { sessionId }, SENDING_MS);
  },

  /** What the player can do by now, as far as their answers show it. */
  async progress(): Promise<Progress> {
    return invoke<Progress>("progress_get");
  },

  /** The words that have stuck, the longest first. */
  async stuckWords(): Promise<StuckWord[]> {
    return invoke<StuckWord[]>("progress_words");
  },

  /** What the levels reached so far have brought. */
  async gifts(): Promise<Gift[]> {
    return invoke<Gift[]>("gifts_list");
  },

  /** The questions the player found unfair, newest first. */
  async disputedList(): Promise<Disputed[]> {
    return invoke<Disputed[]>("disputed_list");
  },

  async removeDisputed(id: number): Promise<void> {
    return invoke<void>("disputed_remove", { id });
  },

  /** The verb tenses: which are open, and which come next. */
  async listTenses(): Promise<TenseList> {
    return invoke<TenseList>("tenses_list");
  },

  /** Opens a tense without a check, or closes it again. */
  async openTense(key: string, open: boolean): Promise<TenseList> {
    return invoke<TenseList>("tense_open", { key, open });
  },

  /** Five questions that open the tense if they go well ("Ya me lo sé"). */
  async startTenseCheck(key: string): Promise<SessionStart> {
    return invoke<SessionStart>("tense_check_start", { key });
  },

  /** The grammar lessons, in order, and how ready the player is for each. */
  async listLessons(): Promise<LessonInfo[]> {
    return invoke<LessonInfo[]>("lessons_list");
  },

  /** A lesson to read. */
  async lesson(id: string): Promise<LessonText> {
    return invoke<LessonText>("lesson_get", { id });
  },

  /** The questions of a lesson. Answering them all finishes it. */
  async startLesson(id: string): Promise<SessionStart> {
    return invoke<SessionStart>("lesson_start", { id });
  },

  /** The mini stories, easiest first. */
  async listStories(): Promise<StoryInfo[]> {
    return invoke<StoryInfo[]>("stories_list");
  },

  async story(id: string): Promise<Story> {
    return invoke<Story>("story_get", { id });
  },

  /** The story was read, and so many of its questions answered right at once. */
  async finishStory(id: string, correct: number, durationMs: number): Promise<StoryDone> {
    return invoke<StoryDone>("story_finish", { id, correct, durationMs });
  },

  /** What to say in real life, and what has been said. */
  async missions(): Promise<Missions> {
    return invoke<Missions>("missions_get");
  },

  /** Shows this mission from now on; without an id, another one. */
  async pickMission(id?: string): Promise<Missions> {
    return invoke<Missions>("mission_pick", { id });
  },

  /** "Ahora no": Home says nothing about missions for a week. */
  async restMissions(): Promise<Missions> {
    return invoke<Missions>("missions_rest");
  },

  async setMissionPlacesOff(off: Place[]): Promise<Missions> {
    return invoke<Missions>("missions_places", { off });
  },

  async finishMission(id: string, how: How): Promise<LifeDone> {
    return invoke<LifeDone>("mission_done", { id, how });
  },

  /** An empty note takes away the one there was. */
  async noteSaid(id: number, note: string): Promise<void> {
    return invoke<void>("said_note", { id, note });
  },

  async removeSaid(id: number): Promise<void> {
    return invoke<void>("said_remove", { id });
  },

  /** The party pieces, the player's own first. */
  async listPieces(): Promise<Piece[]> {
    return invoke<Piece[]>("pieces_list");
  },

  /** Keeps a piece of the player's own: a new one without an id. */
  async savePiece(id: string | null, title: string, lines: PieceLine[]): Promise<Piece> {
    return invoke<Piece>("piece_save", { id, title, lines });
  },

  async deletePiece(id: string): Promise<void> {
    return invoke<void>("piece_delete", { id });
  },

  /** From the first line to the last, with so much of the text on the screen. */
  async rehearsedPiece(id: string, help: number, durationMs: number): Promise<LifeDone> {
    return invoke<LifeDone>("piece_rehearsed", { id, help, durationMs });
  },

  async performedPiece(id: string): Promise<LifeDone> {
    return invoke<LifeDone>("piece_performed", { id });
  },

  async placementStatus(): Promise<PlacementResult | null> {
    return invoke<PlacementResult | null>("placement_status");
  },

  async placementStart(): Promise<PlacementQuiz> {
    return invoke<PlacementQuiz>("placement_start");
  },

  /** `again`: the player has asked to take the quiz another time. */
  async placementSubmit(answers: PlacementAnswer[], again = false): Promise<PlacementResult> {
    return invoke<PlacementResult>("placement_submit", { answers, again });
  },

  async searchWords(query: string, limit = 50): Promise<WordHit[]> {
    return invoke<WordHit[]>("word_search", { query, limit });
  },

  /** Set phrases ("sin embargo"); none for a query of one word. */
  async searchPhrases(query: string, limit = 8): Promise<Phrase[]> {
    return invoke<Phrase[]>("phrase_search", { query, limit });
  },

  /** null for a word id the dictionary doesn't have. */
  async wordDetail(wordId: number): Promise<WordDetail | null> {
    return invoke<WordDetail | null>("word_detail", { wordId });
  },

  async markWordKnown(wordId: number): Promise<void> {
    return invoke<void>("word_mark_known", { wordId });
  },

  async resetWord(wordId: number): Promise<void> {
    return invoke<void>("word_reset", { wordId });
  },

  /** What the player heard and typed in, the latest first. */
  async ownWords(): Promise<OwnWord[]> {
    return invoke<OwnWord[]>("own_list");
  },

  async lookUpOwn(text: string): Promise<OwnLookup> {
    return invoke<OwnLookup>("own_lookup", { text });
  },

  /** Puts a word of the dictionary on their list and in their deck; one that
   * is there already is shown to them again. `heard`: what they typed. */
  async addOwnWord(wordId: number, heard: string | null = null): Promise<OwnAdded> {
    return invoke<OwnAdded>("own_add_word", { wordId, heard });
  },

  /** A text the dictionary doesn't have. It is asked about once it has a meaning. */
  async addOwnText(es: string, en: string | null): Promise<OwnAdded> {
    return invoke<OwnAdded>("own_add_text", { es, en });
  },

  async editOwnText(id: number, es: string, en: string | null): Promise<OwnWord> {
    return invoke<OwnWord>("own_edit_text", { id, es, en });
  },

  async removeOwn(id: number): Promise<void> {
    return invoke<void>("own_remove", { id });
  },

  async listTopics(): Promise<Topics> {
    return invoke<Topics>("topics_list");
  },

  /** Has these topics on, by their keys, and no others. */
  async chooseTopics(on: string[], share: TopicShare): Promise<Topics> {
    return invoke<Topics>("topics_choose", { on, share });
  },

  async getTopic(key: string): Promise<TopicDetail> {
    return invoke<TopicDetail>("topic_get", { key });
  },

  /** Puts a word in a topic, or takes it out. */
  async setTopicWord(key: string, wordId: number, belongs: boolean): Promise<TopicDetail> {
    return invoke<TopicDetail>("topic_set_word", { key, wordId, belongs });
  },

  /** A topic of the player's own, with no words yet. It is on. */
  async createTopic(name: string, icon: string): Promise<TopicDetail> {
    return invoke<TopicDetail>("topic_create", { name, icon });
  },

  async renameTopic(key: string, name: string, icon: string): Promise<TopicDetail> {
    return invoke<TopicDetail>("topic_rename", { key, name, icon });
  },

  /** For a topic of their own. Its words stay in their deck. */
  async deleteTopic(key: string): Promise<void> {
    return invoke<void>("topic_delete", { key });
  },

  /** The spoken text as a base64 wav, or null with no speech engine. Playing
   * it is the caller's business (see audio.ts, which can also stop it). */
  async ttsAudio(text: string): Promise<string | null> {
    return invoke<string | null>("tts_speak", { text });
  },

  async speak(text: string): Promise<void> {
    const b64 = await invoke<string | null>("tts_speak", { text });
    if (b64) startClip(b64);
  },

  async ttsInfo(): Promise<TtsInfo> {
    return invoke<TtsInfo>("tts_info");
  },

  /** Whether Tilde can listen to what the player says. If so it gets ready
   * to, which takes some seconds: ask when they are about to speak. */
  async wakeHearing(): Promise<boolean> {
    return invoke<boolean>("hearing_wake");
  },

  /** Which words of `text` were understood in a recording of it, a base64
   * wav; null if it couldn't be listened to. The recording isn't kept. */
  async listenTo(text: string, recording: string): Promise<SaidWord[] | null> {
    return invoke<SaidWord[] | null>("hearing_listen", { text, recording });
  },

  async contentCredits(): Promise<string> {
    return invoke<string>("content_credits");
  },

  async importSrt(title: string, text: string): Promise<ImportReport> {
    return invoke<ImportReport>("srt_import", { title, text }, LONG_MS);
  },

  /** A page of mined sentences, newest first: the first page, or the one
   * after the sentence with id `beforeId` (the last one already shown). */
  async listSentences(beforeId?: number): Promise<SentencePage> {
    return invoke<SentencePage>("sentences_list", { beforeId });
  },

  async addSentenceToDeck(id: number): Promise<void> {
    return invoke<void>("sentence_add_to_deck", { id });
  },

  async stats(): Promise<StatsData> {
    return invoke<StatsData>("stats_get");
  },

  async getSettings(): Promise<Settings> {
    return invoke<Settings>("settings_get");
  },

  async setSettings(settings: Settings): Promise<Settings> {
    return invoke<Settings>("settings_set", { settings });
  },

  async listBadges(): Promise<Badge[]> {
    return invoke<Badge[]>("badges_list");
  },

  async backupFolder(): Promise<BackupFolder> {
    return invoke<BackupFolder>("backup_folder");
  },

  /** `null` goes back to the default folder. */
  async setBackupFolder(dir: string | null): Promise<BackupFolder> {
    return invoke<BackupFolder>("backup_folder_set", { dir }, LONG_MS);
  },

  async exportBackup(): Promise<string> {
    return invoke<string>("backup_export", undefined, LONG_MS);
  },

  /** Restores a backup from a file of the player's. */
  async importBackup(file: Blob): Promise<void> {
    const data = toBase64(new Uint8Array(await file.arrayBuffer()));
    return invoke<void>("backup_import", { data }, LONG_MS);
  },

  /** In a browser: where to download a backup listed by backupFolder() or
   * written by exportBackup(). */
  backupDownloadUrl(path: string): string {
    return `/api/backup_download?path=${encodeURIComponent(path)}`;
  },

  /** Restores a backup listed by backupFolder(). */
  async restoreBackup(path: string): Promise<void> {
    return invoke<void>("backup_restore", { path }, LONG_MS);
  },

  async resetProgress(): Promise<void> {
    return invoke<void>("progress_reset", undefined, LONG_MS);
  },

  /** What happened to the progress while Tilde was closed, until the player
   * has read it. */
  async notice(): Promise<Notice | null> {
    return invoke<Notice | null>("notice_get");
  },

  async noticeSeen(): Promise<void> {
    return invoke<void>("notice_seen");
  },
};
