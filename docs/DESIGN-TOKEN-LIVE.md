# Design: token collateral on the live forms (8 December 2026)

Status: a design on paper by one protocol designer, at branch `par/token` from `55d45a1`. Nothing compiled, run or sent
to a node; no script or source changed. `docs/PRINCIPLES.md` holds over this page. Step T1 (section 3) is built since:
"As built, T1" and "The merge of T1 with the review line" hold over the sections above them where they differ, and so
does each "As built" section after them over those before it. Step T2 (section 4) is built since: "As built, T2". Step
T3 is designed in "T3 design" and built in part ("As built, T3"). The review line's corrections of review IR26 on the
token form came after T1 on that line and were joined to T3 and O2 later ("The corrections of review IR26 on the token
form", the last section, and "As built, the review line joined" in docs/DESIGN-OPTIONS.md). It answers the founder's decision of
7 December 2026 (three kinds of position; the 171-byte family's features ported to the live forms, marks first, then
token collateral).

Marks on numbers: **(c)** computed here with `node -e` from the reference terms of `docs/ECONOMICS-AS-BUILT.md`
(maintenance 500 bp, tolerance g 50 bp, liquidation fee 50 bp, bond rate 1,000 bp, grid and max delay 100 DAA, dispute
period 600 DAA, `P_PRICE` 1,800 DAA; ten DAA a second); **(m)** measured or read, with where; **(e)** estimated;
**(a)** assumed. Bytes are given twice: my reading, and the copied part plus four times the new part
(`DESIGN-MARK-LIVE.md` 3.9's rule). Plan on the second. Words: *the token's side* is the side whose margin a token
is; *the other side* the side it faces; **TK** what the token counts; **p\*** the price it counts and pays at; **h**
its haircut; **cap** the most a unit counts at; **V** the vault's id; **R** the token's side's shortfall at the end
(its loss and fee beyond its coins). **P183-T**, the example throughout: A long 10 units at 10 KAS (100 KAS of
notional), margins 10 and 10 KAS, and 100 tokens of A's added at 0.5 KAS a token, cap 0.5, h 30 %.

## 0. The answer first

1. **The 171 family** let a reserve-backed position hold a token in a vault of its own, counted at the stated price
   less a discount, for its standing and for coins out; tokens left by the user's statement (kind 14) or were sold to
   a stranger for KAS when the position owed its reserve (kind 15); a debt state carried what nobody bought (section 1).
2. **One rule for both forms.** A token leg is margin of a side in the position, never of a reserve. It counts as
   coins worth TK = worth(amount, p\*) x (1 - h), p\* = min(the stated price, its cap), for its side's standing
   only: never for a coin that leaves. At the end its side's coins pay first; the shortfall R is paid in its tokens at
   p\* (1 - h) a unit to the key of the other side; the rest goes back. One price and one haircut, for counting and
   paying. No debt, no buyer, no sale (2.1).
3. **The price** is a market of the position's own committee, named by the token: the price at which a set depth of
   the token sells into the bids, averaged over ten minutes (a). Stated and disputed as any price, answered by the
   committee's note on a dispute; the committee outputs nothing continuously (2.3).
4. **A reserve holds no token** and its floor, gate, call and withdrawal do not change: a reserve takes no price
   (rebuild D) and pays its floors at once in coins. Tokens owed to a side behind go to its owner's key (4.3).
5. **Custody is the 171 vault** (born once, one output under its id, the tokens owned by it), with new tags; the
   position's end never waits on a token's transfer: it writes a vault note that anyone pays later (2.4).
6. **No built script changes.** A token position's fixed part carries a tag, and its token leg is 144 bytes: every
   built script that opens a position or a leg refuses it (2.5). Eight new scripts: **19,980 bytes by my reading,
   32,028 at four times**; the 183 step alone 11,790 / 19,098 (3.1, 4.1).
7. **Safety, in numbers** (c): a 2x pump of a token worth 1,000 KAS takes 400 KAS of the other side without a cap and
   nothing with one; a 30 % haircut covers 250 s on a token of 50 % daily volatility whose leg is a tenth of its book
   (18.6 %), not 30 minutes (31.8 %); a dump that must hold ten minutes costs about 3,600 KAS on a 2,000 KAS book
   against 140 KAS it can win (section 6).
8. **Recommended: wait.** Build nothing of it before run W3 shows the 249 form on a node and `par/exit` has merged;
   then the 183 step alone, a testnet run of it, then the 249 step. Now, with no script: log one KOB token's executable
   bid and depth for a week to set the haircut by measurement (section 9).

## 1. What the 171 family did

| What | Where (file:line) |
|---|---|
| A token leg is direction 7: the market, V in the committee's place, scale, price limit, amount, 7, the discount in bp. The market's name is the hash of the token (its covenant id, its template's hash, its extension) under tag 18: no token is priced as another | `contracts/legacy/backed/KpfBackedDepositToken.sil` 110-131, 142-144; `crates/kpf-protocol/src/backed.rs` 60-87, 124-127 |
| The discount is at least the liquidation fee's rate and twice the tolerance, the whole at most | `KpfBackedDepositToken.sil` 133-140; `backed.rs` 648-651 |
| Tokens enter with no statement ("more margin is safe at once"), the user and the reserve's holder signing; the vault born in the same transaction, its id recomputed as the consensus derives a genesis (so one output under V); the tokens owned by V (scheme 4), borrowing off; the token's program held to its template's hash and two lengths; the position waits by its own time; a leg more counted | `KpfBackedDepositToken.sil` 3-17, 146-209; `crates/kpf-protocol/src/thin_build.rs` 3705-3772 |
| The vault's state (tag 16 under 12): the id its position's objects are under, the token, the amount. The vault note (14 under 12): the leg alone and a key | `KpfBackedDepositToken.sil` 19-24; `backed.rs` 89-122 |
| Counted in a sixth sum TK of a 120-byte row: the worth at the row's price less the discount, rounded down, and a sompi; taken as coins for the standing **and for coins out** (the user withdrew its coins against its tokens); "every leg" refused while TK is something | `backed.rs` 305-308; `docs/ARCHITECTURE.md` 16.14 (step 2) |
| Kind 14, tokens leave: the user's, the position standing without them by a withdrawal's test | `contracts/legacy/backed/KpfBackedAnswerTokenOut.sil` 267-281 |
| Kind 15, a sale: of a position that owes its reserve; the stater pays at least the worth less the liquidation fee's rate, the reserve paid first by a ledger note; its bond a hundredth of the payment at least; ended by anyone after its life | `KpfBackedAnswerTokenOut.sil` 282-310, 315-363; `backed.rs` 683-692, 1104-1111 |
| A position that owes (bytes 76..84): a liquidation leaves it owing what the coins did not pay; the call close goes on with its token legs, owing; anyone pays it | `docs/ARCHITECTURE.md` 16.17-16.21; `backed.rs` 661-676; `crates/kpf-protocol/src/reserve.rs` 875-879 |
| The vault note is paid by anyone, nobody signing: the tokens whole to its key, no output under V | `contracts/legacy/backed/KpfBackedPayVaultNote.sil` 3-10, 101-146; `thin_build.rs` 3774-3804 |
| The token row's price is the reserve's committee's, opened from the reserve's seed | `docs/ARCHITECTURE.md` 16.14 (step 3); `thin_build.rs` 2927-2929 |
| Sizes (m): a deposit 6,446 bytes, storage mass 124,873, the vault and the tokens a KAS each; a payment 5,403 bytes, 43,216, its payer 1.187 KAS better off; scripts 1,466, 3,847, 955 and 1,154 bytes | `docs/ARCHITECTURE.md` 16.24; the legacy manifests |
| Left open: a position owing more than its tokens are worth owes for good (N41); coins reaching a called reserve after its last claim go to its owner (F114); run at the engine only, never on a node | `docs/ARCHITECTURE.md` 16.19, 16.22, 16.24, 16.26 |

The documents: the goal's row "a token held in the position counts at a discount; a spot purchase and a futures sale
in one transaction" (`docs/GOAL.md` 46, 70); a statement's bond counts a token's worth among what a lie moves
(`docs/DESIGN-WHOLE.md` 90, 131, 141); `docs/MARKETS.md` names no token market.

**Tokens on Kaspa.** The consensus has one asset, KAS (a); tokens are covenant programs under the KCC conventions:
KCC-20's state (amount, owner, owner scheme, borrow scheme and guard, extension), and five owner schemes, the last a
covenant id that needs an input of that lineage (`docs/RESEARCH-KASPA-PLATFORM.md` 338-347); a vProg holds KAS only
today (231-234). KOB knows two state codecs, `kcc20` (112 bytes) and `kron` (46), and gives each program a profile:
its slots, carrier floor and powers (mint, burn, freeze, seize, blacklist) (`vendor/kob/docs/spec/token-programs.md`
9-44, 147-163). The reference KCC-20 has only `transfer` and `transfer_delegator`, three token outputs at most, exact
conservation, a covenant-id owner authorized by any input of that id (`vendor/kob/contracts/kcc20/KCC20Ref.sil` 39,
81-84, 108-144, 205). The bridged stables (kUSDT, kzUSDC) are `kcc20` holders whose backing rests on a bridge's
signers (`token-programs.md` 318-374). The 171 vault takes any `kcc20` program by its template's hash and two
lengths (`KpfBackedDepositToken.sil` 163-176); the tool built the reference's only. `kron` needs a codec of its own.

**Kept, dropped, changed in the port.** Kept: the vault and its custody, the market named by the token, the deposit
signed by both, the floor of the haircut. Dropped: coins out against tokens, the sale to a stranger, the debt.
Changed: payment in kind at one price; a cap; V moved to the leg's tail so the committee keeps its place; new tags.

## 2. The rule, and its objects

### 2.1 The rule (both forms, every cell, with the holding fee or without)

1. **A token leg is margin of one side in the position.** A side behind keeps its margin in its reserve, and a reserve
   holds no token; so cell (c) of the 249 form, both behind, takes none.
2. **It counts for staying, never for leaving.** TK = worth(amount, scale, p\*) x (10,000 - h) / 10,000, rounded down,
   counts in its side's standing: whether it is liquidated, whether it is below its line, whether another key's exit
   of it is WRONG (`par/exit`, IR12-5). A withdrawal's floor and a mark's floor count no token: no coin leaves
   against it.
3. **At the end, coins first, then tokens.** R = what the token's side owes beyond its coins (its loss and its fee).
   u = R x scale x 10,000 / (p\* x (10,000 - h)), rounded up, at most the amount, goes to the key at the other side's
   place; the rest to the key at the token's side's place (a price of 0: 2.3). Beyond all the tokens, the gap is the
   other side's, as a gap beyond coins is today.
4. **No end waits on a token.** The end writes a vault note under the registry's id; anyone pays it.

### 2.2 The token leg and the position (bytes)

| Bytes | What |
|---|---|
| 0..33 | push(name): `blake2b(i9(18) + push(token id) + push(template hash) + push(extension))`, as `backed.rs` 82-87 |
| 33..66 | push(committee): the position's own committee (the tool: the first leg's; both sign it) |
| 66..75, 75..84 | the scale; **the cap**, in the price limit's place |
| 84..93 | the amount, in the token's units |
| 93..102 | the direction: 71 where it is side A's margin, 72 where B's |
| 102..111 | h in basis points, in the entry's place: at least the liquidation fee's rate and twice g (150 bp at testnet terms), below 10,000 |
| 111..144 | push(V) |

The position's fixed part is `blake2b(terms(90) + push(root) + i9(35))`, `root = blake2b(pre + leg)`, `pre` the chain of
its futures legs: **the token leg is the last leg**. Its count counts it (six legs at most). Its output holds the
margins, 1 KAS for each side behind (`BEHIND_LEAST`), and **VL = 1 KAS more for its vault note**. A statement's trace
has one row a leg, so the token row is the last row: its price is the token's, its sums are the row before's, and both
its chains append the leg as it is (no entry moves).

### 2.3 The token's price

- **A market of the position's committee**, named by the token. Its feed (the market's file; a): the price at which D
  KAS of the token sells into the bids of its venues (the executable bid, not the last trade or the middle), averaged
  over the last W = 10 minutes of grid times. Members sign it each grid time and keep the signatures; a dispute is the
  request, and their posts on it are the answer's inputs (`docs/RESEARCH-COMMITTEE-ONCHAIN.md` 0, 9). One committee
  for every leg of a position adds no committee a position depends on.
- **The cap** (both sign it at the deposit): p\* = min(the stated price, the cap). The tool proposes the lower of the
  ten-minute average and the day's median at the deposit (a). A pump above the cap counts and pays nothing more.
- **A price of 0.** In a close (kind 4) stated by either side's key it is right by construction: the token counts
  nothing, and where R is something its units go to the side that did not state it (the stater gives up its claim on
  them), else back to their owner. Stated by any other key, and in a liquidation (kind 3), 0 is judged by the
  citation like any price (nothing sells), and then every unit goes to the other side where R is something. So each
  side can always close, whether or not the token's market is answered: the other side giving up its cover, the
  token's side giving its units, or keeping them where it added coins first (`KpfBiDeposit` and `KpfBiDepositBehind`
  take a token position, 2.5).

### 2.4 The vault and the vault note

