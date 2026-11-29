# Review T22: the tool since T21 (the loop's house, an entry in one command, the indexer, the feed)

29 November 2026. One round, a reviewer of its own, over `git diff 9172779..HEAD -- crates tools web`. Read:
`exec_accounts_cmd`, `exec_keep`, `shard_as_in`, `enter_cmd`, `t0_auto`, `chain_apply`, `trade_of`, `candles_cmd`
(`crates/kpf-cli/src/acmds.rs`), the gating of the position family (`thin_artifacts.rs`, the `Cargo.toml`s,
`script_of`, `exec_run_cmd`), `tools/feed/xag_kas.py`, `web/chart/index.html`. No script was read: the comments of
`contracts/` changed and no code line did. Nothing was run on a node: A1 and A3 are counted, not measured.

Tests: `crates/kpf-cli/tests/review_t22_exec.rs` (a module of `clearing_cli.rs`), two, turned round by the author
where the finding is closed; the loop's own test has the rest
(`an_executor_of_accounts_keeps_house_over_its_folder_at_the_command_line`).

## Findings

| | Severity | What | How it was shown | Fix |
|---|---|---|---|---|
| A1 | High (the tool) | `exec_keep` read the chain's time once, before it read every file of the folder (a question to the node a file) and before the round's earlier acts (three seconds of waiting each, and their building). Each step was stated at that time less 10. With a lateness of 100 DAA (ten seconds), a step that was a round's second or third act, or any step over a folder of fifty files, landed late: `KpfTChangeLate` gives the whole bond away, half to whoever ends it | read | the time is asked of the node again as each step is built, and the step's own command takes its time; a step whose bond is over `--bond-max` is not stated |
| A2 | High (the tool) | `KpfTPoint.dismiss` had a builder and no command. A dispute that landed after the last time to dispute is not lapsed (`stated-lapse` refuses it, the loop passed it over) and is not to be answered: the claimer's account stood under it. A disputer gets there by waiting for the moment between the statement's dispute period and its last time to dispute, where the loop was a round late | read | `stated-dismiss`; `exec-accounts --do dismiss`. The statement stands again and the next round applies it (the loop's test) |
| A3 | Medium | an entry's time was its funder's first coin's less 30, of a coin up to 30 DAA old (60 with `--funding`): with the seconds a build takes it could land more than 100 after its time. A late entry loses its bond and leaves its account marked | read | the coin's time less 10, of a coin no older than 40; the funder sends itself a coin where its first is older than 20; before the transaction is sent the chain is asked again, and nothing is sent where less than 30 DAA are left |
| A4 | Medium | `trade_of` read the states of a transaction's payload and held them to nothing (`chain_apply` holds each to an output before it writes its file). A bid ended by its owner's key, carrying the payload of a fill, was written as a trade at the bid's price, and `candles` counted it. An offer and its account spent together by their user read as a take | a test (it passed while the finding stood) | a trade is read of the states the transaction's outputs have, under the registry, with their least; an offer taken is a trade where its leg is in an account of another key |
| A5 | Medium | `exec_keep` loaded the shard's file first, and a shard under a statement has none: nothing was kept while a call or a draw stood. With `--do all` a note applied by the round spent the shard before the round's take | a test; read | the loop reads one file of its shard where it begins (which shard, which library, which registry); the shard's file of now is asked for by a note alone; a round takes first and keeps house after |
| A6 | Medium | the feed wrote the middle of whatever its venues said: one at zero and one right gave half the price. Where no venue answered nothing was written and the old price stood, of any age. A step's bond had no limit, where a take's price has `--take-max` | read; the feed's function with venues of its own | a venue that says zero or no number is left out; two venues more than `--apart` per cent from each other (3) write nothing; `exec-accounts` reads no price file older than `--price-age` seconds (120); `--bond-max`, required with `liq` |
| A7 | Low | the round's price was read inside the walk over the folder: an empty file ended the round at the first account, and the statements after it were left. The feed opened its file to write it, and a reader between the two found it empty | a test | the price is read once, before the walk, and one that is no number states no step; the feed writes beside the file and puts it in place whole |
| A8 | Medium | after the funder sent itself a coin the command waited for its largest coin to be newer. With two coins of a like amount the change is the smaller, and the command ended with "run again", which sent another coin | read | the first coin of an entry is the freshest the funder has |
| A9 | Low | the cut of the position family took four tests that are not of it out of the default build: `t1b_fixed_lib_check_refuses_what_is_not_a_library`, `t1b_b2_registry_check_takes_only_a_genesis_of_anchors_of_one_library`, and the refusals of `sign_apart` (`t1b_r14_...`, `t1b_fixed_f19_...`) | read | **open**: to be written over an account |
| A10 | Low | the chart page set a row of `trades.json` as markup, read `?dir=` of any site, and loaded its library without a hash; two candles of one time (a clock set back) stop the drawing | read | rows are text; a folder of the page's own site; the library is held to its hash; times that rise |

## What held

- `in_time`, `last_dispute`, a statement applied at `landed + age + 2` and the lapse's passing over, against
  `KpfTChangeSettle`, `KpfTChangeLate` and `KpfTPoint`.
- Another shard's accounts are passed over; a foreign note fails before anything is sent.
- No path that pays fees without end: a failure is before the sending, a round does `--acts` things.
- The funder sends itself a coin only with `--submit`, and the wait ends.
- `lib_copy_least` for 64 and for 90 scripts. No script of the position family is reached by a command of the
  default build; `script_of` and `exec-run` refuse before anything is spent.
- `candles` over honest trades.

## Not looked at

The other test files of the default build against the build with `legacy`, name by name; `registry-sync`'s
following of the chain; `Account::c_state` against its builder for accounts of several legs.
