# The review rules before and after January 2027

*Out of date as soon as the rules change again. Written down from a page with
charts that explained [pull request 34](https://github.com/Tazwinator/Tilde/pull/34)
before it was merged. The rules as they are now are in the
[README](../../README.md#how-tilde-picks-what-to-ask).*

The trouble was the pile: a word that is due joins it, and it grew faster than one
session a day could work it off. FSRS was not to blame, and stayed. What changed
is what Tilde does around it.

| | Until January 2027 | Since pull request 34 |
| --- | --- | --- |
| Who goes first | The word whose date passed longest ago | The word furthest past the time it was meant to last |
| New words | Three in every normal session, whatever was waiting | Fewer the more is waiting, and none from five sessions' worth on |
| The same word again | As often as it came up, even twice in one session | Once a session, and a rest after three times a day unless it was missed |
| When a word is due | When 90 in 100 would still be known | When 87 in 100 would |
| The quiz at the start | The same ten words for everybody, over at the second miss | Up to 18, different each time and none that looks like its English, over at the third miss |
| Words the quiz takes as known | All checked on one day, half a year later | At most three a day, from a week later on, the rarest first |

## What it did

The numbers are from pretend learners who played the real Tilde, one evening after
the other, before and after. How many words were waiting, and what became of the
new ones, is in [STATUS.md](../STATUS.md#decisions-and-the-reason-for-each) ("New
words wait for reviews"). Three examples that say more:

- **Who goes first.** On evening 300, with 167 words waiting, *hijo* stood 4th in
  the old queue: known for two months, and 11 days late. *conducir*, missed four
  days earlier and meant to come back after six hours, stood 103rd, about a week
  of play away. In the new queue *conducir* is 9th and *hijo* 99th.
- **Half an hour, the first evening.** The word asked most came up 12 times with
  the old rules, and 5 times with the new ones.
- **The quiz.** Somebody who knows 300 words was mostly taken to know 1,800. Now
  it is about 100. It aims low on purpose: a word wrongly skipped isn't taught for
  months, and one wrongly taught costs a tap on "Ya me la sé".

## The price

Fewer new words, and each of them followed up. With one session a day and most
answers right, a pretend learner who really forgets still knew about 860 words a
month after the year, where it was 915. One who gets one answer in three wrong met
382 new words in a year and not 1,077, but all 382 were asked again within a week
of play, where 196 were before.

## To play it again

`cargo test -p tilde-app --lib -- year::show --ignored --nocapture` prints what the
year comes to. The commit before the change is `731469c`. To play that one, copy
`show` and `table` into its `year.rs`.
