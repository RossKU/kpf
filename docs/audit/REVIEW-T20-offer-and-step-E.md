# Review T20: an order as an object (`KpfTOffer`), the fixes of X9 and X10, and step E's money paths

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
