# Plan: a better sequence mind

Status: ended 2027-01-01 without the final run. Casey agreed the plan. Step 1 passed: 60% to 80% of
two-symbol rules were lost. Step 2 raised the mean on seeds 1 to 4 only from -88 to -73, so the change
could not reach +75 and seeds 11 to 18 were left unused. Crowding is real and is not the main cause.
See section 12 of `RESULTS.md`. The rest of this page is the plan as agreed.
Base: `main` at 4ea8586 (0.3.1). CPU only.

## Where it stands

The sequence world asks the mind to guess the next of eight symbols from the last two. Scores are
summed over eight frozen episodes (1,024 guesses) after 30 training sessions.

| who is guessing | score |
|---|---|
| blank mind, seeds 1 to 4 | -768, -762, -772, -768 |
| trained mind, seeds 1 to 4 | -104, -100, -56, -90 (mean -88) |
| a plain counting table with the same training, mean of 200 random worlds | 235 (sd 66) |
| someone who already knows the answer table, seed 1 | 348 |

The counting table keeps one hit count and one miss count for each context and guess, and sees only
hit or miss, as the mind does. It was simulated separately in Python, so it is a guide, not an exact
ceiling. It shows that 30 sessions hold enough information to do far better than -88.

The mind's figures come from a release build of 1d1e781 (0.3.0). `learn.rs` has not changed since.

## What I think is wrong

The mind counts possible rules in a cache of 512 slots. In this world it can propose 1,312 different
rules: 128 pairs of context bits, 160 pairs of one context bit and a guess, and 1,024 triples. Only
512 of them (both symbols and a guess) can express the answer. A rule needs 24 sightings to be judged.
When its eight possible slots are full, a new rule replaces the least-seen one, and those counts are
lost. Grok found 503 of 512 slots in use after 30 sessions.

Hypothesis: useful rules lose their counts to this crowding before they reach 24 sightings.

This is read from the code and has not been measured. Step 1 tests it.

## Steps

1. **Measure, change nothing.** In a test build, count how often a two-symbol rule loses its slot
   before being judged, on seeds 1 to 4. **Stop here if fewer than 10% of the two-symbol rules that
   enter the cache are lost this way.** The hypothesis is then wrong, and this plan ends.
2. **One change.** Raise the cache from 512 to 4,096 slots. Admission rules, the 24-sighting minimum
   and the rules proposed all stay as they are. Tests first. Seeds 1 to 4 may be used freely.
3. **One final run** on seeds 11 to 18, which nobody has looked at. Compare the old and new builds
   on the same seeds.

## Pass or fail, fixed now

Passes only if all three hold on seeds 11 to 18, with 30 sessions and 8 evaluations:

- the mean sequence score is **at least +75**, which closes about half the gap from -88 to 235;
- the new build beats the old one on **every one of the eight seeds**;
- the mean grid score and the mean bandit score each fall by **no more than 10%** from the old build.

Anything else is a fail. A fail is written up in `RESULTS.md` and the change is not merged. Seeds 11
to 18 are used once; another idea needs a new plan and new seeds.

## What it costs

- Mind files store the cache, so the file format needs a version 4. Version 3 files must still load.
- Each facet holds eight times as many slots. That matters for the small boards this crate may run on.
  If the change passes, whether the larger size is the default is a separate decision.

## Not in this plan

Negative rules, a lower sighting minimum, chess, and publishing.
