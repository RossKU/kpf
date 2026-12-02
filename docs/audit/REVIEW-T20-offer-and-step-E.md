# Review T20: an order as an object (`KpfTOffer`), the fixes of X9 and X10, and step E's money paths

> Names in this record are of its day: see `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

28 November 2026. One reviewer, one round. Read: `contracts/KpfTOffer.sil`, `KpfTPass.sil`, `KpfSlot.sil`,
`KpfTDayLeg.sil` (`end`), `KpfTCStep.sil`, `KpfTRest.sil`, `KpfTJoinC.sil`, the heads of `KpfTCallPay.sil`; every
line of `contracts/KpfT*.sil` that hashes a note (`i9(NOTE_TAG)`), reads what an account owes (`slice(76, 84)`) or
places a payment (`tx.outputs.length`); `Account::offered` / `taken_by` / `Offer`, `Shard::day_end`; the builders
`account_offer`, `offer_take`, `offer_off`, `rest_apply`; `docs/ARCHITECTURE-CLEARING.md` 15.10 to 15.13 and the
paragraph "X9 and X10" of 17.8j; `acmds.rs` (`aload_at`, `cosign_cmd`, `exec_offers_cmd`, `shard_note_cmd`),
`tcmds.rs` (`cosign_cmd`), `aobj.rs` (`outcome_with`, `encode`, `decode`).

Tests: `crates/kpf-protocol/tests/auditT20_offer.rs` (5, registered in the crate's `Cargo.toml`),
`crates/kpf-cli/tests/auditT20_cli.rs` (1; a module of `clearing_cli.rs`, since `kpf-cli` lists its test files in a
`Cargo.toml` this review does not edit: `cargo test -p kpf-cli --test clearing_cli t20_`), and the two tests of X9
and X10 in `auditT19_options_call_day.rs`, turned round (no test of that file is ignored now).

## Findings

| Id | Severity | What | Shown by | A fix |
|---|---|---|---|---|
| Y1 | **High** (where one key is paid under two covenant ids; not within one id) | `KpfTOffer.take` pays the user in **the last output wherever its account stands** (`m = tx.outputs.length - 1`). Every other script pays at `outputs - 1 - 4j` for its object at the input j, which is the last output for j = 0. One transaction with another script's object at the input 0 and the offered account at the input 3 pays both debts to the user's key with one output: the larger of the two, not their sum. Run: a note of the rest of 5 KAS that another shard (another id) owes the key, paid by `KpfTRest`, and the account offered for 7 KAS taken: the key gets 7.2 KAS for 12.2, the taker has the account for 2.2 of its own. By reading, the same with any script that pays that key at its reverse slot (`KpfTLeft*`, `KpfTCStep`, `KpfTCallPay`, the position family at `- 2j`), and with a library of two copies, a second `take`. Under one id it is refused (`take` asks two inputs under the id): the other debt is under another registry's id | `t20_y1_one_last_output_pays_the_price_of_a_taken_account_and_a_note_of_the_rest_of_another_shard` (engine) | `int m = tx.outputs.length - 1 - 4 * j;` in `take`, as everywhere; `offer_take` places the payment by the account's input |
| Y2 | **Medium** (reach by reading: all within a lateness after the day) | The fix of X9 writes a credit (owed below nothing) in the account while another ended option leg is left, **also where the shard is not called** (there "ended" is by where the account's output landed). `KpfTCStep` refuses an account whose owed is below nothing (`require(owes >= 0)`), and under a call `KpfTDayLeg` refuses a leg of a day after the call's time. A call stated with a time before the day (it may be a lateness behind the chain) finds the account with a credit and a leg that only a step takes: no step, no end. The leg's row keeps its units, and `KpfTCallPay` pays no claim and ends no call while a row has a unit: the called shard's claims wait for good | `t20_y2_an_account_that_holds_a_credit_and_a_leg_of_a_day_after_a_calls_time_is_left_by_no_script` (engine: the credit written not called; the end and the step refused; the same account owing nothing stepped) | Write a credit only under a call (not called and short: the leg waits, as X8's); or have `KpfTCStep` read a number below nothing as a credit set against the loss, the rest a first-class claim in its note |
| Y3 | Low to medium | What is left of X9: under a call the order of two ended legs still decides. Gain first: the credit pays the loss, the user keeps 11 KAS of coins. Loss first: the coins pay 25.8 into the called shard, then the gain is set off and 10.8 KAS are a claim on a shard that pays claims at a share. Anyone ends a leg in the order it likes; 17.8j says "the other order leaves the same" | `t20_y3_under_a_call_the_order_of_two_ended_legs_decides_between_coins_and_a_claim` (engine, both orders) | While another ended option leg is left, a loss is written as owed whole and no coin moves; the last ended leg nets and pays |
| Y4 | **Medium** (the number run; the refusal read) | `AObj::least_value` of an account is `pot()` = coins + owed. A covered account that owes holds its coins only, so `aload_at` refuses its file ("holds 1 KAS and its state says at least 76.2"): `acct-day-end`, `acct-call-step` and every other command on it. What X10 fixed is not reached from the command line. With a credit the bar is lower than the coins by the credit | `t20_y4_the_least_value_of_a_covered_account_counts_what_it_owes_as_coins` | For a covered account: `a_margin` (what it owes or is owed is no coin of its output) |
| Y5 | **High for whoever runs the round** (a tool's check, no script's) | `exec-offers` holds an offered account to the shard by the id its own state says (`x.shard == shard.sid`) and never asks that the account and the note are **under the shard's covenant id**. Objects under an id of anybody's making (a genesis needs no script of the library) that say the shard's id, coins and legs in no books are valued by coins and legs' gain and taken up to `--take-max`: `take` shows no shard. `offer-take` has the same gap, with a person reading | `t20_y5_exec_offers_takes_an_account_that_is_not_under_its_shards_covenant_id` (the command line, offline: the honest files given with another covenant id are valued at 25 KAS and taken for 7) | Refuse unless the account's and the note's covenant id are the shard file's (and, with a node, the shard is there); say it in 15.13 as a thing a taker checks |
| Y6 | Low | A note says the hash of a state, and a state names no output: two accounts of one user in one state (a clearing party's stock of round sizes, offered in one block) have one hash, and a note of either takes both. 15.13's way of withdrawing ("it offers again at another price": the note is then "of no account") leaves the old note good for the twin, at the old price | `t20_y6_the_note_of_an_account_that_changed_takes_another_account_of_the_same_state` (engine) | Say it in 15.13: an offer is withdrawn by `off`; `acct-offer` refuses (or spends first) while an unspent note of the same key and shard is known. Stock accounts are made to differ (a coin, a time) |
| Y7 | Low (read, not run) | `cosign` of an account's transaction marks "YOURS" for accounts only, and counts plain coins. A note of the rest, a claim or an offer of the co-signer's key, or its shard, spent in the file is shown as any object. Y1's shape (the taker's payment made of the co-signer's own note of another registry) reads "you are paid 7.2 KAS" | reading `acmds.rs` 244 to 352 | Mark every object that says a key given with `--key`; count what such notes pay into "you put in" |

## X9 and X10 of review T19

Both are **closed as they were stated** (engine; `auditT19_options_call_day.rs`, the ignore removed):

- X9: the held leg first writes no note; its 35 KAS are in the account as a number below nothing and in what the
  shard owes; the outcome as it stood (a note of 35 to the key) is refused. The written leg then takes the 35
  first and 15 KAS of coins; nothing is owed, the shard owes nothing more than before.
- X10: the ended leg's leaving pays 0.8 of the KAS kept back against what the account owes; the outcome as it
  stood is refused.

What breaks the fix is Y2 (a credit met by a call of an earlier time) and Y3 (the other order). Read and found
right: owed and credit are never both above nothing after `end` (a loss raises owed only once the credit is
spent); the shard's owed moves by `a1 - back` in step with the credit; the X10 block runs after the leg's own
payment and only with one leg; `KpfTJoinC` holds both accounts' owed to nothing (`m1.slice(75, 85) ==
m2.slice(75, 85)`); `KpfTAddC`, `KpfTAddSpot`, `KpfTAcctEnd`, `KpfTPass`, `KpfTOffer` ask exactly nothing,
`KpfTOwed` above nothing. Not read: the ends of statements over an account whose owed is below nothing (17.8j
says so itself).

## What was tried on `KpfTOffer` and held

By reading (no test written):

- **No other script takes a kind-24 note.** Every reader of a note fixes its kind: 6, 8 or 9 in the `KpfTLeft*`
  family (`require(tag == LEFT || tag == 8 || tag == 9)`: the `tag` argument is not free), 7, 11, 13, 14, 15, 16
  elsewhere; `KpfTNote` and the vault have another second field. An account's state begins `0x20`, a note `0x08 12`.
- **No other script writes one**, but a statement's outputs, which are what its claimer says: a false statement
  that nobody disputes writes anything under its id, an offer of another account of the same shard at a note's
  least among it. That is the family's standing premise, not this script's.
- **Counts.** `offer` 1 in and 2 out, `take` 2 and 1, `off` 1 and 0 under the id; the note is an input only where a
  script names it, and each entry binds all three places of `who`. `off` spends only a state of the note's form
  with the kind 24, by the key it says; the account and the shard are other outputs and go on under the id.
- **`take` on another object.** As `KpfTPass`: the moving part is 171 bytes (a marked account's is longer, a
  statement is another hash), the second key is not nothing (no shard), owed is exactly nothing (so no account
  that owes and none with a credit). The account's output holds at least what it held.
- **The time.** `offer` and `take` use `KpfTPass`'s rule unchanged: two things at will, then a lateness; a step
  and a call's step ask no time. Nothing new beside a hand-over twice. Not run beyond the author's test.
- **A note that stands again** after a statement lapses: the same account, the same user, the same price; no
  harmful case found but the twin of Y6.

## Step E, read

- `cosign_cmd` (accounts): every input is looked up at the node (or refused, or `--inputs-unchecked`), objects are
  held to states by their scripts' hashes, a signature is written only into a script of the library or a plain
  coin of the key. Against `tcmds.rs`: no single-registry rule (several ids are allowed; the scripts hold each
  output to its id). Y7 is what a reader is not told.
- `exec_offers_cmd`: an account that owes is refused by the builder (`owes_nothing`); `--take-max` caps the price;
  what the note held returns to the user out of the note itself. Y5.
- `AObj` kinds 32 to 37: `decode` writes the object again and compares, and `aload_at` holds the state to the hash
  in its script: a wrong reading is refused, never taken for another object. A rest (25) and a claim (36) with
  nothing paid are one hash: `shard-note` sends each to the script of its kind, and the script refuses the wrong
  shard. `outcome_with` keeps only objects whose hash is an output of the statement. Y4 is `least_value`.
- `shard_note_cmd`: routes by kind, called or not, dated or not; the scripts ask the note under the shard's id.

## Run, and not run

Run: `auditT20_offer` 5 passed; `auditT19_options_call_day` 10 passed, none ignored; `clearing_cli` 10 passed
(the nine before and `t20_y5`). The whole workspace was not run.

Not checked: Y2's call (that a call of a time before a day whose leaf is written is stated and applied: the
called shard is the model's, as in T19's tests); when `KpfTDayIn` first writes a leaf; `cosign` and `exec-offers`
with a node; two `take`s with a library of two copies (read only); statements over an account with a credit.

## Second round (28 November 2026)

Read: the working tree's changes to `KpfTOffer.sil` (`take`), `KpfTDayLeg.sil` (`end`), `Shard::day_end`,
`AObj::least_value`, and in `acmds.rs` `under`, `offer_take_cmd`, `exec_offers_cmd` and the `yours` closure of
`cosign_cmd`; `KpfTOpenC.open` and `KpfTSettle`'s payments, for what the fixes rest on. The tests of the first round
are turned round in place (same names); `t19_x9`'s other order with them.

| Id | Severity | Status | By | What |
|---|---|---|---|---|
| Y1 | High | **closed** | `t20_y1_one_last_output_...`, `t20_y1_two_takes_in_one_transaction_pay_at_two_places` (engine) | `take` pays at `outputs - 1 - 4j`. The first round's transaction (one output) is refused. With the account at the input 3: a note of the rest of another shard at the last output and the offer's price at the eighth of twenty, each a sompi less refused, the price at another place refused. Two takes by a library of two copies: one output refused, two places taken |
| Y2 | Medium | **closed** | `t20_y2_...` (engine) | Of a shard that is not called no credit is written (the first round's outcome is refused); the account is stepped under a call of a time before the day. No state found that no script takes: a credit lives only under one call, which does not end while the account's ended legs are in their rows. What the note at once costs is Y9 |
| Y3 | Low to medium | **closed** | `t20_y3_...` (engine, both orders), `t20_held_under_a_call_three_ended_legs_leave_the_same_in_every_order` (model: six orders by three cases, an account that owed and one whose coins fall short; engine: two orders), `t19_x9` | Under a call a leg that lost, with another ended option leg left, is owed whole and takes no coin; the last one settles. One outcome in every order, but for Y8 |
| Y4 | Medium | **closed** | `t20_y4_...` (the number run; `aload_at` read) | A covered account's least value, and a marked one's, is its coins |
| Y5 | High for the round | **closed** | `t20_y5_...` (command line, offline) | `exec-offers` and `offer-take --shard` refuse an account or a note (either alone too) that is not under the covenant id of the shard's file; `offer-take` asks for a shard's file. Read: under a registry's id an account has legs only by an entry through the shard it names (`KpfTOpenC` opens with none), so the id and the shard's id in the state are enough, short of a false statement nobody disputes. What `under` does not bind is Y10 |
| Y6 | Low | open, as said in 15.13 | `t20_y6_...` (engine, unchanged) | Not changed by the author |
| Y7 | Low | **closed** (read, not run) | reading `cosign_cmd` | Every kind that says a key is marked. Plain coins alone are still summed in "you put in / are paid" |
| **Y8** | Low | **open** | `t20_y8_under_a_call_the_order_decides_whether_a_premium_the_coins_do_not_pay_is_owed` (engine, both orders) | What Y3's fix leaves to the order. A leg held while another ended leg is left owes its need **premium included**; the last leg owes its loss only, and a premium the coins do not pay is nobody's debt. A call held with nothing gained and 5 KAS of premium, a call written with nothing lost, 1 KAS of coins: the held one last, nothing owed; the held one first, 4.2 KAS owed by an account of no leg (not ended until paid; a token leg left in it is sold for it). **Fix**: one rule for both: under a call the last leg also owes `need` whole (`due = need + back` whenever `called != 0`), or the held legs owe the loss alone |
| **Y9** | **Medium** | **open** | `t20_y9_of_a_shard_not_called_that_holds_less_than_a_gain_the_gain_is_noted_before_the_loss_is_owed` (engine, both orders, and the note paid) | Y2's fix takes X9's fix away where the shard is not called. A shard of 20 KAS; an account of 26 KAS, landed after the day, with a gain of 35 and a loss of 50. The gain first: 20 into the account and **15 a note of the rest to the key at once**; the loss then takes the coins and 4.2 KAS are owed by an account of no leg; the shard pays the note whole out of those coins. The user has 15 KAS for the 11 of the other order, the shard is 4.2 short; the user chooses the order, and lands its account after the day by an addition. **Fix**: not called, refuse `a1 > 0` while `others > 0` (the leg waits, as for `live`: for the other ended legs to leave first, for the shard to hold the gain, or for a call); the last ended leg writes the note |
| **Y10** | Low to medium (a taker handed the shard's file with the offer; not an Executor that keeps its own) | **open** | `t20_y5_...`, its last part (command line, offline) | `under` holds the account and the note to the shard's **file**, and the shard's file to nothing: the three under an id of anybody's making are a shard and its account to `exec-offers` and to `offer-take --shard`. **Fix**: `--registry REGISTRY-tx.json` (as `shard-open` and `acct-open` have, `registry_check`), the shard's file under the id that registry begins; or `--registry-unchecked` |
| **Y11** | Low (read, not run; closes when the position family leaves the library) | **open** | reading `KpfTSettle.sil` 107 to 112 against `take` | The position family pays at `outputs - 1 - 2j`, the account family at `- 4j`: a position's claim at the input 2 and an offered account at the input 1 name one output (`outputs - 5`), for side B's key and the account's user's. As Y1: one key, two registries' ids. It stands between every pair of the two families, not `take` alone. **Fix**: take the position family out (decided), or `- 4j` there |

### What was tried in the second round and held

- **Y3's hold.** By reading: owed and credit are one signed number through every leg but the last (a gain sets off
  owed before it is a credit; a loss takes the credit before it is owed), so the sum decides, and the last leg
  settles it against the coins once. Nothing but the premium (Y8) is forgiven to either side. The held `owes`
  cannot be sat on: `end` takes no signature, anyone ends each leg once its day's leaf is written, and the call
  does not end while a row has a unit. Whoever pays the held `owes` by `KpfTOwed` gives its own coins away. A
  sale of a token leg for it is a statement on an account with an ended option leg: wrong by its row (17.8j; not
  run).
- **The settle block under a call with a token leg left** (read, not run): it takes the coins down to a note's
  least where `KpfTCStep` keeps a KAS back for such an account (F113). The debt is the account's; the output of
  0.2 KAS is one a block takes in this transaction (X10's test has the same sizes). Whether the next statement
  on that account (a sale) is one a block takes at 0.2 KAS was not run.
- **Y2.** An account whose owed is above nothing meets `KpfTCStep` (it asks `>= 0`), `KpfTDayLeg` and a second
  call as before the fix; a credit meets no second call (above).
- **Y1.** Within the account family a place `outputs - 1 - 4j` is one object's: `KpfTCStep` uses three from it,
  the next object's begin four on.

### Run, and not run (second round)

Run: `auditT20_offer` 9 passed; `auditT19_options_call_day` 10 passed, none ignored; `clearing_cli` 10 passed (with
`t20_y5`). The whole workspace was not run.

Not checked: Y7 and Y11 by running; `exec-offers` and `offer-take` with a node (offline a file's covenant id is the
file's word, as its every field); a token leg in an account through `KpfTDayLeg` at the engine; statements over an
account that owes under a hold; Y9's addition after the day at the engine (the account's landing is set by hand).

## Third round (28 November 2026)

Read: the working tree's changes to `KpfTDayLeg.sil` (`end`) and `Shard::day_end` (Y8, Y9, the KAS kept by the
settle block), and `registry_holds` in `acmds.rs` (Y10). The four failing tests are turned round in place.

| Id | Severity | Status | By | What |
|---|---|---|---|---|
| Y8 | Low | **closed** | `t20_y8_...` (engine, both orders) | Under a call a premium is owed whole whichever leg is the last: 0.8 KAS paid and 4.2 owed in both orders. `t20_held_under_a_call_three_ended_legs_...` still has one outcome in every order |
| Y9 | Medium | **closed** | `t20_y9_...` (the model refuses the gain first, whether the account landed before the day or after; the loss then the gain at the engine: 11 KAS kept), `t20_y2_...` (engine: the second round's note at once and the first round's credit are both refused) | Of a shard that is not called and does not hold the gain, the leg does not leave while another ended option leg is left. What it costs is Y13 |
| Y10 | Low to medium | **closed** | `t20_y5_...` (command line, offline) | `exec-offers` and `offer-take --shard` refuse without `--registry` or `--registry-unchecked`; the shard, the account and the note under another id are refused against the registry; the honest ones are taken. Not attacked: `registry_check` itself (read in an earlier review) |
| **Y12** | Low | **open** | `t20_y12_of_a_shard_not_called_the_order_decides_what_an_account_owes_beside_a_premium` (engine, both orders) | Y8's rule is the called shard's alone. Not called, a leg owes its loss and never its premium, leg by leg, so the order decides what the coins pay first: an account of 3 KAS with a held call (5 KAS of premium) and a written one that lost 10 owes 10 KAS (held first) or 7.2 (written first); the shard has 2.8 either way. Older than this review's fixes. **Fix**: `due = need + back` not called as well (the premium is owed everywhere), or leave it and say so in 17.8j |
| **Y13** | **Medium** (nothing is lost; an account is held, its coins with it, at the will of the shard's owner or of another user) | **open** | `t20_y13_two_legs_that_gained_wait_on_a_shard_that_is_short_of_coins_and_due_no_call` (the model; the refusals at the engine are `t20_y2`'s) | Y9's wait is not always ended by a call. Two held calls of one account, both gained, the shard not called and short of coins: neither leaves. Where the shard's books also have another account's futures leg that lost, **no call is due** (run: with a long of twenty from 10 at any price up to 7; without it a call is due at every price). The account then leaves nothing and states nothing (X4) until the owner adds or the other user leaves; one such leg alone in an account leaves the same shard at once with a note. Neither leg here can come to owe anything (held, entered out of the money). **Fix**: count as `others`, for this refusal only, the ended option legs that can lose: a written one (dir 4, 6), or a held one whose entry was beyond its strike (`xe > 0`, read from the leg in the loop that is there); those leave first, by anyone, and no leg waits for coins |

Y6 and Y11 stand as in the second round (Y6 said in 15.13; Y11 until the position family leaves the library).

### What was tried in the third round and held

- **Y9's wait** (`t20_held_two_legs_that_gained_wait_for_coins_or_a_call_and_leave_by_either`, engine for each way
  out): the shard added to (both paid whole; or the smaller paid whole and the last one's rest a note); the shard
  called (both a claim). A leg that lost never waits, so an account with one of each leaves in the order loss,
  gain. The one case where none of this is anyone's to do is Y13.
- **Y8 with the hold**: by reading, under a call owed and credit are one signed number through every leg, the
  last included; the coins are taken once, by the last leg and the settle block.
- **The KAS kept** (read, not run): the settle block keeps a KAS for an account that goes on with other legs. The
  leg's own payment (`pay`, by `room = margin - NOTE_MIN`) still takes such an account down to a note's least:
  the same reason would ask a KAS there. Not run with a token leg.

### Run, and not run (third round)

Run: `auditT20_offer` 12 passed; `clearing_cli` 10 passed (with `t20_y5`). `auditT19_options_call_day` was not
changed in this round and not run again. The whole workspace was not run.

Not checked: Y13's call at the engine (the verdict "no call is due" is the model's `call_trace_outs`, the one the
builders state a call by); `registry_check`; a token leg through `KpfTDayLeg`; anything with a node.
