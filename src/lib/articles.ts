/**
 * Why a noun takes "el" or "la", in words a learner can read. The hyphen of
 * an ending is one that no line breaks at. No runtime imports: `node --test`
 * loads it as it is.
 */
import type { Round } from "./contract";
import type { Bilingual } from "./tenses";

type Article = Extract<Round, { type: "article" }>;

/** What each ending nearly always is, and the best known nouns that it is wrong about. */
const RULES: Record<string, { gender: "m" | "f"; but: string[] }> = {
  a: { gender: "f", but: ["el día", "el mapa", "el planeta"] },
  o: { gender: "m", but: ["la mano", "la foto", "la moto"] },
  ción: { gender: "f", but: [] },
  sión: { gender: "f", but: [] },
  ión: { gender: "f", but: ["el avión", "el camión"] },
  dad: { gender: "f", but: [] },
  tad: { gender: "f", but: [] },
  tud: { gender: "f", but: [] },
  umbre: { gender: "f", but: [] },
  aje: { gender: "m", but: [] },
  or: { gender: "m", but: ["la flor", "la labor"] },
};

const MASCULINE_MA = ["el problema", "el tema", "el sistema", "el programa"];

const GENDERS = { m: { es: "masculinas", en: "masculine" }, f: { es: "femeninas", en: "feminine" } };

/** "«el día» o «el mapa»", without the noun that was asked about. */
function others(nouns: string[], noun: string, or: string): string {
  const rest = nouns.filter((other) => !other.endsWith(` ${noun}`)).slice(0, 2);
  return rest.map((other) => `«${other}»`).join(` ${or} `);
}

/** What to say after a miss: why this noun has the article it has. */
export function articleReason(round: Pick<Article, "noun" | "article" | "gender" | "ending" | "exception">): Bilingual {
  const { noun, article, gender, ending, exception } = round;
  if (article === "el" && gender === "f") {
    return {
      es: "Es femenina, pero lleva «el» porque empieza con un sonido «a» fuerte: «el agua fría», «las aguas».",
      en: "It's feminine, but it takes «el» because it starts with a strong «a» sound: «el agua fría», «las aguas».",
    };
  }
  const rule = ending ? RULES[ending] : undefined;
  if (!rule) {
    return {
      es: `Su final no dice nada. Apréndela con su artículo: «${article} ${noun}».`,
      en: `Its ending tells you nothing. Learn it together with its article: «${article} ${noun}».`,
    };
  }
  if (exception && gender === "m" && noun.endsWith("ma")) {
    return {
      es: `Muchas palabras en «‑ma» son masculinas, como ${others(MASCULINE_MA, noun, "o")}.`,
      en: `Many words ending in «‑ma» are masculine, like ${others(MASCULINE_MA, noun, "or")}.`,
    };
  }
  const all = GENDERS[rule.gender];
  if (!exception) {
    return {
      es: `Casi todas las palabras en «‑${ending}» son ${all.es}.`,
      en: `Nearly all words ending in «‑${ending}» are ${all.en}.`,
    };
  }
  const like = (or: string) => others(rule.but, noun, or);
  return {
    es: `Casi todas las palabras en «‑${ending}» son ${all.es}, pero esta no.${like("o") && ` Es como ${like("o")}.`}`,
    en: `Nearly all words ending in «‑${ending}» are ${all.en}, but not this one.${like("or") && ` It's like ${like("or")}.`}`,
  };
}
