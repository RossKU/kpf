# Review T21: the board (15.13 to 15.16) and the rule of an ended leg after T20's third round

> Names in this record are of its day: see `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

29 November 2026. Read: `KpfTBid.sil`, `KpfTOffer.sil` (`part`), `KpfTLegMerge.sil`, the rule's lines of
`KpfTDayLeg.sil`, `Account::filled / parted / taken_part / filled_part / merged`, `Shard::day_end`, the builders of
those, `trade_cmd`, `book_cmd`, `bid_open_cmd`, `chain_apply`, `exec_accounts_cmd`, `aobj::publish / published`.
Nothing under `contracts/` or `crates/*/src/` was changed.

Tests: `crates/kpf-protocol/tests/auditT21_board.rs` (9, new), two tests added to
`crates/kpf-cli/tests/clearing_cli.rs`, and T20's two set-aside tests turned round in
`crates/kpf-protocol/tests/auditT20_offer.rs`.

## Findings

| | Severity | What | Test | Fix |
|---|---|---|---|---|
| Z1 | Low | `KpfTBid.fill` pays the user the coins the account's state says and holds the account's output only to what its input held: nothing holds the input to those coins. An account of 20 KAS by its state and 0.2 KAS in its output is paid 40 KAS by an absent bidder. No script read here writes such an account (`KpfTOpenC` holds the output to the coins); `KpfTCStep` and `KpfTDayLeg` are written for one. | `t21_z1_a_bid_pays_the_coins_an_account_says_and_its_output_does_not_hold` (engine) | `require(tx.inputs[j].value >= coins)` in `fill` and `part` (in `part` the rest's `inputs[j].value - c1` is then never below nothing either). |
| Z2 | Medium | `sell --account` / `buy --account` hand the account to the best-priced bid that crosses the limit and fail where that bid does not take it; they do not go on to the next. `trade_cmd` asks neither the bid's template (as `book_cmd` does) nor `cmax`, `floor`, nor what the bid holds. A bid costs 0.4 KAS, opens at any price for any units with no signature, returns by `bid-off`, and is in every folder that reads the chain: one such bid above the real ones stops the close path of the tool and stands first in `book`. No coin is lost. | `t21_z2_a_bid_that_takes_nothing_stands_first_on_the_board_and_sell_fails_on_it` (command line) | In `trade_cmd` keep the bids for which `filled` (or `filled_part` of the order's units) is `Ok`, then sort. In `book_cmd` list a bid for the units it can pay for, or say what it holds against what one unit costs. |
| Z3 | Low | `KpfTBid.open` writes bids no `fill` meets: a price above the limit of its template's leg (the template is a hash; `bid-open`, which has the market, does not ask either), and a `cmax` or `floor` whose product with an account's units is beyond 64 bits (`cmax` at the largest number takes no account of eight units or more). The coins return by `off`; the bid stands on a board meanwhile (Z2). | `t21_z3_a_bid_is_opened_that_no_account_fills` (engine for the openings, model for the fills) | `bid-open` refuses `--price` above the market's limit and bounds `--coins-a-unit` / `--floor-a-unit` by it; `Bid::opens` the same where it is given the leg. |
| Z4 | Low | The third round's "a lateness old" is counted from where the account's output landed (`OpTxInputDaaScore` of the account), not from the present. An account with two legs that gained, of a shard short of coins and not called, whose output landed before the day (any account that held its options to their day) or within a lateness after it, is refused however long it waits; the refusal says "a leg that may lose". It leaves only after its user writes the account again a lateness after the day by a script that has nothing to do with the day. 17.8j says "a lateness at the most". | `t21_z4_the_wait_of_two_legs_that_gained_is_counted_from_where_the_account_landed` (model) | `KpfTDayLeg.end` takes an input `f` as the at-will scripts do and counts `now` as the later of the account's landing and `f`'s; or 17.8j and the refusal say that the account is written again, and the tool does it. |
| Z5 | Medium | `exec-accounts` without `--shard` takes "the one shard in the folder", and `chain_apply` writes into the folder the file of every shard published under the registry. A second shard (another clearing party's, or anyone's of 1 KAS through an anchor) makes every round take nothing. `--shard FILE` is no way round it: the shard's file is another after each transaction that writes the shard. | `t21_z5_a_second_shard_under_the_registry_stops_the_executors_loop` (command line; `acct-read` in the place of the node) | The loop keeps a shard's id (`--sid`, or that of the first `--shard`) and takes the file of that id from the folder. |
| Z6 | Low | `buy` (to open) holds the price a unit to the limit and nothing else: what is paid is the offer's whole price. An offered account of one unit that holds 5,000 KAS of coins at a unit price under the limit takes 5,000 KAS of the funder's coins into an account, to be had back by a statement and its wait. A bid has `cmax` for this and `exec-offers` has `--take-max`; `buy` has neither. | none (read) | `--pay-max`, or a bound on the coins a unit as a bid's. |

## The two tests of T20 that were set aside

- `t20_y12_...`: **closed**. Both orders at the engine leave 0.2 KAS of coins, 12.2 KAS owed, 2.8 KAS more in the
  shard: the premium is owed whole of a shard that is not called too.
- `t20_y13_...`: **closed for an account that landed a lateness after the day** (model on the shard with the other
  account's long, engine on the shard without it, both orders: 36 KAS of coins, a note of 40, the shard 10 less
  and owing 40). What is left of the wait is Z4.

## What was tried and held

Run (engine unless said):

- A bid under another id than the account's, and an account under another id than the bid's: refused. The user's
  signature alone fills; a bid of no unit left is filled no more; its key spends it.
  (`t21_held_a_bid_under_another_id_takes_no_account`)
- `KpfTOffer.part` on an account of 2.5 units and a sompi's worth, coins and price that do not divide: coins
  down, price up, the books to the sompi what they were, the outputs hold what the one held; the other rounding
  of the coins, a sompi less paid, the part and the rest in the other order: refused. A rest under a unit has no
  part. (`t21_held_a_part_of_an_offered_account_whose_units_are_not_whole`)
- `Account::merged` on 4,000 random pairs (model; 2,319 merged, the others refused by the model and not looked
  into): the entry is the least (long) or greatest (short) price of the rounding; the time the later; the
  shard's number of the one leg never above that of the two, below by under a sompi a unit and one (8,705 sompi
  at the most, of legs up to a million units). **Noted, no finding**: at a later price the one long leg gains up
  to one sompi more than the two did (the floor of one worth against two): the merge's rounding is against the
  user at the entry, and the user has a sompi of it back at the exit, never more.
  (`t21_held_on_random_pairs_a_merged_entry_is_the_rounding_against_the_user`)
- `KpfTLegMerge` in an account of six legs, the pairs (0,2), (0,5), (2,5), (3,4), with units that are not whole:
  taken, count five, the other legs in their order; a sompi less in the output refused; the merged leg written
  where the second was (told the right entry) refused; two option legs that are the same in everything refused
  where two such futures legs are taken. (`t21_held_legs_are_made_one_at_any_place_of_six_and_no_option_leg_is`)
- `Shard::day_end` (model): three ended legs, two sets, shards of 0 to 100 KAS, accounts of 1 to 60 KAS, owing
  10, owed 7 or neither, called and not (landed a lateness after the day): 240 cases, six orders each, one
  outcome a case. (`t21_held_three_ended_legs_leave_the_same_in_every_order_called_or_not`)
- `aobj::published` on 20,000 payloads with bytes changed or cut: no panic in reading, hashing, encoding.
  (`t21_held_a_payload_of_any_bytes_is_read_without_a_panic`)

Read, not run:

- `KpfTBid.fill` / `part` against what the model refuses (two legs, an option or token leg, a marked account, one
  under a statement, owing, owed, another shard, another market with the same scale and limit): the count is held
  to 1, the way to 1 or 2, the moving part is typed 171 bytes (a marked account's is 180; a statement is another
  object), the bytes of what is owed to nothing, the shard's id and the template are in the bid's hash, and the
  template is made of the terms and the leg that the account's own hash is checked against. The builder refuses
  each before the engine is reached, so none of these was run at the engine.
- The leg's 32 bytes at 33..66 are not in the template. `KpfTEnterS` (line 182) holds a futures leg's to its
  time and zeros, and `KpfTLegMerge` keeps the first leg's 42..66; the time is what 15.14 says a bidder is not
  protected from.
- No twin of a shard: its id is of its anchor's outpoint (`KpfTShardOpen`), an account's second key is held to
  the shard's owner at an entry (`KpfTEnterS` 135), and the periods are in the id (`KpfTOpenC` 104).
- One fill a transaction under an id (`OpCovInputCount == 2`), the payment at `outputs - 1 - 4*j`; `left - size`
  and `pay` cannot go below nothing (`size <= left`, `pay >= NOTE_MIN`, `pay <= held - NOTE_MIN`); the products
  are bounded by a leg's size bound, and beyond 64 bits a script fails (Z3 is the case of `cmax`).
- `KpfTLegMerge`: nothing of the moving part but the time and the count is written; `size / sc <= MARGIN_MAX /
  lim - 1` is `leg_size_ok`'s bound; `ep + 1` at the limit fits.
- An account that is owed is refused by `KpfTEnterS`, `KpfTEnterSD`, `KpfTJoinC`, `KpfTAddC`, `KpfTAddSpot`,
  `KpfTPass`, `KpfTOffer`, `KpfTBid`, `KpfTLegMerge` (the bytes of what it owes are held to nothing), and is
  written by `day_end` only with no leg a step takes: the rule's premise holds as far as these go.
- `chain_apply`: a state is held to an output's script, to the registry's id and to its least value; books are
  attached only where the tree's root is the spent shard's. A vault's file is written under any id (its own):
  anyone's payload puts vault files in a folder; nothing read here acts on one that is not named.
- `book_cmd` and `trade_cmd` (to open): the price a unit is truncated toward nothing, under a sompi a unit; the
  best row is the first; a part's price is the script's.

## Not checked

- Whether an account with ended option legs is in fact written again at will (Z4's way out): `KpfTOffer.offer`
  and `KpfTAddC` were not read for it and nothing was run.
- A call out of its time against the rule's premise ("a call that lands after is of a time at or after those
  days"): `KpfTChange`, `KpfTChangeLate` and the call's scripts were not read.
- `KpfTCStep`, a statement, a hand-over meeting an account that is owed, at the engine.
- Whether another script of the library takes a bid or an offer's note at a place it names (90 scripts; only the
  five above were read).
- `registry-sync` against a node, `exec-offers` (`exec_offers_cmd` was not read), and what a transaction that
  publishes nothing leaves in a folder (the file of what it spends goes to `spent/` and no file is written: a
  statement stated with `--no-publish` is not seen by a folder).
- The arithmetic of `fill` at the largest units and the limit price at the engine (a test's bid cannot hold it).
