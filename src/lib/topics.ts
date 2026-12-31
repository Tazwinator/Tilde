// The topics the player picks ("Temas"), in words. No `$lib` imports at
// runtime, so `node --test` can load this file as it is.
import type { Bilingual, TopicDetail, TopicInfo, TopicShare, WordHit } from "./contract";

/** How much of what is new comes from their topics. */
export const SHARES: { share: TopicShare; label: Bilingual; inFour: number }[] = [
  { share: "little", label: { es: "Un poco", en: "A little" }, inFour: 1 },
  { share: "half", label: { es: "La mitad", en: "Half" }, inFour: 2 },
  { share: "most", label: { es: "La mayoría", en: "Most" }, inFour: 3 },
];

export function shareText(share: TopicShare): Bilingual {
  const { inFour } = SHARES.find((s) => s.share === share)!;
  return {
    es: `De cada cuatro palabras nuevas, ${inFour === 1 ? "una es" : `${inFour === 2 ? "dos" : "tres"} son`} de tus temas. Las demás son las más usadas, que hacen falta para todo.`,
    en: `Of every four new words, ${inFour === 1 ? "one is" : `${inFour === 2 ? "two" : "three"} are`} from your topics. The others are the most used ones, which you need for everything.`,
  };
}

/** The keys of the topics that are on once this one has been switched. */
export function switched(topics: TopicInfo[], key: string): string[] {
  return topics.filter((topic) => (topic.key === key ? !topic.on : topic.on)).map((topic) => topic.key);
}

/** The topics that are on, in a few words: "🏠 En casa · 👪 Familia · y 2 más". */
export function whatIsOn(topics: TopicInfo[]): Bilingual | null {
  const on = topics.filter((topic) => topic.on);
  if (on.length === 0) return null;
  const named = on.length <= 3 ? on : on.slice(0, 2);
  const more = on.length - named.length;
  // one of the player's own is called the same in both
  const names = (title: (topic: TopicInfo) => string) => named.map((topic) => `${topic.icon} ${title(topic)}`).join(" · ");
  return {
    es: names((topic) => topic.title.es) + (more > 0 ? ` · y ${more} más` : ""),
    en: names((topic) => topic.title.en || topic.title.es) + (more > 0 ? ` · and ${more} more` : ""),
  };
}

/** The words of a topic that are still to come, and those the player has met. */
export function toCome(detail: TopicDetail): { next: WordHit[]; met: WordHit[] } {
  return { next: detail.words.filter((word) => !word.inDeck), met: detail.words.filter((word) => word.inDeck) };
}

/** What to show for a topic of their own. */
export const ICONS = ["⭐", "🐶", "⚽", "🎮", "🎸", "🚗", "💻", "🧵", "📚", "🏖️", "🧒", "🛠️"];
