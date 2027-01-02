# content.db — data license

`content.db` is built by `crates/tilde-pipeline` from the open datasets below
and is shared under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/).
The app's code is MIT-licensed separately (see `LICENSE` at the repo root).

| Data | Source | License |
|---|---|---|
| Word frequencies | [FrequencyWords](https://github.com/hermitdave/FrequencyWords) by Hermit Dave, from OpenSubtitles 2018 | CC BY-SA 4.0 |
| Word frequencies | [TUBELEX](https://github.com/naist-nlp/tubelex) by Adam Nohejl and others, from YouTube subtitles | BSD-3-Clause (below) |
| Lemmas, glosses, inflections, conjugation tables, genders, pronunciations, synonyms, set phrases, some example sentences | [Wiktionary](https://en.wiktionary.org/) contributors, extracted by [kaikki.org](https://kaikki.org/) | CC BY-SA 4.0 (also GFDL) |
| Spanish definitions | [Wikcionario](https://es.wiktionary.org/) (the Spanish Wiktionary) contributors, extracted by [kaikki.org](https://kaikki.org/) | CC BY-SA 4.0 (also GFDL) |
| Example sentences | [Tatoeba](https://tatoeba.org/) contributors; the `sentences` and `phrases` tables name the authors and the numbers of each, of the Spanish and of the English | [CC BY 2.0 FR](https://creativecommons.org/licenses/by/2.0/fr/) |

The glosses and definitions were shortened. Close to half of the glosses, and
many of the Spanish definitions, were written or reworded for Tilde
(`crates/tilde-pipeline/curation/`); these are shared under CC BY-SA 4.0 too.
So is the English of some two hundred sentences, which then name only who wrote
the Spanish.
The exact source files used are kept on the release page that
`source_release` in the database's `meta` table names, and recorded there by
SHA-256. The app shows this attribution
under Ajustes → Créditos de los datos.

## TUBELEX

```text
BSD 3-Clause License

Copyright (c) 2022-4, Adam Nohejl
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its
   contributors may be used to endorse or promote products derived from
   this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```
