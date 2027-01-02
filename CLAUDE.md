# Working on Tilde

Read "Conventions" and "Where common changes go" in `docs/ARCHITECTURE.md`
first, and what `docs/STATUS.md` says was decided: much that looks odd is
deliberate.

## Before every pull request

A review in December 2026 found 716 issues, and most came from the same few
habits. So ask of every change:

1. **What happens when it fails?** The player sees it, in Spanish with its
   English, with a way on, and loses nothing. A failure is never a zero, a
   `null` or a success.
2. **What is it like after a month away, with a year of words, and for
   somebody who gets one in three wrong?** If it touches what is asked or
   when, `crates/tilde-app/src/tests/year.rs` has to say something about it.
3. **Does it work with the keyboard alone, and on a phone?** The robot player
   (`tests/browser/`) opens every screen by itself; teach it what is new on
   them.
4. **Is this number, name or text written anywhere else?** Then change it
   there too, or better, keep it in one place.
5. **Is what README, `docs/SERVER.md` and `docs/ARCHITECTURE.md` say still
   true?**

## Rules

- A fix comes with a test that fails without it, wherever a test can catch it.
- Known problems have a test already, marked with their number (`LOOK-03`,
  `PLAY-03`): `grep -rn "PLAY-03" crates tests`. When you mend one, take the
  mark away and keep the test. Never make a test easier to get it to pass.
- Don't trust yourself with a Spanish word. A meaning written by hand needs a
  source, and whatever changes in `content.db` is read by two who didn't write
  it, before it is published: `docs/WORD_CHECK.md`. The build stops otherwise.
- A document that has gone stale, or was only needed once, moves to
  `docs/archive/` (its README says how). So does a part of one.
- Run `scripts/check.sh` before you push, with `--server` if the server or
  `deploy/` changed.
