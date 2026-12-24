# KpfResWithdrawBilateral

Design: `docs/DESIGN-RESERVE-EITHER-SIDE.md`, 9.4 item 10, 9.6, "Corrections of review T39", "The holding fee" and "The
call, written again". Layouts: `docs/spec/forms.md` ("A reserve of a bilateral registry").

**The withdrawal.** The owner signs; at once, by no statement (a reserve of this form takes none). The reserve's dispute
period is nothing, it owes nothing and is not called; `amount` above nothing goes to the owner's key, and the reserve
keeps `basis + sum over rows of worth(short units, the row's limit)`: each leg alone at its other side's most (a leg it
is long, its entry; a leg it is short, its worth at the limit less its entry) and thirty days of every fee it pays. No
gain of the reserve is counted and no leg's loss is set against another's gain (review T39: what a counterparty can
truly pay is each leg's other side's margin, which no row holds). The sum, not the greatest, is right: each leg's worst
can be paid in turn. Each market's row is counted at its own limit. On a market whose limit is the price cap, a reserve
with a short leg open withdraws nothing in practice: its owner closes its legs first. **It keeps its floors too**
(rebuild D, `docs/DESIGN-RESERVE-SOUND.md` 4.1): what it holds after the amount is at least `F` (the ledger's 19..27),
whatever it keeps by its rows; in every reserve the model reaches the keep is the larger, so this binds only a state
written by hand (`auditIR7_rebuildD::d_withdrawal_keeps_f`).

**What claims owe it is not read** (bytes 84..93; rebuild B, review IR1-1, `docs/DESIGN-IR-CORRECTIONS.md`). The owner
withdraws while its reserve is owed: what is owed to it is never counted as held (no gain is counted, review T39), so
that count holds back no coin of anyone. Nothing here writes it: the payers count it up and down, and the sweep of a
called reserve's claims (`KpfResCallPayBilateral`) alone reads it. **The write-off is gone.** `forgo`, by which the
owner wrote that count to nothing, opened the sweep of a called reserve's claims while another reserve still owed it,
and gave the owner what came in later (review IR1-1: 10.8 KAS of a claimant's 27.4). A transaction that calls it is
refused (the script has no such entry: `auditIR1_call::ir1_1_no_signature_opens_the_sweep_refused`).

**Brought back.** `back`: anyone, signing nothing, counts every claim of a called reserve whole where it holds its
floors and at least what they are still owed (what they ask, less what the call paid them, 10..18 of its ledger, and
what they wrote off, 28..36). It writes the ledger's 36..69 again: the asks counted whole (45..53) what they ask less
what they wrote off, the floors of claims not counted whole (37..45) nothing, and the call count (61..69) one more, so
that a claim of this call counts whole under any later call. Where nothing was paid nor written off the reserve is not
called again (rebuild D), and the payer pays its claims. Where something was, a claim's note holds what it was paid and
the payer does not read it: the reserve stays called, `KpfResCallPayBilateral` pays each claim whole, and the last ends
the call (review A24C-3, decision A24C-F4). That asks that a claim is not counted whole yet, so that nobody writes the
same again and again. **It waits** (review A24F-2, decision 381): the payers call a reserve by 1 at 130; a first `back`, by
anyone and whatever the reserve holds, writes there when the reserve's output landed (its argument `at`, held to the
input's landing) and nothing else; the rest is taken 3,600 DAA after that (the transaction's lock time). So whoever closes
beside the first claim has the same multiple of its floor. Anyone's close stated while it was called stands after it.

**Sizes and stack.** 2,020 bytes (1,926 before rebuild D; 2,326 with `forgo` and the read of what claims owe it; 1,854
before `back`); 50 of 244 (as before).

**Review IR19-4.** Where no row keeps a unit (the ledger's sum of gross units nothing), it keeps nothing of the basis:
owing nothing and not called, it then holds no claim's ask and no fee's bound, and the basis is the sompi a short leg's
notional, rounded up as it leaves, left there, which nobody is owed. 2,024 bytes (2,020 before); its stack 50 of 244 (as before).