- **The vault** is the 171 one: an object (`KpfObject`'s slot) under an id of its own, born by the deposit, exactly one
  output under V (its id recomputed: `KpfBackedDepositToken.sil` 152-161), the tokens owned by V (scheme 4), borrowing
  off, the program held to its template's hash. Its state takes **tag 37** (`i9(12) + i9(37) + push(rid) + push(id) +
  push(tpl) + i9(pre) + i9(suf) + push(ext) + i9(amount)`), so the legacy `KpfBackedPayVaultNote` (tag 16) opens none.
  It and its tokens' output hold 1 KAS each.
- **The vault note**: `blake2b(i9(12) + i9(36) + push(blake2b(32 zero bytes + leg)) + push(to) + i9(u) + push(owner))`
  under the registry's id, holding VL. It is a flag-2 entry of the end's `outs`, which `KpfStmtApply` writes under the
  statement's id (`contracts/KpfStmtApply.sil` 162-180); the token state scripts hold its form (tag, the leg, the keys
  at their places, u at most the amount), the end its u. Every other write under the live registry is held by its
  script (`docs/DESIGN-RESERVE-EITHER-SIDE.md` 9.6), so nothing else writes one.
- **Paid by anyone** (`KpfBiPayVaultNote`): u units to `to`, the rest to `owner`, one output where either is nothing;
  no output under V; the vault's two KAS carry the two outputs.

### 2.5 Why no built script changes, and which take a token position

- **Refuse it** (they rebuild the fixed part from the terms and root, without a tag or with `i9(34)`): the three state
  scripts (`KpfBiState.sil` 140, `KpfBiStateBehind.sil` 140, `KpfBiStateLegsBehind.sil` 138), the ends' and the
  withdrawals' answers (`KpfBiAnswerClose.sil` 151; `KpfBiAnswerCloseLegsBehind.sil` 168), the price answers
  (`KpfBiAnswerPrice.sil` 142; `KpfBiAnswerPriceLegsBehind.sil` 150), merges, nets, the 249 closes by both, hand-overs
  and offers, and the mark's apply.
- **Cannot open its token row**: `KpfStmtAnswerRow` takes the position's hash and so answers its futures rows rightly,
  but its leg is 111 bytes and its opening is a `require` (`KpfStmtAnswerRow.sil` 236). **This is why the leg is 144
  bytes**: a 111-byte leg of direction 7 would be answered there as a short futures leg (direction % 8 is no option
  code: 249-258, 304-305), so anyone could answer an honest token row WRONG.
- **Take it, the fixed part unopened**: `KpfBiDeposit`, `KpfBiDepositBehind` (coins added: wanted), `KpfBiHandOver`,
  `KpfOfferTakeBilateral` (183: the side goes with its tokens, both sign: wanted), and `KpfBiCloseBoth` (183: it would
  end the position with its vault unpaid for good; both keys sign it, so nobody else loses; the tool refuses it).
  The shared `KpfStmtDisputePoint`, `KpfStmtApply` and `KpfStmtVoid` take a statement by its hash, as for any.

## 3. The 183 form (step T1)

### 3.1 Scripts

| Script (new) | From (bytes, m) | What it adds | Mine | Four times |
|---|---|---|---|---|
| `KpfBiDepositToken` | 171 `KpfBackedDepositToken` 1,466 | both keys sign; the token's side in the position; no token leg yet (its fixed part opens untagged) and no fee flag; the leg of 2.2; V born; the tokens to V; the position with the leg last, the tag, a leg more counted, VL more, its cooldown written as `KpfBiDeposit` writes it | 1,850 | 3,002 |
| `KpfBiStateToken` | `KpfBiState` 1,932 | kinds 3 and 4 (and `par/exit`'s executor); `tx.daa >= t0`; the leg shown, last; the token row last; `outs` the built entries and then the vault note's flag-2 entry in its form; the bond of S9 | 2,380 | 3,724 |
| `KpfBiAnswerCloseToken` | `KpfBiAnswerClose` 3,298 | point 0: TK in the standing and in the fee's `avail`; R, u (split as `quoteAt` is, so no product passes 64 bits); price 0's rule; `outs` exactly | 3,900 | 5,706 |
| `KpfBiAnswerPriceToken` | `KpfBiAnswerPriceBehind` 1,703 | every even point of a token position, of both forms: futures rows as built, the token row by its market's citation or price 0's rule; the token row's odd point (sums carried, both chains append the leg, a price not below 0) | 2,500 | 4,891 |
| `KpfBiPayVaultNote` | 171 `KpfBackedPayVaultNote` 955 | 2.4's vault note, in one or two outputs | 1,160 | 1,775 |
| **T1** | | five new; no built script changes | **11,790** | **19,098** |

### 3.2 The end, on P183-T (c)

`KpfBiAnswerClose`'s dues and fee, with TK in A's standing (`mine = m + gain + TK`) and in what A has for its fee;
then R and u. A is liquidated below 9.4241 without its tokens, below 5.7592 with TK 35, below 7.2251 where the token's
price is 0.3 (TK 21).

| A's long at | Token | TK | A's standing / its lower level | End | R | Units to B (worth at p) | Back to A |
|---|---|---|---|---|---|---|---|
| 8.5 | 0.5 | 35 | 30 / 3.825 | stands (A's close would pay R in tokens) | 5 | 15 (7.5) | 85 |
| 6.0 | 0.5 | 35 | 5 / 2.700 | stands | 30 | 86 (43) | 14 |
| 5.7 | 0.5 | 35 | 2 / 2.565 | liquidated, fee 0.285 | 33.285 | 96 (48) | 4 |
| 7.1 | 0.3 | 21 | 2 / 3.195 | liquidated, fee 0.355 | 19.355 | 93 (27.9) | 7 |
| 5.0 (a gap) | 0.5 | 35 | -5 / 2.250 | liquidated, fee 0.25 | 40.25 | 100 (50) | 0 |

At 8.5 A's own loop adds 5 KAS before it closes: 15 tokens are 7.5 KAS of worth. B, paid 96 tokens at 5.7, is whole
while the token falls up to 30 % before B sells (48 x 0.7 = 33.6 against 33.285 owed).

**`outs`**: A's due, B's due, the fee (each 0.1 KAS or more, a smaller added to the other's, as built), the vault note
(VL): four entries, `KpfStmtApply`'s most (`KpfStmtApply.sil` 121). A close by an executor (`par/exit`): the two dues,
the vault note and F's entry, four. So **one token leg a position** in T1; a second needs a fifth entry (T3).

## 4. The 249 form (step T2)

### 4.1 Scripts

| Script (new) | From (bytes, m) | What it adds | Mine | Four times |
|---|---|---|---|---|
| `KpfBiDepositTokenBehind` | 171 `KpfBackedDepositToken` 1,466 | as T1's, of 249 bytes: the token's side in the position (its id 32 zero bytes), the other side's key its reserve owner's; no reserve spent; not both behind | 1,950 | 3,402 |
| `KpfBiStateTokenBehind` | `KpfBiStateLegsBehind` 2,183 | as T1's, with anyone's close of a side behind a called reserve (`KpfBiStateLegsBehind.sil` 17, 121, 186-189), and the note's root `pre`: the futures legs alone, which the built payers apply | 2,680 | 4,171 |
| `KpfBiAnswerCloseTokenBehind` | `KpfBiAnswerCloseLegsBehind` 2,961 | as T1's, with the end of 9.5 of `DESIGN-RESERVE-EITHER-SIDE.md` | 3,560 | 5,357 |
| **T2** | | three new; T1's price answer and payment serve both forms | **8,190** | **12,930** |

### 4.2 The end

p is the side in the position and holds the token, q the side behind its reserve Q. **p loses**: `c` from p's coins
into q's note as built (`asked` 0), then u units to q's key (Q's owner). **p wins**: Q pays `asked` as built; u is 0.
A liquidation of p (kind 3 by q's key) counts TK. `outs`: q's note (flag 0), p's due (flag 1), the vault note (flag 2),
and F's entry where an executor states it: four.

### 4.3 The reserve floor, the calls, the payee

- **Nothing of a reserve changes.** No token is in a reserve, its rows, its notes or its claims, and the note's root
  names the futures legs alone; F, the take's gate, the move rule, the call's level, `back` and the owner's withdrawal
  read coins and rows as built (`docs/DESIGN-RESERVE-SOUND.md` 4.1-4.4).
- **Why a reserve holds none.** A reserve of this form takes no statement, so no price: its withdrawal keeps what its
  units are worth at their limits, and its floor is paid at once at a leg's end (`docs/PRINCIPLES.md`, the gaps). A
  token there would need a price for the whole reserve, which the form refuses by design.
- **Under a call.** A token position facing a called reserve is closed by anyone, a stranger's token row at the
  committee's price (2.3); its note is the built one, so the call reaches its end.
- **The payee rule, one departure.** Coins a side behind receives go into its reserve; tokens to its owner's key,
  called or not. A gain of Q's in tokens then never reaches Q's claimants; rebuild D counts no gain of a reserve's own
  (`DESIGN-RESERVE-SOUND.md` 4.1), so nothing promised to them is taken. Told at the deposit (question 5).
- **The exposure rule.** A token deposit is no entry: no order, no unit in a row, no reserve spent or written. The side
  behind's leave is its owner's signature, its loop's by a policy the owner sets. The rule's guard for a reserve's
  other facing sides holds, because a token never changes what a reserve owes or holds.

## 5. With the rest

- **Marks** (`docs/DESIGN-MARK-LIVE.md`). A mark settles gains in coins only and never moves a token: the stater's
  floor counts none, the other side's line counts its own; a gain beyond the loser's coins is not banked, it waits for
  the end, where tokens pay it. The built mark (one leg) refuses a token position; on 183 kind 2 of a token position
  is a twin of `KpfBiAnswerWithdraw` and the state twin's kind 2 (about 2,600 / 3,800 bytes, e), in T3; on 249 the
  mark of several legs, not built, passes the token leg through.
- **The exit and its TP/SL ticket** (`par/exit`, `DESIGN-EXIT-ONE.md` 2.1-2.3). The ticket binds the
  side's time and birth and what its leg is (build L), and a deposit moves none of them: a ticket placed before the
  tokens lives on, and closes the position where it has that one futures leg and no other (review A24B-2, decision
  A24C-F6 of `docs/audit/REVIEW-A24C-reserves.md`). The executor's close of a token position is the token state script's (the note at its place,
  the trigger on the first row, a futures row; F last); another key's exit of a side below its line, TK counted, is
  WRONG on both forms. An executor that is neither side's key states the committee's token price (2.3).
- **The holding fee.** A token leg pays and earns no fee: it is margin, not a leg between the two. The fee owed beyond
  the coins is part of R. T1 and T2 refuse the fee flag, because the fee legs' price answers rebuild the fixed part;
  T3 teaches `KpfBiAnswerPriceToken` the 129-byte legs.
- **Hand-overs, offers, additions** on 183 take a token position unchanged (2.5): the side goes with its tokens. On
  249 the built hand-over and taking refuse it: the plain form (close, enter). Merges and nets refuse it everywhere.

## 6. Safety

**S1, a token pumped to drain the other side.** A deposits tokens worth V = 1,000 KAS at h 30 % and pushes their price
2x: counted and paid at the pushed price, B loses V (k (1 - h) - 1) = 400 KAS (1.5x: 50; 3x: 1,100), for a one-shot
push costing 243 KAS on a constant-product book of K = 2,000 KAS (c: K (k^1/4 - k^-1/4)^2). **With the cap at the
deposit's reading: nothing**, at any k. A pump before the deposit is the cap's reading's: it must hold through the
average and the day's median (a).

**S2, a token dumped to take it cheap.** B pushes the price down to liquidate A and take more units. One grid of a 2x
dump moves a ten-minute average 0.83 % (c); held through the window it costs about 3,612 KAS on K = 2,000 (sixty
re-pushes of 1.41x, half the gap taken back by others each grid: e), against what it can win, R (r - 1), at most TK:
140 KAS for a leg kept to a tenth of the book (c). **The depth rule** (the tool refuses a leg whose capped worth is
above D, and D at most a tenth of the book) makes both S1 and S2 unprofitable on these numbers.

**S3, the haircut against the move.** B bears the token's move from `t0` to its sale: about 70 s undisputed, 250 s
where a price waits `P_PRICE` (the latest an answer lands), and then its sale. h at least 1.5 % (the floor) and the
move at 99.9 % and the leg's slippage (c):

| Daily volatility | Leg a hundredth of the book: 250 s / 250 s and 30 min to sell | A tenth: 250 s / and 30 min |
|---|---|---|
| 5 % | 3.3 % / 4.8 % | 11.4 % / 12.9 % |
| 20 % | 5.8 % / 11.6 % | 13.9 % / 19.7 % |
| 50 % | 10.5 % / 23.7 % | 18.6 % / 31.8 % |
| 100 % | 17.8 % / 40.4 % | 25.9 % / 48.5 % |

A thin token sold over half an hour needs 20 % to 50 %. The jump between two grid times is covered by the maintenance,
as for coins (the gap row of 3.2). The volatility and depth of KOB's tokens are not measured: T0 measures them.

**S4, a token that cannot be sold at its stated price.** The price is the executable bid at D, so a thin book's price
is what D fetches; selling 1 %, 5 %, 10 %, 25 % of a constant-product book's KAS loses 0.99 %, 4.76 %, 9.09 %, 20 %
(c). Bids that vanish lower the price (A is liquidated sooner, B covered); where nothing sells the committee says 0,
and every unit goes to B where R is something.

**S5, a token whose program blocks the transfer.** Freeze, seize and blacklist are powers of some programs
(`vendor/kob/docs/user-guide.md` 104, 113): the end never waits on the token (2.4), so only the vault note's tokens
wait; no coin, no reserve, no call waits. The tool takes only programs whose registry lists none of those powers, of
the `kcc20` codec; the reference has none and needs only V among the inputs (`KCC20Ref.sil` 81-84), which the payment
spends. A bridged stable's signers cannot stop a transfer, but its backing can fail: that is its price, and its h.

**S6, dust and storage mass.** An output of v sompi weighs about 10^12 / v grams (c): 1 KAS 10,000; 0.2 KAS 50,000; 0.1
KAS 100,000. So the vault, its tokens' output and the vault note each hold 1 KAS (VL is 1 KAS, not a note's 0.2, for
that reason), 3 KAS locked a token leg and all of it back at the payment; the payment's two token outputs fit
KCC-20's three (`KCC20Ref.sil` 39, 125); u rounded up costs the owner one unit at most; a stray owned by V leaves with
whoever pays the vault note (171's V4); borrowing is off, so nobody adds to V's output.

**S7, a statement held by disputes on the token row.** Where the committee does not answer the token's market, any
key can dispute its price and lapse every statement with both bonds back. A price of 0 stated by either side's key
is right by construction (2.3), so each side still closes, the stater giving up its claim on the units. Under a call
a stranger's close where R is something waits for the committee; Q's owner can close it at 0. **Said, not closed**: a
token's side that owes beyond its coins and disputes every stranger's token price holds a called reserve's call open
while the members do not answer its market. One committee for the whole position keeps this to a committee that
answers futures and not the token.

**S8, the built scripts** (2.5). The tag and the leg's length keep every built script off a token position but four
harmless ones and `KpfBiCloseBoth`, which both keys must sign. The static test of custody (171's N27) is run again over
the live library with tags 36 and 37.

**S9, the bond.** A lie of the token's price moves at most TK at the cap in tokens. The bond counts it as E2 counts a
reserve's ask: a fifth of TK at the cap more. On P183-T, 2 KAS built and 7 more (c).

**S10, consent.** The other side signs every deposit (the token, the amount, the cap, h, the committee). Nobody's
token, cap or haircut is anyone else's choice.

## 7. Economics

- **For the token's side.** Margin from what it holds, without selling it: on P183-T the long is liquidated below 5.76
  instead of 9.42 (c). The price: a loss beyond its coins is paid at p\* (1 - h), 3.1 %, 11.1 %, 42.9 % more token
  worth than the shortfall at h 3 %, 10 %, 30 % (c). Its own loop adds coins first, the cheaper way.
- **For the other side.** It bears the token's move from `t0` to its sale and its slippage, and is paid h's part for
  it where it is paid in tokens. Nothing by role: its price for agreeing is its quote, or the holding fee both sign
  (principle 5). A liquidity the haircut does not cover is its loss, as a gap is.
- **Costs** (e, at the relay floor, 1.105 grams a byte: `ECONOMICS-AS-BUILT.md`): a deposit about 6.6 kB, 0.007 KAS;
  the end's apply one output more (+10,000 storage grams); the vault paid about 5.6 kB, 0.006 KAS, its payer keeping
  about 1 KAS (two outputs) or 2 (one), so anyone's loop pays it. 3 KAS locked a leg, returned.
- **The committee**: a market more a token, signatures kept, posts only on a dispute: 0.05 to 0.09 KAS an answered
  dispute with three members (`RESEARCH-COMMITTEE-ONCHAIN.md` 0, 3).
- **The library**: eight names more (124 to 132), 144 outputs, the genesis about 439,880 storage grams at 13 KAS a copy
  (415,265 m, and 8 x 3,077 c); the least copy 12.80 KAS (c): 13 KAS as now.
- **Worth it now?** On the thin books S3 sets, a token counts 50 % to 80 % of its worth, and only for staying: little
  for most users until a liquid token (a bridged stable, a deep KOB pair) has a committee market.

## 8. Tests

At the engine (`crates/kpf-protocol/tests/auditTK1_token.rs`, the reference KCC-20 running, as `auditT2_vault.rs`):

| What | Shown by |
|---|---|
| The deposit: V born, one output under it, the tokens owned by it, the leg last, the tag, VL; refused without either key, with borrowing on, a second output under V, another program (one byte), a cap of 0, h below 150 bp or at 10,000, a second token leg, a side behind (T2), the fee flag | `deposit_*` |
| Built scripts refuse a token position: the three states, five answers, merges, nets, 249 closes by both, hand-overs and offers, the mark's apply; `KpfStmtAnswerRow` and the built price answers cannot open the token row | `built_scripts_refuse` |
| The ends of 3.2 and 4.2: each row of 3.2's table, each line a sompi or a unit off refused; the cap clamping a pumped price; the gap | `ends_183`, `ends_249` |
| Price 0: right by construction in a close by either side's key, the units to the side that did not state it where R is something (by the other side u 0, by the token's side every unit), back to their owner where R is 0; by a stranger or in a liquidation judged by the citation, every unit to B where R is something; a stranger's 0 against a citation of more WRONG | `price_zero` |
| The vault note paid in one and two outputs, to another key or a unit off refused, its form written by no other script; a stray swept | `vault_paid` |
| Under a call (T2): a stranger closes a token position of the called reserve's side; the note applied by the built payer; the call ends | `called_reserve` |
| The exit (after `par/exit`): an executor's stop of a token position, F's entry fourth; a stop below the line WRONG | `exit_token` |
| Masses: the deposit, the end's apply, the payment (bytes, compute, storage, transient), each script's size and stack | `sizes_and_masses` |
| The model (`either.rs` and the 183 model): 4,000 random positions with a token leg, every coin and unit accounted, TK never letting a coin out | `token_model.rs` |

At the command line (`crates/kpf-cli/tests/auditTK1_cli.rs`): `position deposit-token`, `vault pay`, the refusals
(a program with powers, a leg above D, a close by both of a token position), the loop judging a token row, adding
coins before its own close, paying vault notes.

## 9. Build order, and whether to build now

**Recommended: wait.** Build none of it before run W3 has shown the 249 form on a node and `par/exit` has merged; then
T1 on the 183 form, a testnet run, then T2. Why:

1. Principle 7 and the founder's word: the skeleton (four combinations from one entrance) is not yet run where 249 is
   concerned; a feature on it now multiplies what W3 must cover.
2. Every token state and answer script copies one that `par/exit` rebuilds (16 scripts, `DESIGN-EXIT-ONE.md` 4.2):
   written now, they are written twice.
3. The price needs a token market of the committee, a KOB feed of the executable bid, which does not exist; the
   committee's posts and `P_PRICE` have not answered a dispute on a node either.
4. The vault ran at the engine only (`docs/ARCHITECTURE.md` 16.24, 16.26): a deposit carries the token's program of
   about 2.9 kB and weighs 124,873 storage grams (m); its relay is unseen.
5. On thin books a token counts 50 % to 80 % and only for staying (S3, 7): the first value is small.

**The order.** T0, now, no script: a feed that logs one KOB token's executable bid, its depth and its ten-minute
average for a week, so S3's table is measured. T1 (after W3 and `par/exit`): the 183 model, builders, five scripts,
commands, the loop's jobs, the engine tests, then a testnet run (a deposit, a close paid partly in tokens, a
liquidation, a vault paid by a stranger). T2: the 249 side in the position, three scripts, engine tests, a run. T3:
kind 2 with a token leg (marks and withdrawals; the token leg leaving before the end), the fee flag, a 249 hand-over,
two token legs (a fifth `outs` entry), an order that brings tokens at its match (the goal's "a spot purchase and a
futures sale in one transaction").

## 10. What waits for other branches

- `par/exit`: the state and answer scripts the token twins copy (the note at its place, the trigger, F's entry, the
  times (D) and (E)); written on its merged sources.
- `par/mark`'s later steps: the mark of several legs, through which a 249 token position is marked.
- The committee's posts and `P_PRICE` (merged, unrun on a node) answering a token market; members running a KOB feed.
- Run W3. And from KOB, read only: its books' depth, and its program registry's powers for the tool's allowlist.

## 11. Questions for the founder

1. **Build now, or after a run?** Recommended: after run W3 and `par/exit`'s merge; the 183 form first, run on
   testnet before the 249 form. Only the price log (T0) now.
2. **Tokens only as margin in a position, never in a reserve?** Recommended: yes. A reserve takes no price and pays
   its floors at once in coins; a token there would need both.
3. **Tokens keep a side from liquidation, but never let coins out?** Recommended: yes for now. The 171 family let
   coins out against tokens; that is the path a pumped token drains (S1). Revisit after a run.
4. **When the token's side loses more than its coins, the other side is paid in tokens at the price less the haircut,
   the rest back to the owner** (instead of selling the tokens to a stranger for KAS and carrying a debt, as the 171
   family did)? Recommended: yes. It needs no buyer, no debt, and works for a token nobody wants.
5. **Tokens owed to a participant whose side is behind a reserve go to that participant's key, not into its
   reserve?** Recommended: yes, told at the deposit. The reserve's claimants never counted on its gains.
6. **Which tokens first?** Recommended: programs of the `kcc20` codec with no power to freeze, seize or blacklist,
   priced by the position's own committee, one token leg a position, with a cap and a haircut both sign, and a leg no
   larger than a tenth of its book.
7. **How a token's price is read?** Recommended: the price at which a set depth sells into the bids, averaged over ten
   minutes; the depth and the window set from the week's log.

## 12. Not known

The stacks of `KpfBiAnswerCloseToken` and `KpfBiAnswerCloseTokenBehind` (their bases are the largest ends; past 230, a
companion that decides by the state the main script writes, IR11-4); the volatility and depth of KOB's tokens; whether
a node relays the deposit beside the token's program; whether members will run a KOB feed; the `kron` codec's vault;
whether `KpfStmtApply`'s four entries can grow for a second token leg without a twin.

## As built, T1 (10 December 2026)

Built from `main` at `2546ffe`, after run W3 on a node (`docs/LIVE-38.md`) and with `position exit` on main, as section
0's item 8 asked. Section 3 alone: nothing of the 249 step (T2) and nothing of a reserve. Run on testnet-10 since (`LIVE-39.md` to
`LIVE-41.md`; when this was written, no
node was used): the run section 9 orders after T1 is the next step.

### What was built

- **Five scripts**, pinned in a list of their own (`contracts/artifacts/token/`, `kpf_protocol::token_artifacts`), so
  that the built lists' manifests (`artifacts/bilateral/`, `artifacts/either/`, the default's) do not move: no built
  script changes (S8; `kpf-artifacts check` passes with them as they were). `KpfBiDepositToken`, `KpfBiStateToken`,
  `KpfBiAnswerCloseToken`, `KpfBiAnswerPriceToken` (compiled with `KpfPriceCite`'s address, as `KpfBiAnswerPrice`) and
  `KpfBiPayVaultNote`. Their page is `docs/spec/scripts/KpfBiDepositToken.md`, their layouts `docs/spec/forms.md`, "A
  position of both margins with a token leg".
- **The library of the live forms is 61** (`bilateral_lib_names`: the 56 and the five, after the 249 form's 28), 71
  outputs at its genesis; the least copy 7 KAS ((61 + 2 + 2 + 6) x 4 x 10^12 / 450,000 = 6.31). A library written
  before T1 is read (`lib_has_token` false: no position in it takes a token leg); a library written before 8 December
  2026 holds none of the five (`bilateral_lib_check` refuses one that holds both: its `KpfStmtState` writes notes of
  flag 2 that no token script holds).
- **The model** (`kpf_protocol::token`): `TokenLeg` (144 bytes), `TokenPosition` (the other legs as `Bilateral` has
  them, the token leg last), `VaultLive` (tag 37), `VaultNoteLive` (tag 36), the end's arithmetic (`core`, `ended`,
  `end_outs`, `end_right`), `KpfBiStateToken`'s refusal, the statements (`close`, `liq`, `end_by` with an exit's fee),
  the token row's and the token price's verdicts, and the objects a file keeps (`TokenObj`).
- **The builders** (`kpf_protocol::token_build`): the deposit, the statement, a close, a liquidation and an exit (through
  the side's exit note), the end's answer,
  each point's answer (`token_answer_point`: a futures price, the token price, the token row), the payment, an addition
  of coins (`KpfBiDeposit` on a token position), and the test hooks that show the built `KpfBiState` and
  `KpfBiCloseBoth` on a token position. The apply and the dispute are `bilateral_build`'s, unchanged: `KpfStmtApply`
  writes the vault note's entry of flag 2 under the registry's id as it writes any note.
- **The command line**: `position deposit-token` (both keys, `--tokens` a holding of KOB's reference KCC-20 program, any
  other refused; `--cap`, `--haircut`, `--depth`), `vault pay`, and a token object's file read by `position close` and
  `position liquidate` (`--token-price`, `--t0`), `position deposit`, `statement dispute` (`--point`), `statement
  answer` (`--price-note` for a cited price) and `statement apply`; `position close --both`, `withdraw`, `hand-over`,
  `merge`, `exit`, `leg net` and `offer place` of a token position are refused, said. `vault` is an object word.

### Decisions where the paper left a detail open

1. **The mark of the fixed part is a prefix**: `blake2b(push8(35) + terms + push(root))`, not 2.2's suffix. Since build
   L, `KpfBiState` opens the fixed part from a `form` of any length (`form[0..90] + 0x20 + form[90..]`): the suffix would
   open to a form of 131 bytes (the terms, the root, `i9(35)`), and the built statement would take a close of a token
   position paying coins alone, no vault note, the vault unpaid for good. With the prefix, byte 90 of the preimage is the
   terms' last push (`0x08`), never `0x20`: no form opens it (2.5's rule, "every built script that opens a position
   refuses it", kept). The same mark serves the 249 form.
2. **No step of a token position** (since built on 183: docs/DESIGN-H3-H4.md, 3, with the whole's refusal). T1 takes kinds 3 and 4 alone (2.1, 3.1), and a step is a liquidation that goes on
   (kind 3 with a cut), which needs the token leg kept in a position after: kind 2's territory, T3. So a token position
   is liquidated whole, and build STEP's whole's refusal does not hold in `KpfBiAnswerCloseToken` (where no step exists,
   a refusal would leave a side below its line unliquidated). `KpfBiStateToken` refuses an end that cuts.
3. **The units are shown, not divided.** 2.1's `u = R scale 10,000 / (p* (10,000 - h))` passes 64 bits in its product;
   `u` is shown and held to be the least whose count is R or more (`u - 1`'s below), or every unit: the count is the
   same `worth`-then-haircut as TK's, rounded down at each step, so one price and one haircut count and pay (2.1). Where
   TK covers R, `u` is within the amount.
4. **What the side has for its fee is its coins and TK** (3.2's gap row: fee 0.25 with nothing of its coins left). Its
   coins pay `fc = min(fee, coins)`; the rest of the fee is in R. The fee's entry pays `fc`.
5. **Price 0 at point 0** (2.3): a close at a token price of 0 stated by the token side's key, where it owes beyond its
   coins, stands without the close test (every unit goes: "the token's side giving its units"); stated by the other
   side's key, R is taken as nothing (u 0: it gives up its claim). The price answer takes a token price of 0 in a close
   by either side's key as right with no citation, and never wrong; any other 0 is judged by the citation (a futures
   price of 0 stays wrong).
6. **The token row's odd point** is `KpfBiAnswerPriceToken`'s, not a sixth script: its price 0 to the cap, its sums the
   row before's, both chains the row before's with the leg appended as it is. A token price above the cap is wrong
   there: the honest statement states the cap where the market is above it (S1's clamp).
7. **The price answer takes a moving part of 183 or 249 bytes** ("T1's price answer and payment serve both forms"); the
   249 form's token positions are not built, so that path is not run.
8. **The deposit's bounds**: scale 1 to 10^9 (the scripts' `SCALE_MAX`), cap 1 sompi to 10^14 (a million KAS a unit, as a
   fee leg's market), the amount's worth at the cap computed within 64 bits and at most `MARGIN_MAX` (so no sum an end
   counts passes 64 bits), one to five other legs, no fee flag, the vault and its tokens' output 1 KAS each, the position
   1 KAS more. The committee is the first leg's (both sign it).
9. **The bond** is `KpfBiState`'s and a fifth of TK at the cap (S9), held by `KpfBiStateToken` (P183-T: 2 + 7 KAS).
10. **A payment comes first.** `KpfStmtApply` refuses a first entry of flag 2, so an end with no payment of 0.1 KAS
    (a pot below 0.2 KAS) is wrong: coins are added first, which `KpfBiDeposit` takes on a token position.
11. **The exit's close** through the side's exit note is taken by `KpfBiStateToken` (kind 4 alone, the fee the last
    entry, the vault note the one before; a ticket's part is not, a token position not being parted) and answered by
    `KpfBiAnswerCloseToken` (an exit's fee out of the side's coin due, so a side that owes beyond its coins is not
    exited: it is liquidated). The builders make it (`token_exit`, `token_state_exit`) and the engine runs it; the
    command line's `position exit` refuses a token position in T1, and the loop states no exit of one.
12. **The tool's depth rule** (S2) is `--depth KAS`, asked of every deposit: the leg's worth at its cap above it is
    refused. The deposit reads no book; T0's log reads KOB's ("As built, T0").

### What the tests show

- `crates/kpf-protocol/tests/auditTK1_token.rs` (11 tests, at the engine, the reference KCC-20 running): the deposit and
  its refusals (either key missing, a cap of 0 or above a million KAS, a haircut of 149 bp or of the whole, another
  program by one byte of its template, a direction of no side, the vault's tokens with borrowing on, a second token
  leg; the honest forgery taken, so each refusal is of one thing); the built scripts on a token position (`KpfBiState`
  shown six forms, a statement it takes on the plain position refused on the token one; `KpfBiAnswerClose`,
  `KpfBiAnswerWithdraw` and `KpfBiAnswerPrice` either verdict; `KpfStmtAnswerRow` on the token row; `KpfBiDeposit` and
  `KpfBiCloseBoth` take it); every row of 3.2's table to the sompi and the unit, stated, answered RIGHT (the other
  verdict refused), applied and its vault note paid (15/85, 86/14, 96/4, 93/7, 100/0); the thresholds 5.76/5.75 and
  7.23/7.22; the units one more or less and B's due a sompi off answered WRONG; the three price points of a close and a
  pump clamped to the cap; a token price above the cap WRONG at its row; price 0 by each side's key and with nothing
  owed, and a liquidation's 0 WRONG against a citation; the vault note forged (another key, a unit more, another owner)
  and its payments forged (to C, a unit more or less) refused; no withdrawal and no step; 16,000 ends tried on 4,000
  random books, about 8,000 taken (every coin accounted, the least units, no coin to the token side beyond its margin
  and gain, some 1,500 beyond all the units: the other side's gap); an exit (A's stop at 9.6 fired at 9.5 by a
  stranger: the vault note before the fee, RIGHT, applied, the fee paid out of A's due, the ticket written again; at
  8.5, where A has no coin due, refused by the tool and a forged one WRONG); sizes, stacks and masses.
- `crates/kpf-cli/tests/token_cli.rs` (3 tests, from files): the deposit, a close at 8.5 (nothing owed) and at 7.5 (15
  units), its apply and the vault paid 15 to B and 85 to A; B's liquidation at 4.6 (34.23 KAS owed, 98 units) disputed
  and answered RIGHT; the refusals of the tool.
- The library's pins moved with the five (`either_engine.rs`: all 61, the genesis, the registry, 7 KAS a copy; the
  counts of `bilateral_*`, `auditT39_either` and the command line's tests; `two_forms_apart` holds the three scripts
  that take 183 bytes by type and the price answer's 183 or 249). The whole run, `cargo test --release --workspace
  --no-fail-fast`: 172 test binaries, 1,339 passed, 0 failed; `kpf-artifacts check` passes.
- Not shown at the engine: `KpfBiMerge`, `KpfBiNet` and the hand-over scripts on a token position (they rebuild the
  fixed part from the terms and the legs, which the mark keeps from opening; the tool refuses them), the static test of
  custody over the live library with tags 36 and 37 (S8), the 249 form, and `token_model.rs` as a file of its own (its
  ask is `random_books`).

### Sizes, against 3.1

| Script | Paper (mine / four times) | Built | Deepest stack (of 244) |
|---|---|---|---|
| `KpfBiDepositToken` | 1,850 / 3,002 | 1,656 | 120 |
| `KpfBiStateToken` | 2,380 / 3,724 | 3,103 | 158 |
| `KpfBiAnswerCloseToken` | 3,900 / 5,706 | 5,689 | 208 |
| `KpfBiAnswerPriceToken` | 2,500 / 4,891 | 2,045 | 106 |
| `KpfBiPayVaultNote` | 1,160 / 1,775 | 1,154 | 75 |
| **T1** | **11,790 / 19,098** | **13,647** | |

Above the paper's reading by 1,857 bytes, within its four times by 5,451: the state and the end's answer copy
`KpfBiState` and `KpfBiAnswerClose` as they stand after builds L and STEP (3,858 and 4,077 bytes, against the 1,932 and
3,298 the paper copied), the end's answer less the whole's refusal and with the units' two counts. The end's answer is
the deepest at 208 of 244, within the project's budget of 230.

Masses at the engine (P183-T): the deposit 6,681 bytes, compute 13,791, storage 125,080 grams (the paper's reading 6.6
kB and 124,873); a statement 5,229 bytes, storage 4,738; the apply 2,691 bytes, storage 45,016 (the vault note's output
among it); a point's answer with a citation about 8,600 bytes, the token row's 3,941; the payment 5,864 bytes, storage
82,852 (the paper's 5.6 kB).

## The merge of T1 with the review line (10 December 2026)

`main` at `4e9fbf1` (T1) merged into the review line at `15dbe4e` (S1 of the sort, `KpfBiOut`, with review IR21; the
loop's merge and net on by default; review IR22's corrections). This section holds over the ones above it where they
differ. Run on no node.

**Conflicts.** 22 files, each a count or a list both lines grew; no script conflicted and no compiled byte of either line
moved. The library's names (`bilateral_build.rs`: `lib_has_out` beside `lib_has_token`, both in `bilateral_lib_check`'s
all-or-none rule); the help and comments of `bilateral_cmds.rs` and `bsync.rs`, and `contracts/README.md`; the command
list of `lib.rs` (`position out` beside `position deposit-token` and `vault pay`); both crates' test targets in
`Cargo.toml`; the library's count in eight test files of `kpf-cli` and six of `kpf-protocol` (`two_forms_apart`: the
out's `mp` and `mq` beside the three token scripts that take 183 bytes); `either_engine`'s count and pins. Moved beside them, not
in conflict: the count in `sort_engine`, `sort_cli`, `merge_default_cli`, `auditIR22_cli` and `token_cli`; the help of
`library create`, which still said 56 scripts, 6 KAS and three copy transactions.

**The library.** 62 names: the ten shared, the nineteen of both margins in the position (`KpfBiOut` the 29th), the
twenty-eight of a reserve on either side, the five of token collateral last. 72 outputs at its genesis. The least copy:
(62 + 2 + 2 + 6) x 4 x 10^12 / 450,000 = 6.40 KAS, so 7 KAS a copy (6 with the out alone, 7 with T1 alone); the genesis
at it is 6,443 bytes and 405,695 grams of a block's 500,000. `library create` writes nine transactions, as on the review
line (the genesis, the registry, seven `library copy`: the exit's three, IR22-6's three applies, `KpfBiOut`); no token
script is copied, and `token_cli`'s library counts the nine. A library of 56, of 57 (the out), of 61 (T1 alone) and of
62 is read; four of the five is refused. Pins (`either_engine`, from the merged compile): the 183, 249 and default
manifests unchanged; the first 28 `5a99f5bd` unchanged; all 62 `3d429579` (`cd4086c3` of the 57, `8edb0937` of T1's
61); the genesis `822fd84b` (6,443 bytes, 258,159 grams at 11 KAS); the registry `76b8b19e`. `kpf-artifacts write` from
the merged sources rewrote every artifact byte for byte, and `kpf-artifacts check` passes. The rules of
`contracts/COMMENTS.md` hold over the five and `KpfBiOut` with no error and no warning: no comment changed.

**Where a token position meets the review line** (each a recommendation, taken):

1. **The sort's out.** `KpfBiOut` opens P and Q from one 111-byte leg with no mark of the fixed part, so a token position
   at either place, shown its plain twin's moving part or its own, is refused at the script, where the out of the twin,
   holding the same 1 KAS more, is taken. `position out` with a token position at `--long` or `--short` is refused, said.
2. **The merge and the net on by default.** The loop reads objects of both margins in the position alone: its merge, net,
   sort, exits and liquidation never take a token position. On chain a merge or a net by nobody's signature of one is
   refused at `KpfBiMerge` and `KpfBiNet` (T1 left this unshown at the engine). `position merge --with` a token position
   is refused, said (T1 read `--position` alone). New: the loop says each token position or end stated on one in its
   folder, each round, as an alarm, since nothing of it watches one: such a statement is disputed and answered by hand.
3. **The coin record of IR22-2.** The jobs fund from the funder's own coins; a token holding or a vault is none, and no
   job sends anything of a token position: nothing changed.
4. **`--prices`.** A token position is closed or liquidated at one `--price` beside `--token-price` (T1 refuses several
   markets); `--prices` of one is refused, said, not read as an unknown flag. To lift with the loop's token jobs (T3).

Tests: `sort_engine`'s `a_token_position_is_never_sorted_merged_or_netted` (items 1 and 2 at the engine) and
`token_cli`'s `a_token_position_and_the_sort_the_merge_and_prices` (the loop's default merge and its job `sort` take the
plain twin and leave the token position, saying so; the refusals of items 1, 2 and 4). Run as
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test sort_engine` and
`CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test token_cli`. Every test of the default build
(`--no-fail-fast`, `--test-threads=2`): kpf-protocol 99 targets, 908 tests (896 and T1's eleven and the one above);
kpf-cli 55 targets, 305 tests (301 and T1's three and the one above); all pass, each first run.

### The tokens a run takes (10 December 2026)

T1 read a holding's file and had no way to make one: no run on a node could begin. Two commands make holdings of the
program `TokenState` decodes, with the builders `token_build::token_create` and `token_send`:

- `token create --amount N [--to KEY]`: a token of KOB's reference KCC-20 program (`KCC20Ref`, 3 / 3 slots: KOB's
  `kob token create --program 3x3`, not KOB's default, the public-mint build, which T1 refuses), its whole supply one
  holding owned by `--to` (the funder's key by default), born at output 0 under a covenant id of the funder's first coin
  and that output, as KOB's genesis (`issue::build_genesis`), with KOB's payload of the birth (`KOBG`, the holding's
  state, which KOB's readers list) and no declaration of its name before it (KCC-23's preparation, which no script here
  reads). No input of the program is spent: nobody makes more. At the engine 472 bytes, storage 40,000 grams.
- `token send --tokens FILE --amount N --to KEY`: the program's `transfer`, the holding's owner its leader and signer
  (the funder, or `--key`), output 0 the units sent, output 1 the rest back to the owner, each holding 1 KAS (the rest
  what the holding held); 3,702 bytes, storage 80,000 grams. A holding a covenant id owns (a vault's) is refused.
- Each writes its holdings' files, which `position deposit-token --tokens`, `vault pay --tokens` and `token send
  --tokens` read. Not built: `token read --outpoint`. A holding's output is the hash of its script, so the node lists
  its outpoint and not its state; the transaction that made it would be read, and a node finds none by its id (a walk of
  the chain from a block before it). `node status --object FILE --update` fills in a written file's DAA.
- `crates/kpf-cli/tests/token_cli.rs` (5 tests): 150 units made whole to A (the id, the payload), 40 sent to B, A's 110
  and B's 40 each entering its side's margin, B's 40 sent whole back to A, the vault's tokens refused; and the
  refusals (no units, above KOB's bound, more than the holding, no owner's key, another program).

## As built, T0 (11 December 2026)

Run 39 (`docs/LIVE-39.md`) stated the token's price by hand (`--token-price`). It is read from a log now, and the
members can sign and answer a token's market. No script changes; nothing was sent to a node.

- **The log** (`tools/feed/kob_token.py`, named so that it does not hide Python's own `token` module): each reading asks
  KOB's book of the token (`GET /v1/books/{token}`, `vendor/kob/docs/api-reference.md` 3.6; testnet-10's API by
  default, `--api` for another, `--book FILE` for a book read from a file), sells D KAS (`--depth`) into its bids, best
  first, and writes the line `quote.py` writes (`tick`, `t`, `p`) with `bid`, `best`, `bids`, `depth` and `n`. With
  `--tick 100` it is the week section 9 asks for.
- **Decisions where 2.3 left a detail open.**
  1. *The executable bid* is D over the units D sells for, level by level (a level's KAS is its price, sompi a whole
     token, times its amount over its scale). Where the bids fetch less than D in all, the reading's bid is **0**: nothing
     sells at that depth (2.3's price 0; S4: bids that vanish lower the price). KOB lists a bid's amount as its buying
     power, an upper bound: the bid read is the most D could fetch, never less.
  2. *The price the market states* (`p`) is the average of the executable bids of the readings of the last W minutes
     (`--window`, 10 unless said; by the readings' ticks, W x 600 DAA, else by when they were read), this one among
     them, a 0 counted as 0. It is in KAS a `--scale` base units, the token leg's scale (1 unless said).
  3. *No book read, no line*: where KOB does not answer, nothing is written and the log keeps its age (as every feed).
- **`position close|liquidate --token-feed FILE`** of a token position: the token's price is that log's reading of
  exactly the statement's grid time (the last line of it where a feed wrote it twice), a price of 0 among the readings;
  refused where the log has none of that time (no other time's price is the token's at `t0`), and with `--token-price`
  beside it. It is stated at min(the reading, the cap): a price above the cap is wrong at its row (decision 6 of T1), so
  the honest statement states the cap. The market's time and price are `--t0` and `--price` as before, or now
  `--feed-log FILE` (its last grid time and its reading, as a plain close takes them), or `--next-grid LOG`, which waits
  for the token's log beside the market's, a reading of the same time (`next_grid::Tail::open_token`, where a 0 is a
  reading). A small price a feed writes as Python's float (`1e-05`) is read by its decimals. `--price` by hand is held
  to nothing on a token close, as T1 built it.
- **The members** (`member run --token-market HEX`): the market a member signs and answers is the token's (its name,
  `position deposit-token` prints it), under the committee of `--market`'s file (the position's committee is its first
  leg's: decision 8 of T1), its feed the token's log (`--price-file DIR/price.txt`). A member reads a disputed price's
  market from the statement's own transaction (`post::state_shown`): it now reads `KpfBiStateToken`'s `state` too, whose
  form shows the token leg after the root of the other legs (266 bytes; the root is that root with the token leg folded
  in), and `Shown::holds` takes the token's mark (`push8(35)` before the terms); the token row's price (point 2n + 2) is
  then of the token's market, as the legs a token statement and its dispute carry say (`tkb::legs_token`). So a member
  that kept a signature of the disputed time posts it as for any statement, and the loop writes the note from the posts.
- **Tests**: `crates/kpf-cli/tests/token_loop_cli.rs`, `the_token_is_stated_from_its_log` (the reading of the time, the
  same end as by hand, the cap, the refusals, `--feed-log`) and `a_member_signs_a_tokens_market`;
  `next_grid::tests::a_tokens_log_is_waited_for_beside_the_markets`; at the engine, `auditTK1_token.rs`,
  `a_member_reads_a_disputed_token_price` (the statement's own transaction read, its legs held, the token row's market
  the token's, the dispute's hint and legs, forged legs not held). The logger was run on a book from a file only.

## As built, the loop's token duties (11 December 2026)

`executor run --dir` (the participant's loop, `crates/kpf-cli/src/bwatch_token.rs`) reads the folder's token files and
token holdings beside the bilateral ones, and does on them what it does on any statement of the 183 form (section 8's
"the loop judging a token row, paying vault notes").

- **What it watches**: a token position of a watched key, a statement on one, that statement disputed, and a vault note
  that pays a watched key (its vault and the vault's tokens are read with it). A token position's markets are its
  futures legs' and the token's own, so a log of no market said never judges a token's price (review T35-4): the
  token's log is `--feed-log TOKEN-MARKET=FILE`, the market's 64 hex digits (`position deposit-token` prints them).
- **Judging** (job watch): the end exactly (`end_right`), each futures row exactly (`thin::row_judged_cut`), the token
  row exactly (`token_row_right`), each futures price as any; the token's price right with no citation where it is 0 in
  a close by either side's key (2.3), else at the committee's price of the token's market the loop holds (a note, the
  members' signed prices or posts: `token_price_verdict`), else at the token's log of the statement's time held to the
  cap. A higher token price favours the token's side: a key of that side is held to the most spread a citation carries
  and the margin above, the tolerance and the margin below; the other side's key the reverse; a key of neither, the
  spread both ways. A wrong point is disputed with the hint and the legs in its payload (the members read the token's
  market there), and an end or a row answered at once, chained on the dispute.
- **Disputes** (jobs watch and keep): an end, a row, the token row or a token price of 0 answered by its exact verdict,
  a price by the committee's price note the loop cites or writes (`KpfBiAnswerPriceToken` and `KpfPriceCite`), each
  only by the rule of any statement (WRONG where the statement is another's, RIGHT where the dispute is none of the
  loop's and the statement is its own or right whole); a point nobody answered lapsed in the round it may be (decision
  260 of docs/DESIGN-STAKE-CAP.md), a late dispute dismissed.
- **Apply and pay** (job keep): a token statement that stood is applied (never one judged wrong; another's at a time of
  the loop's own drawing), its vault note written; a vault note of a watched key is paid as soon as its vault and the
  vault's tokens are in the folder: the holding owned by the vault's id, of its token and amount, never the token
  side's change a deposit writes beside it (`docs/LIVE-39.md`, its third note). A missing one is an alarm naming the
  file to give.
- **The chain** (with a node): the five token scripts are walked (49 scripts), and what a transaction made of a token
  object is rebuilt from the arguments its copy showed and held to its outputs (`made_of`): a statement and an addition
  of a position, a dispute and the vault note of an apply, the statement again or the position of an answer, a lapse or
  a dismiss; a payment makes nothing under the registry's id. A deposit of tokens on a watched bilateral position makes
  the token position (`deposited_of`). Every token file of the folder is followed, a vault and its note among them.
- **Decisions.** The default `--bond-max` counts a token position's bond (a fifth of what the token counts at its cap
  among it). A shield, a late statement and the loop's liquidation: "As built, the shield, the void and the liquidation
  of a token position".
- **Not built**: a coin added before the token side's own close (7: the loop states no close of its own); an exit of a
  token position (as T1); the registry's folder (`registry sync`, the loop's `--sync-dir`) and the Indexer keep no token
  object: a token position is learnt from the folder's own files or from a deposit on a bilateral position the loop
  watches.
- **Tests**: `crates/kpf-cli/tests/token_loop_cli.rs`, `the_loop_disputes_a_token_price` (B states A's token at 0.1
  while its log says 0.5: the point 4 disputed, the hint naming the token's market; without its log, nothing disputed
  and why said; an unlabelled log refused), `the_loop_disputes_and_answers_a_wrong_end` (an end a KAS off: disputed and
  answered WRONG, chained; the right end left), `the_loop_applies_and_pays_the_vault_note` (applied after its period,
  15 units to B and 85 back to A; without the vault, said), `the_loop_answers_and_lapses_disputes_of_a_token_statement`
  (an end disputed answered RIGHT, a token price disputed said unanswered without the committee's price, a lapse after
  the period); `bwatch::token::tests::token_objects_are_rebuilt_from_their_spenders` (each spender rebuilt, no node). Not
  run on a node.

## As built, a disputed token price read from the posts (11 December 2026)

Run W3 on testnet-10: side B's loop judged A's close of a token position (kind 4) wrong at the price of its futures leg
(point 2) and disputed it, and the four members posted their signed price of that market and time (46.8609 KAS of DAA
646,363,400). The loop wrote no note and never answered; each round it said that no committee's price note proves the
price, and the dispute lapsed.

- **Cause**: the loop reads the members' posts (`bwatch::posts_pass`) only of the disputed prices it lists, and it
  listed those of the bilateral forms alone. A disputed token statement was never listed: no post was read for it, no
  note written, and the answer (`price_answer`, `cited_for`) found none.
- **Corrected**: each price point of a disputed token statement within its period is listed beside them
  (`bwatch_token::disputed_prices`): a futures leg's (point 2i, the leg i) and the token's own (point 2n + 2, the
  token's market under the position's committee, which the members sign with `member run --token-market`: "As built,
  T0"), each with its stated price, its favour and the tolerance, so that a note of the folder that proves it either
  way stops the reading, as for any price. The note is written from the window of the posts that proves the loop's
  verdict, cited once it is in a block, and the price answered by `KpfBiAnswerPriceToken` by the rule of any
  statement: WRONG where the statement is another's, the token position again and half the stater's bond to the
  funder.
- **What the loop is given**: the posts are read only on an epoch table of the statement's time: `--epoch-table FILE`,
  or a table the loop learns following the committee on chain from `--committee FILE` (or from its record in the
  folder) through the rolls after it. The roll that wrote a committee's file is not read: a loop given only the
  committee's file whose output still stands finds no table, and says to give that roll's table (`--epoch-table
  FILE`); where the members have rolled the committee since the file, the loop follows it to the newest roll and takes
  its tables. A loop given neither says so, in place of the note it lacks.
- **Tests**: `crates/kpf-cli/tests/auditIR13_posts_cli.rs`,
  `w3_a_token_statements_disputed_futures_price_is_answered_from_the_posts` (A's close at 11 KAS where the members sign
  10, the point 2 disputed by B: B's loop reads the three posts, writes the note and answers WRONG, the token
  position's file written again and half the bond paid to the funder; loops given no table say what to give) and
  `w3_a_token_statements_disputed_token_price_is_answered_from_the_posts` (A's token at its cap of 0.5 KAS where the
  members sign the token's market at 0.3, the point 4: answered WRONG from the posts). Both failed before the
  correction, the first with the run's alarm. Not run on a node.

## As built, a statement and its dispute read in one round (11 December 2026)

Run W3 on testnet-10, side B's loop: A's token statement landed, the loop judged it wrong and disputed it. In the next
round a reorganization took the statement's block out (its act undone: the statement's file to `undone/`, the token
position back from `spent/`), and the new chain accepted the statement and the dispute again. The loop read the
statement again, judged it wrong again and tried a second dispute (not sent, then refused as late); it answered its
first dispute correctly; and every round after it alarmed that the statement was spent and its spender not read, and
was not finished, the pause doubling.

- **Cause**: a round applies a spender only to an object of the folder that was gone when the round began. The round
  of the reorganization walked the statement and the dispute together (both copies stood where none had stood); the
  token position, gone at the round's start, was followed to the statement and its file written again, but the
  dispute, read in the same walk, spent an object that was not in the folder at the round's start, and was passed
  over. The round then applied everything it read: the cursor at the newest block, the place at the copies that stand,
  the dispute's copy among them. No later walk goes back past them, so the statement's file stood with its output
  spent, and its spender was never read.
- **Corrected**: what a spender read in a round made, where another transaction the round read spends it (walked
  from the chain, or waiting at the node), is followed to that one in the same round, to the end of the chain of spends
  (`bwatch::read_chain`, `Spent`), for the token forms and the bilateral ones alike: the statement goes to `spent/`, the
  dispute's object is written with its landing, and what was done is kept under the block that accepted it, so that a
  later reorganization undoes it as any other. The statement does not stand when that round's duties run, so no second
  dispute is tried. Where the reorganization drops the loop's dispute alone (the statement accepted again, the dispute in no
  block and not waiting), the dispute's inputs stand again and it is sent again as it is, then read when it lands.
- **A folder stuck before the correction** is not mended by it: its cursor stands past the dispute. Move the
  statement's file (the one the alarm names, spent by the loop's dispute) to `spent/` by hand.
- **Tests**: `crates/kpf-cli/tests/listen_cli.rs`, on the test's node of a chain, which now refuses a transaction whose
  input another spent (`Mini::strict`): `a_reorganization_that_accepts_a_token_lie_and_the_loops_dispute_again_reads_both_in_one_round`
  (B's liquidation of A stating A's tokens at 0.1 KAS where their log reads 0.5, landed at 31,010 and disputed by A's
  loop in that round; at 31,011 both blocks set aside and both accepted again in one block: one dispute only, the
  statement in `spent/` at the new landing and none standing, its first reading in `undone/`, the dispute's object at
  the new landing, and no round after finds a watched object spent and unread),
  `a_reorganization_that_accepts_the_lie_and_the_loops_dispute_again_reads_both_in_one_round` (the same of a
  statement on a position of the 183 form), `a_reorganization_of_the_lie_and_the_loops_dispute_read_reads_both_again_in_one_round`
  (the two blocks set aside at 31,060, after the dispute was read: both acts undone, both read again in one round) and
  `a_reorganization_that_drops_the_loops_dispute_alone_sends_it_again`. The first three failed before the correction,
  the first with the run's alarm. Not run on a node.

## As built, the shield, the void and the liquidation of a token position (11 December 2026)

The three duties "As built, the loop's token duties" left out, built as the loop does them on a position of the 183 form
(`crates/kpf-cli/src/bwatch_token.rs`). No script changes; nothing was sent to a node.

- **A shield countered** (Z7, `bwatch_token::shield`, as `bwatch::shield`). A point judged exactly (the end, a futures
  row, the token row, a token price of 0 in a close by a side's key) that is right, of the other side's token statement
  wrong at another point, disputed by its stater or by any other key: the loop answers it RIGHT at once and disputes the
  first wrong point after it, chained on the statement that stands again (the hint and the legs in the dispute's
  payload where that point is a price), kept as any dispute of its own. Unanswered, its stater could answer it RIGHT
  at the period's end, after the last time to dispute, and the lie would stand.
- **A late token statement voided.** `KpfStmtVoid` takes a token statement as any statement of kinds 3 and 4: it is
  shown the token position the statement binds, the push of its marked fixed part and its 183 bytes (216, the length it
  reads a position of both margins by), whose hash is the statement's position (`TokenPosition::shown`). Late before its
  stater may state again: 0.1 KAS to whoever ends it, a quarter of the rest of the stake into the other side's margin,
  the rest of the bond back to the stater; later, half the stake to whoever ends it and half burned. The token position
  again, its token leg kept (`TokenPosition::voided`, `token_build::token_void`, which refuses a void whose output is
  not that position). The loop (job keep) voids a token statement on a watched position that landed beyond its max
  delay, at the node's estimate where another key stated it, sent again each round and said after three; `statement
  void --statement FILE` does it at the command line. What the chain shows of a void is rebuilt (`made_of`). A statement
  standing again after an answer is not voided (as on the 183 form).
- **The loop's liquidation** (job liquidate, `bwatch_token::liquidations`). The participant's own loop liquidates the
  other side of a watched token position of one market, on 183 by a step where one can be stated (docs/DESIGN-H3-H4.md), at the
  newest grid reading of the market's log, the token counted at its log's reading (`--feed-log TOKEN-MARKET=FILE`) of
  that same grid time, held to the cap: worth x (1 - h) in the side's standing. It is sent through `position liquidate`
  (`--price` and `--token-price` of those readings, `--t0` their time), not waited for, as the bilateral loop sends its
  own; where the loop watches a token position, the grid's next time wakes it; a dispute nobody answered on the position
  lapses at once where the liquidation is due (items 6 and 14).
- **Decisions.**
  1. *The token's reading is moved against the liquidator* by the most spread a citation carries, as the market's is
     (E5, `shade_up` in the stater's favour as `token_price_verdict` judges it): 12 basis points at a tolerance of 50,
     raised where the token is the liquidated side's, held to the cap, so that the statement stays right against a
     committee's price a little away from the loop's log.
  2. *The token's log is asked only where the side is below its line with its token counted at 0* (standing so, it
     stands at any price of the token). With no reading of the grid time nothing is sent: where the log has not passed
     that time, it is said and looked at again 20 DAA later, within the max delay; where it has passed it, or where the
     token's market has no log, an alarm.
  3. *A shield past the last time to dispute*: the right point is not answered (an alarm): the wrong point could no
     longer be disputed, and unanswered it lapses unless its stater answers it. The bilateral loop answers it all the
     same.
  4. *The void of the loop's own late statement* is sent at the relay floor (a late statement takes no dispute), and of
     another's at the node's estimate, its stater neither the loop's key nor its funder (the 249 form's rule).
- **Not built**: a right price of a wrong token statement disputed (Z7's price half) is not answered, and lapses, as on
  the 183 form; a token position of several markets is not liquidated by the loop (its command takes one price); a
  coin added before the token side's own close; an exit of a token position; the 249 form.
- **Tests**: `crates/kpf-cli/tests/token_loop_cli.rs`,
  `the_loop_counters_a_shield_of_a_wrong_token_statement` (B states A's tokens at 0.1 KAS where their log reads 0.5 and
  disputes its own end: A's loop answers the end RIGHT, the statement standing again, and disputes the point 4 on it,
  the dispute spending the answer's output), `a_late_token_statement_is_voided` (B's close landed 150 DAA after its
  time: the loop's void and `statement void` write the token position again, its token leg kept and A's margin raised by
  a quarter of the stake less 0.1 KAS; one in time is voided by neither) and `the_loop_liquidates_a_token_position` (B's
  loop at the market's 5 KAS: A stands with its 100 tokens at 0.5 KAS, is liquidated whole with them at 0.1, stated at
  5.006 and 0.10012 KAS, every unit to B; nothing sent with no log of the token's market, an alarm, or with no reading
  of that grid time, said; at 9 KAS, where A stands with its tokens counting nothing, no alarm). The three failed before the change: the shield said and left to lapse, the late statement
  an alarm and its void refused at the command line, no liquidation.
  `bwatch::token::tests::token_objects_are_rebuilt_from_their_spenders` runs a void in the engine and reads it back; a
  void of a statement in time is refused. `cargo test --release -p kpf-cli --no-fail-fast`: 54 test binaries, 314
  passed, 0 failed; `-p kpf-protocol`: 98, 894 passed, 0 failed. Not run on a node.

## As built, T2 (11 December 2026)

Built from `main` at `ca2abee`, after T1 ran on testnet-10 (`docs/LIVE-39.md`), as section 9's order asks: section 4,
the 249 form. Run on testnet-10 since (`LIVE-40.md`).

### What was built

- **Three scripts**, pinned in `contracts/artifacts/token/` beside T1's five (`token_artifacts::TOKEN_BEHIND`), so that
  no built script's bytes move (`kpf-artifacts check` passes): `KpfBiDepositTokenBehind`, `KpfBiStateTokenBehind` and
  `KpfBiAnswerCloseTokenBehind`. T1's `KpfBiAnswerPriceToken` (a moving part of 183 or 249 bytes, as T1's decision 7
  prepared) and `KpfBiPayVaultNote` serve both forms unchanged. Their page is `docs/spec/scripts/KpfBiDepositToken.md`,
  "The 249 form"; their layout `docs/spec/forms.md`, "A position of one side behind its reserve with a token leg".
- **The library of the live forms is 64** (`bilateral_lib_names`: the 61 and the three), 74 outputs at its genesis; the
  least copy 7 KAS ((64 + 2 + 2 + 6) x 4 x 10^12 / 450,000 = 6.58). A library of the 61 written before T2 is read
  (`lib_has_token_behind` false: no position of 249 bytes in it takes a token leg); one with some of the three and not
  all, or the three without T1's five, is refused (`bilateral_lib_check`).
- **The model** (`kpf_protocol::token`): `TokenPosition` carries the reserve behind each side (`sids`: none on the 183
  form, `NO_SIDS`); `TokenPosition::of_behind`, `deposited_behind`, the end's arithmetic (`core_behind`, its note in
  `TokenEnd::note`), `end_outs` and `end_right` of the form, `KpfBiStateTokenBehind`'s refusal (`state_refusal_behind`),
  the statements (`statement_behind`, `end_by_shown`, `closed_by_anyone`, `end_shows`, `note_of`), the bond
  (`bond_of_end`), the void (`voided`, as `Either::voided`), and a file's bytes (the count of the other legs with its
  high bit set marks the 249 form; T1's files read as before).
- **The builders** (`kpf_protocol::token_build`): `token_deposit_behind`, `token_state_behind` (a reserve shown at
  places 1 and 2, written again as it was), `token_end_shown`, `token_close_by_anyone`; `token_state`, `token_close`,
  `token_liquidate`, `token_answer_close` (`close_answer_of`), `token_add` (`KpfBiDepositBehind`, `add_of`) and
  `token_void` take either form. The apply is `bilateral_build::bilateral_apply`, unchanged: `KpfStmtApply` writes the
  note of the side behind at the statement's place (flag 0) and the vault note under the registry's id (flag 2).
- **The command line**: `position deposit-token` takes a position of one side behind its reserve (the token the margin
  of the side in the position; `--side`, where given, that side; both keys; told that units owed to the side behind go
  to its owner's key); `position close` and `position liquidate` of such a token position, with `--reserve FILE` for
  anyone's close of the side behind its called reserve (the funder the stater) or for a side's own end that must show
  the reserve (looked for beside the position's file where not given: IR5-3); `statement answer` of its end by
  `KpfBiAnswerCloseTokenBehind`; `statement apply` writes beside the vault note the note of the side behind as a file of
  that form, which `reserve apply-note` applies; `position deposit` by `KpfBiDepositBehind`; `statement void` and
  `statement dispute` as T1's. The help says so.
- **The loop** (`bwatch_token.rs`): a token position of the 249 form is judged, disputed (its hint and legs for the
  members), answered (the end by its twin, a price from the members' posts or a note), lapsed, applied (the vault note
  and the note of the side behind written; the reserve's owner's loop applies the latter as any note of its reserve),
  voided, shielded and liquidated (by the side behind's loop: the side in the position, whole, its token counted at its
  log's reading of the grid time) as on the 183 form. What the chain shows is rebuilt (`made_of`: its deposit, its
  statement with a reserve shown, its addition, its apply with `made_beside` the note), and the either loop follows a
  reserve a token statement showed, written again as it was. The three scripts are walked as T1's five, the statement
  among the first, their copies listed only where the folder holds an object of the 249 form (`WALKED_249_TOKEN`):
  fifty-two addresses there, two calls of `getUtxosByAddresses` a round instead of one; a folder of the 183 form alone
  asks what it asked (`listen_cli`'s counts held). `--next-grid` reads the copies of `KpfBiStateTokenBehind` ahead. The default `--bond-max` counts a
  token position of the 249 form as `bonds_of` counts that form (an end asking all its reserve behind holds) and a fifth
  of TK at the cap. The members read a disputed price of such a statement from its own transaction
  (`post::STATE_SCRIPTS` holds `KpfBiStateTokenBehind`).

### Decisions where the paper left a detail open

1. **The deposit opens the fixed part of one leg or of several**: `blake2b(terms + push(root))`, or with `push8(34)`
   after it where the count says two legs or more. The token position's fixed part is T1's prefix mark either way, one
   mark for both forms (T1's decision 1 said so). The fee flag is refused; the mark of several markets is taken, as T1's.
2. **One side behind, and the token's side is the side in the position**, held by the deposit (the token side's
   reserve id 32 zero bytes, the other's not), by the statement (`ns` is the other side, behind) and by the end's answer
   (a position otherwise is answered wrong). Both behind is refused by the deposit, the model and the tool (2.1).
3. **The end (4.2) is `KpfBiAnswerCloseLegsBehind`'s with TK**: `p`'s standing is `m_p + gain_p + TK`, its whole gain
   (RE-2), not held to a pot as on the 183 form, since `q`'s reserve pays a gain. `p` is liquidated by `q`'s key below
   its maintenance less the tolerance; it closes by its own key at any time, for the fee below its maintenance and the
   tolerance more (the 249 form's rule, not T1's close test: no other side in the position to liquidate it instead);
   `q` closes whoever states it (its key, or anyone's where its reserve is called), for nothing, and is never
   liquidated. The fee is the liquidation rate of the greater notional, `p`'s coins and TK at the most; its coins pay
   `fc = min(fee, avail)`, `avail` `p`'s margin less its loss, not below nothing (T1's decision 4 on this form). `q`'s
   note holds `L + c`, `c = min(loss, m_p) + fc`, and asks `max(gain_p, 0)`; `p`'s due `m_p - c` goes to its key, into
   the note where below 0.1 KAS. R = `max(loss - m_p, 0) + fee - fc` is paid in units to `q`'s key as on the 183 form;
   a token price of 0 in a close by `q`'s key asks none, by `p`'s key gives every unit owed (TK counted at 0). No
   whole's refusal: a token position is liquidated whole (T1's decision 2).
4. **The note's root is the chain of the futures legs alone** (`form[90..122]`), so the built payers apply it as they
   are: `KpfResApplyLeftBilateral` of one futures leg, `KpfResApplyLeftManyBilateral` of several. Its payee is 32 zero
   bytes (`p` is in the position), its key `p`'s.
5. **The outputs** are two or three: `q`'s note first (flag 0, which `KpfStmtApply` writes at the statement's place),
   `p`'s due (flag 1) where it is 0.1 KAS or more, the vault note last (flag 2). The note being first, an end with no
   payment needs no coins added first (T1's decision 10 is the 183 form's).
6. **No exit of a token position on the 249 form.** `KpfBiStateTokenBehind` takes no exit note (`who` names the
   position, or the position and a reserve shown); the model and the tool refuse an exit. A ticket of a side of a
   position that then took a token leg does not fire: it binds the fixed part before. (T3, with marks and parts.)
7. **Anyone's close of the side behind a called reserve** (4.3): the reserve shown at places 1 and 2, under the
   position's id, its id the side's, of a bilateral registry, called, written again as it was; the close writes no
   time. A stranger's close of the side in the position, or a stranger's liquidation, is refused. Its token row is
   judged for a stater of neither side, the citation's spread both ways, as any price.
8. **IR5-3 on this form**: a side's own end whose note asks the other side's reserve more than the position holds and
   more than its bond counts without it shows that reserve, its bond counting the ask no further than the reserve
   holds; the script refuses it unshown (`rh >= 0 || st == 1 || ak <= held`, as `KpfBiStateLegsBehind`).
9. **The bond** is `KpfBiStateLegsBehind`'s (twice the greatest of the lesser margin, the counter margin asked of the
   stater and what the note asks of a reserve not the stater's, at the bond rate) and a fifth of TK at the cap (S9).
10. **The payee rule's departure** (4.3, question 5's recommendation): units owed to `q` go to `q`'s key, its reserve's
    owner, as the vault note's `to`; coins go into the reserve by the note. The tool says so at the deposit.
11. **A late statement's void**: `KpfStmtVoid` reads the stake of a statement on the 249 form from the 282 bytes shown,
    the position's own bond, as of any statement of that form; the fifth of TK at the cap is not in it and goes back to
    the stater with the rest of the bond. Said, not changed: no built script changes (found by the command line's test).

### What the tests show

- `crates/kpf-protocol/tests/auditTK2_token.rs` (11 tests, at the engine, the reference KCC-20 running, positions entered
  by a reserve opened, two orders placed and matched with the take): the deposit (V born, the tokens owned by it, the
  leg last, the mark, VL, no reserve spent; refused without either key, with the token of the side behind, on a
  position of both sides behind, with a reserve spent beside (the deposit's input refused), with a second token leg; the
  honest forgery taken); the built scripts on a token position of the 249 form (`KpfBiStateBehind` and
  `KpfBiStateLegsBehind` shown five forms, `KpfBiAnswerCloseLegsBehind` either verdict, `KpfBiCloseBothBehind` and
  `KpfBiHandOverBehind` refused; `KpfBiDepositBehind` takes it, a side behind's addition refused); the rows of 4.2 on
  P249-T (A's close at 8.5, 6.0 and 9.5, B's liquidation at 5.7, at 7.1 with the token at 0.3 and the gap at 5.0, B's
  close at 8.5, A's and B's closes where A wins at 11): each stated, answered RIGHT (the other verdict refused),
  applied, its note applied by the built payer (the row empty, A's coins in, A's gain to its key), the vault note paid,
  to the sompi and the unit (15/85, 86/14, 96/4, 93/7, 100/0, 0/100); the thresholds 5.76/5.75, 7.23/7.22 and without
  the token 9.43/9.42; B never liquidated; the units one more or less, the note's coins, A's due and the note's ask a
  sompi off answered WRONG; the futures row by `KpfStmtAnswerRow`, the futures and token prices and the token row by
  `KpfBiAnswerPriceToken` of 249 bytes, a pump clamped, a member's reading of the statement; price 0 by A's key (every
  unit), by B's (none), with nothing owed (all back), a liquidation's 0 WRONG against a citation; under a call, a
  stranger's close of B's side (refused with the reserve uncalled), RIGHT, applied, the note applied to the called
  reserve (A's win: its leg's floor of 5 KAS at once, the rest a claim paid its share and the call ended; A's loss: A's
  coins in, 15 units to B's key); A's win at 14 shown B's reserve (refused unshown, the bond counting 30 KAS of its 40);
  no mark, step, liquidation of B or stranger's close of A, no exit; a late close voided; 4,000 random books of the
  model (every coin and unit accounted, some ends beyond all the units); sizes, stacks and masses.
- `crates/kpf-cli/tests/token249_cli.rs` (5 tests, from files): the deposit on a position entered at the command line,
  A's close at 7.5 (21 KAS into B's note, 15 units), its apply writing both notes, B's note applied by `reserve
  apply-note`, the vault paid 15 to B and 85 to A; B's liquidation at 4.6 (98 units) answered RIGHT; A's win at 13
  refused without B's reserve and shown with it, the reserve written again; the refusals (the side behind's token, a
  close by both, a liquidation of the side behind, a stranger's close of an uncalled reserve, a stranger's
  liquidation); the loop (a lie of the token's price disputed at point 4, A's own close applied with its two notes, B's
  loop liquidating A whole and A's loop not liquidating B); a late close voided by the loop and by `statement void`.
- `bwatch::token::tests::token_objects_of_the_249_form_are_rebuilt_from_their_spenders` (no node): the deposit, a close,
  a win showing the reserve (the statement alone a token object; the reserve followed by the bilateral reading), the
  apply and the note beside it, an addition.
- The library's pins moved with the three (`either_engine.rs`: all 64, the genesis, the registry, 7 KAS a copy, a
  library of 61 read and of 63 or of the three without the five refused; the counts of `bilateral_*`,
  `auditT39_either` and the command line's tests). `cargo test --release -p kpf-protocol --no-fail-fast`: 99 test
  binaries, 905 passed, 0 failed; `-p kpf-cli`: 55, 320 passed, 0 failed. Not run on a node.
- Not shown on the 249 form at the command line: a price answered by the loop from the members' posts, and a shield
  countered (their code is T1's, which reads the form: `disputed_prices`, `price_answer`, `shield`); a stranger's close
  of a called reserve's side sent by the command line (shown at the engine: the tool makes no called reserve from
  files).

### Sizes, against 4.1

| Script | Paper (mine / four times) | Built | Deepest stack (of 244) |
|---|---|---|---|
| `KpfBiDepositTokenBehind` | 1,950 / 3,402 | 1,753 | 122 |
| `KpfBiStateTokenBehind` | 2,680 / 4,171 | 2,519 | 166 |
| `KpfBiAnswerCloseTokenBehind` | 3,560 / 5,357 | 5,351 | 200 |
| **T2** | **8,190 / 12,930** | **9,623** | |

Above the paper's reading by 1,433 bytes, within its four times by 3,307: the end's answer carries T1's units and its
own end of 9.5 whole. Its stack is the deepest at 200 of 244, within the project's budget of 230. Masses at the engine
(P249-T, B's liquidation at 5.7): the deposit 6,844 bytes, compute 14,054, storage 126,502 grams; the statement 4,918
bytes, storage 5,405; the apply 2,726 bytes, storage 48,291 (the note and the vault note among it); the note applied to
B's reserve 6,773 bytes, storage 3,407; the payment 5,864 bytes, storage 82,852.

### Not built

- An exit of a token position of the 249 form (decision 6); its marks, parts, steps, merges, nets and hand-overs (T3),
  as on the 183 form. A second token leg.
- The loop's closes of a called reserve's positions (`bwatch_either::close_side`) read no token file: a token position
  facing a called reserve is closed at the command line (`position close --reserve FILE`, anyone's close of the side
  behind, or a side's own close), not by a loop on its own.
- The registry's folder (`registry sync`) and the Indexer keep no token object (as T1).
- A token position of several markets is not stated at the command line or liquidated by the loop (one `--price`), as
  T1's.
- Run on testnet-10 since (`LIVE-40.md`). Not run when this was written: the run of section 9's order (a deposit on a position of a side behind, a close paid partly in
  tokens with the note applied to the reserve, a liquidation by the side behind's loop, a vault paid by a stranger).

## T3 design (12 December 2026)

Section 9 names T3: kind 2 with a token leg (marks and withdrawals; the token leg leaving before the end), the fee flag,
a 249 hand-over, two token legs (a fifth `outs` entry), an order that brings tokens at its match. Sections 3.2, 5 and 12
say what each owes. This section designs the five on paper, sizes estimated as sections 3 and 4 do (my reading; the
copied part and four times the new part), and orders the build. Run 40 (`docs/LIVE-40.md`) ran T2 on a node.

### T3.1 Kind 2 on the 183 form: withdrawals, marks, parts, the token leg leaving

On the 183 form kind 2 is the withdrawal of the whole, which is the mark (`DESIGN-MARK-LIVE.md` 0.2): every leg entered
again at its row's price, the gain moved to A's margin, the side's amount out. On a token position:

1. **Two new scripts, no built script changes.** `KpfBiStateTokenWithdraw` states kind 2 of a token position;
   `KpfBiAnswerWithdrawToken` answers its point 0. `KpfBiStateToken` stays kinds 3 and 4 (its bytes do not move). The
   futures rows are `KpfStmtAnswerRow`'s, the prices and the token row `KpfBiAnswerPriceToken`'s (it takes kind 2 as
   built); the apply is `KpfStmtApply`'s (a flag-0 position, the payments, a flag-2 vault note: four entries at the
   most).
2. **The trace** is an end's: a row a leg, the token row last (its price the token's, its sums the row before's, both
   chains the row before's with the leg as it is). The position after takes the last row's second chain as its root
   (the token leg kept, as it was) and keeps the mark: `blake2b(push8(35) + terms + push(row n's h))`.
3. **The token counts for staying, never for leaving** (2.1). The stater's floor counts no token: `due - amount >=
   max((mmr + g) x the notional that stays, the counter margin asked of it)`, at most its due. TK counts in both lines
   where the side is the token's: the other side is not left below its line (`pot - due + TK`), and the stater is not
   below its own (`due + TK`, review IR16-1's test). So a side that faces a token side standing only on its tokens can
   take its gain out (without TK it could neither withdraw nor liquidate), and a token side standing only on its tokens
   can cut a leg with nothing out, never take a coin.
4. **A part** cuts a futures leg alone (`k` below the token row), as `KpfBiState` cuts one (P1). No step (kind 3 with a
   cut) as T3 was designed; since built: docs/DESIGN-H3-H4.md, 3.
5. **The token leg leaving.** `said`'s leg left out (16..24), nothing in every built withdrawal, is the token row's place
   n: the token leg leaves. Only the token side's own key states it, and it cuts nothing. Its floor is held whole in
   coins, **not capped at its due**: the side stands without its tokens by a withdrawal's test (the 171 family's kind
   14). The position after is the plain one: `blake2b(terms + push(row n - 1's h))`, its count one leg less, holding the
   amount and VL less; the vault note (flag 2, the last entry) pays every unit back (`u` 0, `to` the other side's key,
   `owner` the token side's). The amount may be nothing. Its prices are the rows' as any withdrawal's; the token's price
   moves nothing in it.
6. **`outs`** is held exactly by the statement, as `KpfBiState` holds a withdrawal's (review T29-6): the position as it
   goes on (flag 0), the amount to the stater where it is something, a part's `f` to the other side's key where it is a
   payment, the vault note where the token leaves. One script writes kind 2 on this form, so the answer judges the rule
   alone (the stater the side's key, the trace's length and root, the floor, the two lines, the amount least).
7. **No ticket**: a withdrawal of a token position spends no exit note (T1's exits are of the close alone, and the tool
   sends none). The bond is `KpfBiStateToken`'s: the built bond and a fifth of TK at the cap (S9).

On P183-T (c): at 9 (A's coins 0, B's 20) B takes out 15 KAS, right where A's tokens count 4.05 KAS or more (its line,
450 bp of 90 KAS): a token price of 0.058 or more; at 0.057 B's withdrawal is WRONG and B liquidates A instead. At 10.5
A takes out up to 9.225 (its due 15, its floor 5.775 of 105 KAS; its tokens count nothing for it; B's 5 KAS stand above
its line of 4.725), and its tokens may leave with the same 9.225; at 11 A's 13.95 is WRONG (B, its coins gone, is below
its line: A liquidates it instead); at 9.5 (due 5, floor 5.225) A's tokens may not leave: A adds coins first. At 9.4 A's
coins are 4 KAS, below its line of 4.23 but standing on TK: it cuts 5 of its 10 units with nothing out (its floor on 47
KAS 2.585, B paid 8 of its 16 KAS); without its tokens counted it could not (IR16-1).

| Script (new) | From (bytes, m) | What it adds | Mine | Four times |
|---|---|---|---|---|
| `KpfBiStateTokenWithdraw` | `KpfBiState` 3,858 | less the ticket and the step (about 1,250); the marked form, the token leg leaving, the vault note, the bond's token part | 3,200 | 5,130 |
| `KpfBiAnswerWithdrawToken` | `KpfBiAnswerWithdraw` 3,858 | less the step and the outputs (about 1,100); the marked position, the token leg opened, TK in both lines, the floor uncapped where the token leaves | 3,200 | 4,550 |

**The 249 form.** Its kind 2 is a mark applied with the reserves (`DESIGN-MARK-LIVE.md` 3.3 to 3.5); a token position
has two legs at the least, so its mark is the apply of several legs' (`KpfBiApplyWithdrawLegsBehind`, 13,694 bytes), a
twin that passes the token leg through: about 14,200 / 16,200. The token leg leaving needs no mark: a kind 2 that moves
no entry (the position after keeps its root of the futures legs, no gain moves, no reserve is touched), the side in the
position keeping its floor in coins after its loss (`m_p + min(g_p, 0) - amount`), applied by `KpfStmtApply`
(`KpfBiStateTokenOutBehind` about 2,100 / 3,300 and its answer about 1,900 / 2,900). Both are later steps.

### T3.2 Two token legs

1. **One token leg a side**, so two on the 183 form (A's and B's), one on the 249 form (the side behind holds none).
   Each counts for its own side's standing; at the end only a side that owes beyond its coins pays in its own tokens;
   the other's come back whole. One leg a side keeps one R a leg and no order between two legs of one side.
2. **The fifth entry.** An end pays A's due, B's due, the fee's coins and two vault notes: five entries, above
   `KpfStmtApply`'s four (`KpfStmtApply.sil` 119-122). Its twin `KpfStmtApplyFive` is the same script taking one to five
   (no built script changes; a statement of four or fewer is applied by either).
3. **Scripts**: `KpfBiDepositTokenSecond` (the other side's tokens enter a token position: it opens the marked fixed part
   with its one token leg, of the other side, and appends the second; VL more; from `KpfBiDepositToken` 1,656: 1,900 /
   2,600), `KpfBiStateTokenTwo` (kinds 3 and 4, `form` 410 bytes, two vault notes, the bond's part of both legs; from
   `KpfBiStateToken` 3,103: 3,500 / 4,700), `KpfBiAnswerCloseTokenTwo` (each side's TK, R of the loser from its own leg;
   from `KpfBiAnswerCloseToken` 5,689: 6,300 / 8,100), `KpfStmtApplyFive` (1,600 / 1,800). The price answer serves both
   token rows as built (its token row opens any 144-byte leg after the row before). Kind 2 of two token legs is not in
   this step (the T3.1 twins take one).

### T3.3 A hand-over on the 249 form

*(Replaced: `KpfBiHandOver` serves both forms, docs/DESIGN-H3-H4.md, 2.1.)*

On 183 `KpfBiHandOver` takes a token position unchanged (2.5: the side goes with its tokens). On 249
`KpfBiHandOverBehind` opens the fixed part and refuses it. Its twin `KpfBiHandOverTokenBehind` opens the marked part
(`form` 266) and hands over **the side in the position** (the token's side) to a newcomer in the position, the tokens
going with the side (the vault note's `owner` is the key at the side's place at the end); the side behind is not handed
over by it (a leaver behind is paid into its reserve, and a newcomer in its place would leave a 249 position with no side
behind and a token, which no script of T2 reads). From `KpfBiHandOverBehind` 2,705 less the leaver behind (about 900):
1,900 / 2,300.

### T3.4 An order that brings tokens at its match

The goal's "a spot purchase and a futures sale in one transaction": an order of the one book whose owner's tokens enter
the position as its margin at the match. The order's tokens are owned by the order's covenant id (KCC-20 scheme 4, as a
vault's), so nobody but the match moves them; the match births the vault from them and writes the position with the
token leg last, the cap and haircut the order says and the other order accepts (a field of each order: its most cap and
least haircut). The spot purchase is a KOB ask taken in the same transaction, its bought units owned by the order's
id. Scripts: a place twin that takes the tokens (`KpfOrderPlaceToken`, 1,400 / 2,600), a match twin that births the
vault (`KpfOrderMatchToken`, from `KpfOrderMatch` 3,022: 4,300 / 8,200), a cancel twin that gives the tokens back
(`KpfOrderCancelToken`, 1,900 / 2,900). It reads KOB's ask's outputs, which no script here reads yet: the last step.

### T3.5 The fee flag

T1 and T2 refuse a position with a holding fee because the fee legs' price answers (`KpfBiAnswerPriceHoldingFee`, of 129
bytes) rebuild the unmarked fixed part. The fee rows are `KpfBiAnswerRowHoldingFee`'s, which takes the position's hash
and serves a token position as built; the end and the withdrawal read the rows' gain, which counts the fee to `t0`.
So: `KpfBiDepositTokenFee` (the deposit with the count's flag of a fee, its fixed part's legs of 111 or 129 bytes;
1,700 / 2,000) and `KpfBiAnswerPriceTokenFee` (`KpfBiAnswerPriceToken` taught the 129-byte legs, its own bytes kept;
2,100 / 2,500). A token leg pays and earns no fee (5); the fee owed beyond the coins is in R.

### Order, and what one build takes

T3.1 on the 183 form first (marks, withdrawals, parts and the token leaving: the founder's "marks first"), then T3.2,
T3.3, T3.4, T3.5, each a commit with its scripts, model, builders, tool, the loop's duties, tests and its "As built".
The library grows by each step's names, read as T2's was: a library without a step's scripts takes none of its objects
(`lib_has_*`), and one with some of them and not all is refused.

## As built, T3 (12 December 2026)

Built from `main` at `1e9f0a8`, after T2 ran on testnet-10 (`docs/LIVE-40.md`), as "T3 design" orders: T3.1 on the 183
form, then T3.3 (T3.2 is larger than one build: below). Run on testnet-10 since (`LIVE-41.md`).

### What was built: T3.1, kind 2 of a token position of both margins

- **Two scripts**, pinned beside the eight (`contracts/artifacts/token/`, `token_artifacts::TOKEN_WITHDRAW`), so that no
  built script's bytes move (`kpf-artifacts check` passes): `KpfBiStateTokenWithdraw` and `KpfBiAnswerWithdrawToken`.
  Their page is `docs/spec/scripts/KpfBiDepositToken.md`, "A withdrawal"; their layout `docs/spec/forms.md`, "A
  withdrawal of a position of both margins with a token leg".
- **The library of the live forms is 66** (`bilateral_lib_names`: the 64 and the two), 76 outputs at its genesis; the
  least copy stays 7 KAS ((66 + 2 + 2 + 6) x 4 x 10^12 / 450,000 = 6.76), the genesis at it 428,551 storage grams of a
  block's 500,000. A library of the 64 written before T3 is read (`lib_has_token_withdraw` false: its token positions
  are not withdrawn from); one with one of the two, or the two without the eight, is refused (`bilateral_lib_check`).
- **The model** (`kpf_protocol::token`): `TokenPosition::take` (the statement), `take_outs` (its outputs, the script's
  arithmetic), `take_refusal` (`KpfBiStateTokenWithdraw`'s refusals), `take_end_right` (`KpfBiAnswerWithdrawToken`'s
  rule; `end_right` of kind 2 is it), `take_after` (`TakeAfter`: the token position as it goes on, or the plain position
  and the vault note where the token leg leaves), `take_max` (the most a side takes out, no token counted),
  `trace_cut_at` and `token_place`.
- **The builders** (`kpf_protocol::token_build`): `token_take_state`, `token_withdraw`, `token_answer_take`,
  `end_answer_of` and `state_of_kind`; `token_answer_point` takes a price or the token row of a withdrawal (kinds 2 to
  4). The apply and the dispute are `bilateral_build`'s, unchanged.
- **The command line**: `position withdraw` of a token position of both margins (`--amount`, `--leave`, `--cut UNITS
  [--leg K]`, `--token-out`, the prices of a close: `--price` or `--feed-log`, `--token-price` or `--token-feed`);
  `statement answer` of its point 0 by `KpfBiAnswerWithdrawToken`; `statement apply` writes the token position as it
  goes on, or the plain position (a file of the 183 form) and the vault note, which `vault pay` pays. `position mark`
  of a token position is refused, said (on this form a mark is `position withdraw`); `--token-out` is a switch. The help
  says so.
- **The loop**: a withdrawal on a watched token position is judged (its end by `take_end_right`, its rows and prices as
  an end's), disputed, answered (point 0 by `KpfBiAnswerWithdrawToken`), lapsed, voided and applied (what the apply
  writes, as the command line writes it). What the chain shows is rebuilt (`made_of`: the statement; the apply's token
  position, or its vault note with the plain position beside, `made_beside`). The two scripts are walked where the
  folder holds a token object of the 183 form (`WALKED_TOKEN_WITHDRAW`; the statement among the first), two calls of
  `getUtxosByAddresses` a round there. The loop states no withdrawal of its own of a token position. The members read a
  disputed price of a withdrawal from its own transaction as any (`post::STATE_SCRIPTS` holds `KpfBiStateTokenWithdraw`),
  so it is answered from their posts.

### What was built: T3.3, a hand-over of a token position

*(Replaced: `KpfBiHandOver` serves both forms, docs/DESIGN-H3-H4.md, 2.1; the script named here is gone.)*

- **One script**, `KpfBiHandOverTokenBehind`, pinned beside the ten (`token_artifacts::TOKEN_HAND`): the side in the
  position of a token position of 249 bytes (the token's side) handed to a newcomer in the position, the leaver's key and
  the newcomer's signing; the side behind is not handed over by it, and does not sign (its backing does not change). On
  the form of both margins the built `KpfBiHandOver` takes a token position as any (2.5), either side. The side goes
  with its tokens: the vault note of the end pays the key at the side's place.
- **The library of the live forms is 67**, 77 outputs, 7 KAS a copy ((67 + 2 + 2 + 6) x 4 x 10^12 / 450,000 = 6.84), the
  genesis at the least copy 434,265 storage grams; at 6 KAS a copy it no longer fits a block (it did with 66), so the
  tool's least copy of 7 KAS is now the only one; one of 66 is read (`lib_has_token_hand` false), the hand-over without
  the two of T3.1 refused.
- **The model**: `TokenPosition::handed` (`Bilateral::passed` on the 183 form, `Either::handed` of the side in the
  position on the 249 form; the position holding its pot and the vault note's coins). **The builders**:
  `token_hand_over`, `token_hand_over_as` (a test's forgeries), `hand_over_of`.
- **The command line**: `position hand-over --side a|b --to KEY [--price KAS]` of a token position, the leaver's key and
  the newcomer's given (`--key`; no `--partial`), the newcomer paying the leaver in the same transaction; on the 249 form
  the side behind refused, said. **The loop** reads a hand-over of a token position back from the side and the newcomer
  its copy was shown (`made_of`), and walks the twin with the 249 form's scripts (`WALKED_249_TOKEN`, four).
- **Tests**: `auditTK3_token.rs`, `a_hand_over_of_a_token_position` (183: A's side to C, C's close at 8.5 paying B 15
  units and C the 85 left; B's side to C, A's close paying C the units); `auditTK2_token.rs`,
  `a_hand_over_on_the_249_form` (A's side to C, 2 KAS paid to A in the same transaction, C's close at 8.5: 15 units to
  B's key and the 85 left to C; refused: B's side, B as the newcomer, without C's signature, another time written; the
  model refuses B's side); `token_cli.rs`, `a_side_handed_over_with_its_tokens`; `token249_cli.rs`,
  `a_hand_over_249`; the loop's reading in `token_withdrawals_are_rebuilt_from_their_spenders`. Its size 933 bytes (the
  paper's 1,900 / 2,300), its deepest stack 66 of 244; a hand-over of the 249 form 2,478 bytes, storage 11,738 grams.

### The whole run

`cargo test --release -p kpf-protocol --no-fail-fast`: 100 test binaries, 913 tests, 910 passed and 3 failed, each a
pin of the library of 67 (`fee_library_of_94` and `offer_library`: 6 KAS a copy no longer fits a block;
`two_forms_apart`: the two of T3.1 take 183 bytes by type), corrected and their binaries run again, passing.
`-p kpf-cli --no-fail-fast`: 55 binaries, 325 tests, 323 passed and 2 failed: the loop's apply of B's withdrawal by A's
loop (a counterparty's statement is applied at a time of the loop's own drawing: the test now applies it by B's own
loop) and `bilateral5_cli`'s two statements of one shell, whose feed readings aged past their bound while the machine
ran the protocol's binaries beside it (21.8 s; alone, 7.0 s and passing). Both binaries run again, passing. Not run on
a node.

### Decisions where the design left a detail open

1. **A paper line corrected.** "T3 design" first said A takes 13.95 KAS out at 11. Its end is WRONG: B, its coins gone, is
   below its line, and A liquidates it instead (the built rule, which T3.1 keeps). The line now reads 9.225 at 10.5.
2. **The answer judges the rule alone** (T3.1's item 6). Rebuilding the outputs held its stack at 230 of 244, the
   budget's edge; without them it is 179. The statement holds them exactly, and it is the one script that writes kind 2
   on this form.
3. **The rule's numbers are scoped** in the answer: computed only where the trace is the position's (one row a leg, the
   root, the count), so that a statement of no trace is answered WRONG with no slice past its bytes.
4. **The amount of a part or of the token leg leaving may be nothing**; the tool takes out nothing rather than an amount
   below the least payment (as `position withdraw --cut` does, review IR16-5).
5. **A withdrawal whose loser's loss passes its margin is not stated** (no margin below zero, the built rule): the
   other side liquidates instead. The token counts only where the loser's coins still hold something of its line.

### What the tests show

- `crates/kpf-protocol/tests/auditTK3_token.rs` (6 tests, at the engine, the reference KCC-20 running): the paper's lines
  stated by the tool, answered RIGHT (the other verdict refused) and applied: B's 15 KAS at 9 with A standing on its
  tokens (the position after: A 0, B 5 KAS, the leg at 9, the token leg kept); A's 9.225 at 10.5 (A 5.775, B 5); A's
  tokens leaving at 10.5 with 9.225 (the plain position of one leg, A 5.775, B 5, holding the pot alone; the vault note
  paying all 100 back to A; A's close of the plain position taken by `KpfBiState`); A's part of 5 units at 9.4 with
  nothing out (A 4, B 8 of 16 paid, 5 units, the counter margins 2.5 KAS). The forged ones answered WRONG and refused by
  the tool: B's 15 KAS at a token of 0.057 (RIGHT at 0.058), A's 9.2251 at 10.5, A's 13.95 at 11, A's tokens leaving at
  9.5, A's part at a token of 0. The statement refuses a stranger's key, B stating A's token leaving, a part of the
  token row, the position a sompi off, nothing out with nothing cut, a futures leg named as left out; the built
  `KpfBiAnswerWithdraw` refuses a token withdrawal either way. The points: the futures row (a part's cut among it) by
  `KpfStmtAnswerRow`, the prices and the token row by `KpfBiAnswerPriceToken`, each RIGHT. Over 3,000 random books the
  most a side takes out is the same at any token price; 660 withdrawals at the most taken, 1,109 refused by a line, 315
  token legs left, each accounting every coin.
- `crates/kpf-cli/tests/token_cli.rs`, `a_token_position_withdrawn_from`: B's 35 KAS at 8 (A on its tokens) disputed
  and answered RIGHT, applied; A's tokens leaving at 10.5 with 19.225 KAS, applied (the plain position's file and the
  vault note), the vault paying all 100 back to A; refused: B's leave of A's tokens, a mark, B's withdrawal at 8.2
  with A's tokens at 0.01.
- `crates/kpf-cli/tests/token_loop_cli.rs`, `the_loop_judges_answers_and_applies_a_token_withdrawal`: B's withdrawal
  at 8.2 stating A's tokens at 0.5 where their log says 0.01: A's loop disputes point 4; the same stating 0.01
  (forged): its end disputed and answered WRONG, chained; B's withdrawal at 8 and A's tokens leaving applied by the
  loop. `bwatch::token::tests::token_withdrawals_are_rebuilt_from_their_spenders` (no node): the statements and the two
  applies read back from the chain's transactions.
- The library's pins moved with the two (`either_engine.rs`: all 66, the genesis, the registry, 7 KAS a copy, a library
  of 64 read, of 65 or of the two without the three refused; the counts of `bilateral_*`, `auditT39_either` and the
  command line's tests).

### Sizes, against T3.1

| Script | Paper (mine / four times) | Built | Deepest stack (of 244) |
|---|---|---|---|
| `KpfBiStateTokenWithdraw` | 3,200 / 5,130 | 2,572 | 185 |
| `KpfBiAnswerWithdrawToken` | 3,200 / 4,550 | 4,948 | 179 |
| **T3.1** | **6,400 / 9,680** | **7,520** | |

The answer is above the paper's reading and within its four times: its rule is `KpfBiAnswerWithdraw`'s whole, the
token's count a function of its own. Masses at the engine (P183-T): a withdrawal 4,695 bytes, storage 4,738 grams (4,736
bytes where the token leaves); its apply 2,691 bytes, storage 8,842 to 11,848 (2,819 bytes and 49,312 grams where the
token leaves: the vault note's output among it).

### Not built

- **T3.1 on the 249 form**: its mark of a token position (a twin of `KpfBiApplyWithdrawLegsBehind`, 13,694 bytes, that
  passes the token leg through) and its token leg leaving (`KpfBiStateTokenOutBehind` and its answer). `position
  withdraw` of such a token position is refused, said.
- **A step of a token position** (kind 3 with a cut): since built on 183 (docs/DESIGN-H3-H4.md, 3).
- **T3.2, two token legs**: designed in "T3 design", not built. Larger than one build: `TokenPosition` holds one token
  leg, and its files, the statements' words, the end's units, the vault note and every reader of them (the tool, the
  loop, the members' reading of a disputed token price) would carry a second; beside its four scripts. The tool refuses a
  second token leg, as T1 and T2 did.
- **T3.4, an order that brings tokens at its match**: designed in "T3 design", not built. It reads KOB's ask's outputs
  in the match's transaction, which no script here reads yet, and it is a new order form beside the one book's. No order
  carries tokens.
- **T3.5, the fee flag**: designed in "T3 design", not built. Beside its two scripts, a token object's file keeps its
  other legs of 111 bytes, and the loop judges a token statement's rows and prices as of legs with no fee
  (`row_judged_cut` with no fee, the members' reading of a disputed price): each would read a leg of 129 bytes. The tool
  refuses a fee leg in a token position (`position deposit-token` of a position with a holding fee).
- **An offer of a token position's side** (`offer place`, the offered side taken): refused, as before; a hand-over is the
  way a side changes hands with its tokens.
- The loop states no withdrawal of a token position of its own (no `--withdraw-surplus` of one).
- Run on testnet-10 since (`LIVE-41.md`).


### The corrections of review IR26 on the token form (11 December 2026)

`docs/audit/REVIEW-IR26-dead-ends.md` found the token form without the treatment reviews IR24 and IR25 gave the other
forms (IR26-2, IR26-3); `docs/DESIGN-LEG-OUT.md`, "The corrections of review IR26", has the whole, here what changed of
this form.

- **`KpfBiAnswerCloseToken`** reads the last row only where its chain is the root, zeros otherwise, as the five ends of
  review IR25-1: a trace whose last row is not the position's is WRONG at point 0 whatever it says (5,689 to 5,705
  bytes). **`KpfBiStateToken`** holds `said` to six rows (`SAID_MAX`, 788 bytes: review IR26-5; 3,103 to 3,116 bytes).
- **The model.** `TokenPosition::core` counts as the script does, by the engine's arithmetic: `None` where a number
  passes 64 bits (the script then fails whatever verdict it is given), never a panic on what a stater wrote (a gain of
  -(2^63 - 1) in the token row panicked it, outside the loop's `unpanicked`, so that the loop's process ended at every
  round). `end_judged` is the dead-end verdict (no verdict there); `chain_wrong` and `wrong_row` name the row after the
  last row of another chain, then each row in order, a row the position's own chains open; `opening` and `row_by_chain`
  open a row by its own chain whatever its place, the token row by the chain of the other legs and the token leg
  (`token_build::row_opened`, which `token_answer_point` and `point_verdict` use).
- **The loop** (`bwatch_token.rs`). Its judging runs under `unpanicked`, and a statement whose judging failed is never
  applied by it (review IR26-1's rule); the end first (point 0, or of an end no verdict answers its first wrong row,
  point 0 where none is), then the chain check, then each row and its price in order. The answer of an end or a row is
  built before its dispute (`answer_first`): disputed only where it is WRONG within a node's standard masses, an end's
  answer past them disputed at its first wrong row instead; a row opened by its chain (a futures leg's by
  `KpfStmtAnswerRow`, the root's by `KpfBiAnswerPriceToken`, the seed's with no leg). `token::duties` runs under
  `unpanicked` in the round.
- **Not built**: a dispute of point 0 of a dead token end by another key is not answered at its row here (the bilateral
  loop answers it so): it lapses, both bonds back.
- **Tests**: `crates/kpf-protocol/tests/auditIR26_dead.rs` (`ir26_2_a_token_end_past_64_bits`,
  `ir26_3_a_token_row_of_another_chain`, and the token form's answer at the cap in
  `ir26_5_said_capped_and_the_answers_masses`);
  `bwatch::token::tests::ir26_2_and_3_a_token_statement_is_judged_without_a_panic_and_by_its_chain`.
  Run as `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-protocol --test auditIR26_dead`.

## As built, the review line joined (13 December 2026)

The review line's corrections of review IR26 on the token form (the section above) were written on T1's form alone.
Joined to T2 and T3, they hold there too:

- **A withdrawal's end (T3.1).** `TokenPosition::end_judged` sends a withdrawal (kind 2) to `take_end_judged`, which
  counts as `KpfBiAnswerWithdrawToken` does, by the engine's arithmetic (`None` where a number passes 64 bits), its last
  row read only where its chain is the root; `take_end_right` is its verdict. Before, the joined `end_judged` asked the
  ends of kinds 3 and 4 (`core`), which have no verdict of a withdrawal: every withdrawal would have been judged dead and
  an honest one disputed at point 0. The loop's answer of a withdrawal's end stays `KpfBiAnswerWithdrawToken`, of the
  249 form's end `KpfBiAnswerCloseTokenBehind` (`tkb::close_answer_of`), a row opened by its own chain.
- **The 249 form's end (T2).** `core_behind` counts as `KpfBiAnswerCloseTokenBehind` does, by the engine's arithmetic,
  never a panic; and the script reads its last row only where its chain is the root, zeros otherwise, as review IR25-1
  had the five ends read it (a trace whose last row is not the position's is WRONG at point 0).
- **`said` of six rows at the most** (`SAID_MAX`, review IR26-5) in `KpfBiStateTokenBehind` and
  `KpfBiStateTokenWithdraw`, and in their models (`state_refusal` of the 249 form, `take_refusal`).
- **Sizes**: `KpfBiStateTokenBehind` 2,519 to 2,532 bytes, `KpfBiAnswerCloseTokenBehind` 5,351 to 5,368,
  `KpfBiStateTokenWithdraw` 2,572 to 2,585.
- **The loop.** The token walk of the chain reads a spent token object under `unpanicked` (moved aside, said), as the
  bilateral objects' walk does since review IR25-2; the Z7 shield of a token statement stays (main's), its verdicts now
  `Ok`/`Err` of `unpanicked`.
- **Tests**: `auditTK3_token.rs`, `ir26_2_joined_the_sweep_of_token_withdrawals` (the tool's withdrawals RIGHT by
  `end_judged`; every value of the edges of 64 bits at every field of the last row and the amount, of a plain
  withdrawal, a part and the token leg leaving, judged without a panic and held to the engine: the model's verdict taken,
  the other refused, neither where it has none); `auditTK2_token.rs`, `ir26_2_joined_the_sweep_of_token_ends_249` (the
  same of A's close, B's liquidation of A and B's close on the 249 form, and a last row of another chain WRONG): 192
  withdrawals (106 RIGHT, 20 of no verdict) and 216 ends of the 249 form (116 RIGHT, 6 of no verdict), the model and the
  engine agreeing on every one; `ir26_5_joined_a_token_withdrawal_said_capped` and
  `ir26_5_joined_a_249_token_end_said_capped` (a `said` of seven rows refused, the tool's taken).
