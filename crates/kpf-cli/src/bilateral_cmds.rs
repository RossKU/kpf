//! The commands of bilateral positions, steps 1 and 2, several legs and the offered side (docs/DESIGN-BILATERAL-STEP1.md
//! 7.3 and 11, -STEP2.md 6.3, DESIGN-STEP2-LEGS.md 5.3, DESIGN-STEP3-OFFERED.md 6.3). As every
//! command of the position family: offline unless `--node` is given, nothing submitted without `--submit`, every
//! transaction verified in the script engine first, a copy of a script and an anchor found at the node where no file
//! names one, the funder's coins read from the node or from `--funding`, and the files of what a transaction makes
//! written under `--out-dir` (under its `dry-run/` unless the node accepted the transaction). On testnet-10 alone
//! (section 11, the founder's word: "it may be used on the testnet"): a node or a submission on any other network is
//! refused. Since step 2 a bilateral position is also ended by one side alone, by a statement (a close, liquidation by
//! the other side), and a gain is withdrawn by one; a side is handed to a newcomer that signs.
//!
//! The file of a bilateral object is an object's file (`kpf-object/1`: its UTXO and its redeem script) with the
//! object's state (`two`, `BilateralObj::encode`) and its library; an order's holds its terms' 201 bytes too. A copy
//! of a script is a file of its own (`--script`): after a transaction, the copy it used is the file of the output at
//! the copy's index. A bilateral anchor's file is an object of kind 28; a statement's holds the position as the
//! statement binds it (its stater's cooldown written), the statement and its words.

use std::path::Path;

use kpf_protocol::committee::blake2b;
use kpf_protocol::cross::{XLeg, SIDE_A, SIDE_B};
use kpf_protocol::thin_build::{self as thb, Anchor};
use kpf_protocol::bilateral::{anchor_bilateral_hash, rate_down, stater_of, BilateralEnd, PosWithdraw, Pointed, Statement, KIND_POSITION_CLOSE, KIND_POSITION_LIQUIDATE, KIND_POSITION_WITHDRAW, STEP_FEE_MIN};

use kaspa_consensus_core::tx::{Transaction, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::error::{from_hex, hex32, to_hex};
use kpf_protocol::network::{p2pk_address, p2sh_address, Network};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin::ORACLE_FEE;
use kpf_protocol::thin_artifacts as pinned;
use kpf_protocol::thin_build::{hash_spk, LibScript, Payer, ANCHOR_VALUE_MIN};
use kpf_protocol::tx::{KeySet, KeyUtxo};
use kpf_protocol::bilateral::{both_paid, past_expiry, By, Bilateral, BilateralObj, BilateralOffer, BilateralOrder, BilateralRest, BilateralTerms, HoldingFee, NOTE_MIN, OFFER_EXPIRY_DEFAULT, OFFER_MAX_DELAY_MIN};
use kpf_protocol::bilateral_build as tb;
use serde_json::Value;

use crate::fees::{sign_bound, Bound};
use crate::reserve_cmds::{fresh_coin_at, LATE_COIN};
use crate::args::{fmt_kas, fmt_units, parse_amount, Args};
use crate::cmds::{at_node, connect, e, int_or, price, with_node_facts, R};
use crate::partial::Seen;
use crate::files::{read_json, write_json, ObjFile};
use crate::ocmds::{finish_signed, funding, now, only, out_dir, rate};
use crate::tcmds::{file_of, found, side_of, tx_file, N};

pub const HELP: &str = "
Bilateral positions (both sides isolated, no reserve: docs/DESIGN-BILATERAL.md 13, -STEP1 and -STEP2). The verbs
of both forms read the form from the file; these are the bilateral form's flags
  Every command below takes --funder KEY, --node URL or --funding FILE, [--submit] and [--out-dir DIR]. A copy of
    its script is found at the node; --script FILE names one. TESTNET-10 ALONE: a node or --submit on any other
    network is refused. A bilateral position ends by both signatures, by a close of one side alone or by a
    liquidation by the other side; a side states nothing again for twice the statement life (its side cooldown,
    written when it states).
  A transaction bound to a time (a statement, a dispute, an answer, a void, a lapse, a dismiss; the loop's too) asks
    the node its fee estimate and pays the cheapest rate estimated to land within half the time it has, of the mass
    a block counts; --fee-rate N pays N instead; a fee above --fee-max KAS (1 KAS where it is not said) is refused
    unless --force. Without a node it pays as before. The library's and the registry's genesis pay the mass a block
    counts at --fee-rate (the relay floor of 100 where it is not said).
  library create   --form bilateral [--anchors N] [--carrier KAS] [--no-copies] | --lib GENESIS-tx.json   the
                   library of the live kinds: the ten shared scripts they use, the nineteen of both margins in the
                   position (the sort's out among them), the twenty-eight of a side behind its own reserve, the eleven
                   of token collateral and the eleven of options (79, nothing of the 171-byte family; a second copy of
                   each script a match of a side behind runs, the match and the take (one book a market:
                   docs/DESIGN-ONE-BOOK.md); 8 KAS a copy unless --carrier), and a bilateral registry of it, anchors
                   of tag 28 (with --lib: a registry of that library alone). It has no fee pool: the oracle fee of each
                   operation stays in the copy it used. Then twenty-five `library copy` transactions, three more
                   copies each of the scripts every ticket, statement on a 249 position, apply, lapse, dismissal and
                   price note goes through, and of KpfBiOut (four of each stand at once); --no-copies leaves them to
                   your hand and prints them
  library copy     --lib GENESIS-tx.json --copy NAME [--count K] [--scripts DIR]   anyone: K more copies (1 to 8) of
                   the library's script NAME, each holding what the copy it is made from holds, put away for good
                   (KpfLibCopy; the two that collect the oracle fees are not copied). A match of a side behind spends a
                   copy of each script it runs only where that copy stood 20 DAA unspent: more copies are more matches
                   a block, and more that whoever would hold matches back must keep spending. The copies are found at
                   the node, or are the files of --scripts DIR
  library check    --lib GENESIS-tx.json [--registry REGISTRY-tx.json]   the genesis wrote the scripts of the live
                   kinds and nothing else under its id; the registry, anchors of it and nothing else
  library status   --lib GENESIS-tx.json --node URL   the live copies of each script of the library at the node
  buy | sell       --dir DIR --market M.json --units N --price KAS | --at-market [--slippage 3] --margin KAS
                   --lib GENESIS-tx.json --registry REGISTRY-tx.json [--anchor FILE] [--counter-margin-bps N]
                   [--margin-cap-bps N] [--dispute-period 600] [--bond-bps 1000] [--market-only] [--committee FILE]
                   [--judge-stake FILE] [--feed-log FILE] [--scripts DIR] [--daa NOW] [--force]
                   [--rest [--tip KAS] [--min-fill N] [--expiry DAA | --days N]]   without `--reserve`: a bilateral
                   position, by the funder, against the folder's book (docs/DESIGN-SWITCHES.md, A.2). buy takes offered
                   longs and resting short orders, sell offered shorts and resting long orders, the best first (at one
                   price an offered side first). An offered side of one leg whose effective entry crosses the limit is
                   taken whole (`offer take`; with --committee, its maintenance judged at --feed-log or the limit). A
                   resting order whose limit crosses is met by an order of yours AT ITS LIMIT, its least fill all of it,
                   and at once their match (`order place`, `order match`): two transactions, between which anyone may
                   match your order first (at no worse a price; the tip is theirs) and a resting order gone first leaves
                   yours resting until `order cancel`. An order behind a reserve is met the same way from its rest's
                   end (600 DAA after it landed), its reserve's file in DIR and the copies of KpfOrderMatchBehind and
                   KpfResTakeLeg in --scripts, the match running the reserve's take; before that, or where the take
                   asks coins brought into the reserve, it is passed over and said. Orders of the terms your order would have alone (the market's,
                   --dispute-period, --bond-bps); an order read from the chain (`registry sync`: its terms' hash
                   alone) is held to them, and one of terms not known here is passed over and said; its terms are
                   kept in DIR/terms for the match. --margin is for all the units, each order its share. What is left is
                   said, or with --rest placed as your order at the limit. With no --fee-bps, the lines of no fee
                   alone: a line that pays you even a hundredth of a basis point would make your position a fee
                   position (on the 183 form no part, and its merges by both keys), and is passed over and said with
                   the flag that takes it. [--fee-bps N]: the lines whose fee for your side is N basis points a day or
                   less either way (you pay N at the most, or are paid N at the most); below zero, only the lines
                   that pay you at least that much. Each is met by an order of yours at its price and fee (the one
                   book: docs/DESIGN-ONE-BOOK.md; review IR20-4)
  order place      --market M.json --direction long|short --units N --price KAS --margin KAS [--counter-margin-bps N]
                   [--margin-cap-bps N] [--tip KAS] [--min-fill N] [--expiry DAA | --days N] [--dispute-period 600]
                   [--bond-bps 1000] [--small] [--market-only] [--apart] [--fee-bps N]
                   --registry REGISTRY-tx.json --lib GENESIS-tx.json [--anchor FILE] [--committee FILE [--dir DIR]
                   [--judge-stake FILE]] [--force]   (the library's genesis, the registry's and the committee's, which
                   the market's file carries, are read before your coins go in; one you checked yourself is taken
                   unread with --lib-unchecked, --registry-unchecked, --market-unchecked) an order for a bilateral
                   position, in the funder's name. MARKED by default (direction 31 or 32, 11 or 12 with
                   --coins-only): its position may be merged with every position of this key and the counterparty's,
                   in every market whose orders were marked too; --market-only (10 less) in this market alone; --apart places it from a key of its
                   own, derived from the funder's and written beside the files (never merged with the funder's own).
                   The dispute period is 600 DAA at the least. An expiry is checked against the present (--daa NOW,
                   or the node's). The most the position can pay its owner is the other side's margin, at least the
                   counter margin the order asks (--counter-margin-bps; 0 asks the maintenance margin).
                   --margin-cap-bps: the most counter margin its owner is held to (0: the maintenance margin).
                   Before it is signed (docs/DESIGN-STEP3-OFFERED.md 4): with --committee the fewest of its members
                   that make a quorum, their stake, its judge's aged stake (of the --judge-stake files), its answer
                   time and what stands under it (in --dir), refused below the line unless --force; a dispute period
                   below what the measured loop supports (600 DAA, six max delays, one and a half of the larger of D
                   and C) or a max delay below 50 DAA refused unless --force; the warnings of 4.3
                   ONLY `order cancel` protects an order whose price is stale or whose expiry is past: until
                   somebody refunds it, it is matched, at its own limit where it rests (it landed first), at the
                   resting order's where it crosses one.
                   ONE BOOK A MARKET (docs/DESIGN-ONE-BOOK.md): every order of the market, a side in the position or
                   behind a reserve, with a holding fee or without, crosses every other. --fee-bps N (default 0):
                   what this side pays the other a day, N basis points of the match's price a unit (two decimals, 500
                   at the most, said also as a share a year above 10; below zero, what it is paid; a match writes a
                   unit's fee of the market's limit over 200 at the most: above 50 only at a price below a tenth of it,
                   and only on a market whose limit is a million KAS a unit or below). The order that landed first rests (the long at
                   one DAA score; what rests of an order after a part is matched keeps the landing of the order it is
                   a part of): RESTING, its number is the fee it asks and the fee written, its limit the price;
                   CROSSING, the most it pays, at the resting order's limit. A resting order of 0 writes a position of no fee; another, a leg with the fee, counted from
                   the later order's landing and paid at each withdrawal, close or liquidation, merged by both keys
                   alone (KpfBiMergeHoldingFee) and netted by KpfBiNetHoldingFee (`leg net`). By default the order
                   may face a side behind a reserve (direction 21 or 22, 31 or 32 marked); --coins-only faces a side
                   in the position alone (1 or 2, 11 or 12). A fee number not 0 expires a day on unless --expiry
  order match      (--long FILE --short FILE | --dir DIR) [--units N] [--price KAS] [--past-expiry] [--small]
                   anyone: two crossing orders become a position (both in the position: KpfOrderMatch; a side
                   behind: KpfOrderMatchBehind and each reserve's take); the tips are the sender's. --dir: the
                   one long and the one short order of a folder. Default: all both allow, at the price of the order
                   that landed first (the long at one DAA score; a part of an order counts from the landing of the
                   order it is a part of), and that order's fee, said before it is sent; --price other than that
                   limit is refused (the scripts write no other); two whose fees sum below nothing are refused; an order past its expiry (the present: --daa
                   NOW, or the node's) is refused unless --past-expiry
  order cancel     --order FILE   its owner takes it off (an order of tag 32 behind a reserve is firm: below)
  order refund     --order FILE   anyone ends it after its expiry, for one min fill's share of its tip
  position deposit --position FILE --side a|b --amount KAS [--lib GENESIS-tx.json --registry REGISTRY-tx.json]   anyone adds to a side's margin (0.2 KAS or more)
  position close   --position FILE --both --to-a KAS --to-b KAS   both sign (--key twice), any split; the two parts
                   are all the position holds
  position exit    --position FILE --side a|b   ONE EXIT (docs/DESIGN-EXIT-ONE.md), every kind of position (183;
                   249 with one side or both behind a reserve), the form read from the file. Closing and selling are
                   one thing; the ways out, one at a time:
                   [--now] (--t0 DAA --price KAS | --prices X,Y | --feed-log FILE | --next-grid LOG[,LOG]) [--reserve R]
                   [--shade] [--force] [--no-wait]   the default: your own close at the last grid time (`position
                   close` of the form); coins about 75 s after its time, its bond held meanwhile
                   --units N [--leg K] [--amount KAS | --leave KAS] (--t0 DAA --price KAS | --feed-log FILE |
                   --next-grid LOG[,LOG]) [--force] [--no-wait]   a PART of your side (docs/DESIGN-LAYOUT-W3.md 3.1): your own withdrawal
                   that also cuts leg K (1 unless said; any leg) by N units (`position withdraw --cut N --leg K`),
                   both margins in the position (183), the cut written in row K of the trace; told before it is
                   signed what is taken out (all above your floor on what stays unless --amount, which may be 0),
                   that floor, and that it ends your own ticket (your own operation takes priority; your loop places
                   it again), the other side's standing. A side behind a reserve (249: [--reserve R]
                   [--shade] [--settle-script S]): your own mark that cuts the leg (`position withdraw --cut N`; of
                   a side behind `position mark --cut N`, nothing out), every reserve behind taking the piece out
                   (docs/DESIGN-PORTS-LIVE.md, \"As built, parts on the 249 form (P2)\")
                   [--stop X] [--take Y] [--after DAA | --anyone] [--leg K | --market MARKET] [--stop-keep N] [--take-keep N]
                   [--fee KAS] [--ticket-coins KAS] [--dir DIR] [--replace] [--ticket FILE] [--script FILE]
                   (--registry R-tx.json [--anchor FILE] | --anchor FILE --registry-unchecked) [--force]   a TICKET
                   of the side: the offer note (KpfOfferPlaceBilateral) addressed to the exit's mark, which nobody
                   takes, binding the terms, your side (its key, time and reserve), the position's birth, leg K (1
                   unless said: its market, scale and direction) and what each level keeps of it, and no units,
                   entries or margins (docs/DESIGN-LAYOUT-W3.md 4). A long side stops below and takes above, a short
                   the reverse; anyone may close the side at a stated price of row K half the tolerance past a level
                   (25 basis points at a tolerance of 50), or at the market from --after DAA (--anyone: the next grid
                   time). --stop-keep and --take-keep say the units of leg K that level keeps: anyone then parts leg K
                   down to them for the fee in place of the close, and the ticket stands after the part (that level
                   cuts nothing again); nothing (the default) is the whole. Its fee, the note's gift (--fee, 0.2 KAS unless said,
                   at most what a late execution costs a stranger on the position's bond: 0.1 KAS on a bond of 0.5 or
                   less), is paid to whoever executes it out of your side's own share when the close is applied, and
                   on no other end; its coins (--ticket-coins, 1 KAS unless said) are yours, written again by an
                   execution and back to you at a cancel or a --replace (review IR14). A
                   stop that fills within two grid moves of the close band (the maintenance and the tolerance) is
                   refused unless --force. --market MARKET (a market's file, or its id in hex) in place of --leg K
                   names the first leg of that market. One ticket a position side and market (a position of several
                   markets holds one on each market's leg, each at that market's levels): --replace spends the standing tickets of that leg and
                   writes the new one in ONE transaction (KpfOfferPlaceBilateral.replace, three in at the most, their
                   coins moved into it), and with --dir every dead ticket of the side's key there is spent too
                   (review IR12-9); --dir also keeps the levels, one stop and one take-profit a market and direction
                   (DIR/exits.json), at which the loop keeps a ticket on every position side of yours. Anyone
                   executes it (`--execute`, below; the loop's job exits). The anchor it is placed through: with
                   --registry and --node, one of that registry found at the node, none a transaction waiting there
                   spends (as `order place --lib` finds one), where --anchor is not given or the node does not hold
                   it (spent since its file was written: said in one line)
                   --execute --ticket FILE ((--price KAS | --prices X,Y) --t0 DAA | --next-grid LOG[,LOG])
                   [--reserve R] [--script FILE] [--stater FILE]
                   a ticket executed by the funder, any key (or by the key of --stater FILE, the funder paying: the
                   bond and the fee come back to that key; review IR22-3): the side's close through the
                   ticket (KpfBiState, KpfBiStateBehind), at row K's price half the tolerance past a level or at or
                   after its time, or its part where the level keeps units (the ticket's fee the part's amount); its bond the side's rule's, back at the apply; the ticket's fee paid to the funder out
                   of the side's share when the close is applied, and on no other end; the ticket written again. A
                   key of neither side writes no time; the
                   counterparty's states only at or after its own time and writes it; below the side's maintenance
                   and the tolerance more another key's close of a side in the position is answered WRONG on the
                   249 form, every close there on the 183
                   --cancel (--ticket FILE | --dir DIR) [--leg K | --market MARKET]   the side's tickets cancelled (of
                   that leg's market alone where said, with the dead ones), all their coins back; with --dir the
                   levels of their markets and directions taken off
                   --ask-counterparty [--pay-bps 5] (--price KAS | --prices X,Y | --feed-log FILE) [--t0 DAA]
                   [--previous FILE] [--dir DIR]   a close by both at your reading, the payouts moved N basis points of
                   the notional toward the counterparty, funded by one coin of yours, signed by you over the whole
                   transaction and written partly signed: the counterparty signs last (its loop's job close-both, or
                   `key sign`). It goes on chain in the payload of a transaction of yours, its carrier, which the
                   counterparty's loop reads (no relay). It stays valid until the position, the copy or that coin is
                   spent; a rebuild (--previous FILE, the same --dir, or the same --out-dir) spends the previous
                   partial's coin in its carrier (reviews IR12-7, IR14-4), and is funded by the coin the carrier
                   before wrote (a first partial by a coin split for it). On a position with a side behind, only
                   where no reserve owes a gain
                   --at PRICE [--to KEY] [--gift KAS] [--expiry DAA | --days N] [--offer-coins KAS] [--small]
                   [--committee FILE] [--judge-stake FILE]   a sale at a limit: the side offered (`offer place`);
                   refused for a side behind a reserve (an exit is a close)
  position withdraw --position FILE --side a|b [--amount KAS | --leave KAS] [--cut UNITS [--leg K]] (--t0 DAA
                   --price KAS | --feed-log FILE | --next-grid LOG[,LOG]) [--force]   the side's key states that it
                   withdraws a gain above its withdrawal floor (0.1 KAS at the least); refused before the side
                   cooldown. With --cut, a part
                   (docs/DESIGN-LAYOUT-W3.md 3.1): leg K (1 unless said) cut by UNITS (1 to all less one), the cut
                   written in row K, every leg entered again at its price, both counter margins scaled to the
                   notional that stays; the amount nothing (--amount 0) or up to what is above the side's floor on
                   what stays; it ends the side's own exit ticket, the other side's standing
  position close   --position FILE --side a|b (--t0 DAA --price KAS | --feed-log FILE | --next-grid LOG[,LOG])
                   [--force]   the side's key closes the position alone at the price stated; each side is paid its
                   due once it is applied.
                   [--leg K | --market MARKET [--take KAS]]   a LEG OUT (docs/DESIGN-LEG-OUT.md) of a position of
                   several legs: the side's own withdrawal that takes that leg out whole at its price, the position
                   going on with the others, each entered again at its price; both counter margins and the other
                   side's margin scaled to the notional that stays, the rest of that margin paid to it; --take KAS
                   out of the side's margin (by default all above its floor on what stays, nothing below 0.1 KAS);
                   refused where either side stands below its line, and it ends the side's own tickets
  position liquidate --position FILE --side a|b (--t0 DAA (--price KAS | --prices X,Y,...) | --feed-log FILE
                   | --next-grid LOG[,LOG]) [--leg K | --whole] [--force]
                   the OTHER side's key, the side below its maintenance margin less the tolerance: by default a STEP
                   (docs/DESIGN-LAYOUT-W3.md 2), the least cut of one leg that leaves the side at its floor on what
                   stays, the fee the liquidation rate of the cut (0.0196 KAS at the least, the whole's at the most)
                   and your margin on the cut paid to you, the position going on, your next step from t0 + 701; the
                   whole where no step restores (or the least fee reaches the whole's). --leg K steps leg K; --whole
                   ends the position, refused where a step of any leg restores (its end is answered WRONG). Behind a
                   reserve the same, of one leg or of two to four of as many markets (0.0368 KAS at the least)
  (A --price of these three is held to the feed's last reading (--feed-log FILE): further than the position's
    tolerance from it, or with no reading to hold it to, it is refused unless --force. Each is of a time of the
    members' price grid, a multiple of 100 DAA (a --t0 off it is refused; with --feed-log, the last reading on it no
    older than the max delay less 60 DAA, else the next). With a node, a feed whose newest reading is more than 80 DAA
    old is waited for, two of its intervals at the most, then refused (is it running?). A position of several
    markets takes a --price a market and no --feed-log; --t0 DAA --prices X,Y,... states a price a leg instead (two legs
    of one market may say two prices, each moved against its stater by its own leg's direction: review IR22-5), held
    to nothing, so with --force. Sent with --submit and a node, each is waited for until its
    time and max delay, and killed where it has not landed by then (a coin of its funding spent back: `statement
    kill`); --no-wait waits for neither: an old reading is refused at once, and a statement sent is not waited for)
  (--next-grid FEED-LOG[,FEED-LOG...] in place of --t0 and --price (--prices, --feed-log), with --node URL: a statement
    of these three, of `position exit` (your own close, a part, a ticket executed) and of `position mark`, of the NEXT
    reading of the grid, its work done before that reading. The node's connection is opened and kept, and what the
    statement reads at it is read ahead (the outputs of the files it is given, the funder's coins unless --funding,
    the copies of its script unless --script, the fee estimate unless --fee-rate; a change of an output notified
    before the statement reads it drops that read; which of several copies a transaction waiting at the node spends
    is asked at the moment); then each log (`tools/feed --tick`) is read as it grows until it shows a new reading of a
    time of the grid, the same time in every log, and the statement is of that time at those readings, built, signed
    and sent at once over that connection; the seconds from the reading's appearance to the node's acceptance are
    said. A price so given is the feed's own, held to nothing more. One log a market, in the order the position's legs
    first name their markets (one log for a position of one market); no new reading in 35 s: refused, nothing sent.
    docs/LIVE-38.md, 3 and 5: by hand, the connection alone took four to eight of the ten seconds a statement has)
  statement dispute --statement FILE (--point N | --price KAS [--epoch-table FILE] | --price-note FILE) [--force]
                   [--lib GENESIS-tx.json --registry REGISTRY-tx.json: asked of a key that is no side of the position]
                   a bond as large as the stater's; or the first point wrong at the price (held to the reading, or to
                   the statement's own price, unless --force), judged one-sided: within the tolerance against the
                   stater, within the committee's spread in its favour (that of --epoch-table, or the price and spread
                   of --price-note; else the most a citation may carry, a quarter of the tolerance)
  statement answer --statement FILE [--at N] [--price-note FILE --node URL]   the end, a row, or a price with a
                   citation of a price note: the point disputed, or at once any other that is WRONG (--at N); RIGHT no
                   sooner than 1,200 DAA after the dispute
  statement apply  --statement FILE   applied after its dispute period
  statement void   --statement FILE   a statement that landed outside its max delay
  statement lapse  --statement FILE   a disputed point nobody answered (both bonds back)
  statement dismiss --statement FILE   a dispute that came too late
  position hand-over --position FILE --side a|b --to KEY [--price KAS] [--partial FILE]   the side's key and the
                   newcomer sign (the newcomer funds and pays the leaver); the side that stays is not asked. The
                   newcomer without the leaver's key gives --lib and --registry, --committee FILE and the market's
                   price, --mark KAS a market or --feed-log FILE (--force passes the price, not the committee). With
                   --partial the newcomer signs first, and the leaver lands it: `kpf key sign --tx FILE --lib GENESIS
                   --key LEAVER --price KAS --node URL --submit` (refused where the leaver is paid less than its
                   price). A side is handed over from its side cooldown, which no deposit moves
  executor run     (--position FILE | --statement FILE) (--price KAS | --feed-log FILE) [--jobs keep,watch] [--force]
                   one pass over one position or statement: what stands on it, judged at the price, and what the
                   funder's tool sends of it (keep: apply; watch: dispute, answer). A --price further than the
                   tolerance from the reading, or from the statement's own price, is refused unless --force; the
                   job dispute asks --feed-log
  executor run     --dir DIR --jobs merge,net [--keys K,K] [--merge-script FILE] [--net-script FILE]
                   [--price KAS | --feed-log FILE] [--withdraw-surplus [--t0 DAA] [--withdraw-script FILE]]   one pass
                   over the funder's positions in DIR (the loop below runs the two on its own by default, without these
                   flags and never withdrawing a surplus): two of one counterparty merged, else two legs of one market
                   netted (opposite directions first), by nobody's signature, or by the funder's key alone where the
                   other side stated; one transaction a pass (and the withdrawal of --withdraw-surplus)
  executor run     --dir DIR (--keys KEY[,KEY] | --watch-for KEY[,KEY]) [--jobs keep,watch,liquidate,merge,net,offers,take,exits,settle,close-both,days,sort,no-price,freeze,void,thaw,charge,decide,deposit-token]
                   --feed-log MARKET=FILE [...] [--bond-max KAS] [--coins N] [--margin-bps 16] [--reoffer] [--take-budget KAS]
                   [--signed-prices DIR] [--epoch-table FILE [...]] [--committee R.json] [--exit E.json] [--exit-bonds KAS]
                   [--pay-bps 5] [--withdraw-surplus] [--withdraw-first] [--no-price-after 36000] [--judge-stake FILE...]
                   [--answer-max KAS] [--accept-token TOKEN=CAP:HAIRCUT:DEPTH[:SCALE] ...]
                   [--resume FILE] [--loop 2 | --listen [--resync-daa N]] [--rounds N] [--begin-from DIR]
                   [--scripts DIR] [--anchor FILE | --registry REGISTRY-tx.json] [--sync-dir DIR
                   --sync-registry REGISTRY-tx.json --lib GENESIS-tx.json [--from-now]]
                   the watch's loop over the keys' positions in DIR
                   (docs/DESIGN-STEP3-OFFERED.md 3); it never exits. The hold (docs/DESIGN-STAKE-CAP.md 8; jobs
                   freeze, void, thaw, charge and decide, on by default): a statement that stands again on your
                   position, the other side's and judged WRONG at the feed, frozen at once with F of its bond, its
                   committee and market marked \"lie seen\" (no liquidation of the loop's there for a day); the members
                   whose signed price of it lies beyond the feed charged, the heaviest first, each only where a free
                   judge stake the loop holds (a --judge-stake FILE, or one its pools paid back) aged and at least
                   what the member joined with is left to contest it, the others said, one that left or was slashed
                   in its exit; each contested with its stake, or followed where another contested it first, raised on
                   NO where it was answered on YES and your own feed still says it was a lie (at most --answer-max KAS,
                   500, of judge stake that has not come back in thirty days), sent again where the node dropped it,
                   decided after its round and settled (a struck committee writes the record of the refuted price), the pool
                   paying the loop's receipts back as free stakes and closed; a frozen statement voided beside a
                   record of the folder or of the chain, or thawed thirty days after its freeze. A round: the other side's wrong statements
                   disputed, each on the change of the one before, an end or a row answered chained on its dispute; a
                   shield answered and the lie disputed; disputes of its keys' statements answered; statements that stood applied (the
                   counterparty's too), late ones voided, unanswered points lapsed, late disputes dismissed; then
                   liquidate (a position of several markets too, at a price a market of one grid time, each row moved
                   against you by its own leg's direction: review IR22-1, IR22-5), and its own notes cancelled at
                   expiry or placed again (--reoffer); every job that runs as a command funded from one coin of the
                   round, chained on the change of the send before, and recorded with the loop's own sends, so that
                   no two sends of the loop collide (review IR22-2); the
                   exit's tickets (job exits, on by default, a delegate's loop's too: any
                   key's ticket whose trigger holds at the market's newest reading executed through it (the side's
                   close of `position exit` of a ticket), the funder the stater and paid the ticket's fee when the
                   close is applied, or, where the funder is a side's key of the position, the loop's own key of no
                   side (DIR/executor.key.json, drawn once), its bond and fee moved to the funder after the apply
                   (review IR22-3): another
                   key's at the line, half the tolerance past its level, once the reading is past the level by that
                   less the spread a stater is held to and 5 basis points, within --exit-bonds KAS of bonds staked at
                   once, its exits not yet applied counted (20 unless said; the room past the level less the width of
                   the members' prices the loop holds of that time: review IR22-7); yours through the ticket the same
                   way, by a key of no side (a part by your own key would write your side's time and hold your stop on
                   what stays for 2,601 DAA: review IR22-3), else by your own close where the level crossed keeps
                   nothing; an execution of your own ticket by another key disputed only where proved WRONG (review
                   IR22-7); in one transaction each (KpfOfferPlaceBilateral.replace, three in and
                   three out): every dead ticket of yours spent at once, its coins moved into the ticket of a side of
                   yours with none at the levels DIR/exits.json keeps for its market and direction, or back to you
                   (one ticket a market: on a position of several markets each market's leg its own, at that market's
                   levels, each firing at its own market's price; a part through one leaves the others standing);
                   a ticket a week from ninety idle days written again; the sides still with none given one by
                   placeMany, as many a transaction as a block's storage mass takes (nine at 1 KAS); a ticket that fits
                   the position a standing statement binds kept; a side's ticket renewed three times in a row at the
                   most, then an alarm; an alarm while the library holds fewer than four copies of the exit's three or of the three applies (review IR22-6);
                   one ticket a position: of the twins a sort's split leaves, the one a ticket does not cover given its
                   own, and a ticket executed on the next twin where the first is closing);
                   the
                   exposure rule's taker (job take, on by default where the loop holds the keys: an order behind a reserve
                   a key faces, with a fee or not, judged by its price and a day of its fee together (what its side pays
                   the taker, or less what the taker pays it) against its feed's newest reading no older than 150 DAA (or
                   the committee's note of that time), worth more than the tolerance and --margin-bps, is taken; one not
                   worth it is passed over and said: a crossing order of that key placed 100 DAA before the rest's end,
                   at the order's own limit (the price every match of it writes), in the most units within --take-budget
                   KAS (one budget for every take not closed: counter margin, bond and what it brings into the reserve;
                   100 unless said, 0 none; never the coins the watched disputes may ask); cancelled once the order is no
                   longer worth taking; the match sent at the rest's end and again 20 DAA on, what it took said, and the
                   position closed at the next time of the grid, a day on where its fee is paid to the taker; each reserve's market it holds no feed of named; docs/RESEARCH-RESERVE-EXPOSURE.md;
                   a writer's order of a series' book behind a reserve is valued instead, by [--vol-log MARKET=FILE]:
                   the options' lines, docs/DESIGN-OPTIONS.md, As built, O3c);
                   the settle (job settle, on by default where the loop holds the keys: a key's side in a position of
                   one leg whose holding fee the reserve behind the other side pays marks it once the fee's clock is 25
                   days old, at its feed's newest grid reading moved against it by the spread, settling only, or taking
                   its gain out, 0.1 KAS at the least, where its gain is below the least a settle takes; an alarm, with
                   the day the thirty days that reserve holds run out, where it cannot; docs/DESIGN-MARK-LIVE.md 3.8;
                   a part of the counterparty's pays the key's side its margin on the cut units itself, review IR19-2);
                   the counterparty's close by both (job close-both, off unless named: the latest partial close by
                   both the other side's `position exit --ask-counterparty` carried on chain, read from its key's
                   coins with --node, and from DIR's files, signed last and landed where it pays your side at least
                   its due at the feed's newest reading and --pay-bps of the notional more, 5 unless said; never where a
                   reserve would owe a gain at that reading; a partial whose coin a later one's carrier spent not
                   signed); the merge and the net (jobs merge and net, on by default where the loop holds the keys, a
                   delegate's only where --jobs names them, and off where --jobs names neither: the round's last duty,
                   one transaction, beside the round's other sends on a coin of its own and never on a position a send
                   of the loop's own or an out of the sort holds (review IR22-2): your positions with one counterparty made
                   one, by nobody's signature or by your key alone where the other side stated, funded from one coin of
                   the funder's (the smallest that landed late enough); positions of any markets (the job exits keeps one
                   ticket a market, each on its market's leg, and places again those a merge ends; the loop liquidates
                   such a position at a price a market: review IR22-1); not a merge that would end a ticket of yours
                   the loop would not place again (no levels of its market kept in DIR/exits.json, a time, or the job
                   exits off: its leg would have no stop); no merge across markets where a stop or a take of yours
                   (a ticket, or the levels kept in DIR/exits.json) or a ticket of the counterparty's keeps nothing on
                   either position (it closes the whole position, and merged would close the other market's legs too:
                   the loop does not change what a stop does; one market merges as before; not held in a library that
                   takes a leg out, docs/DESIGN-LEG-OUT.md, where such a stop takes its own market's leg out); not a position whose side a note of yours offers; not a merge that lifts a bond above
                   --bond-max where it is said; positions facing one reserve too (with one side behind: by the same
                   guards, only into a position of one leg a market and four at the most, which a mark, a part and a
                   step still take, so that two legs of one market are merged only where the job net is named, and then
                   set off; a market-only position only within its market); a net, where not named, only
                   one that moves no fee and leaves no surplus, legs of one direction combined or two that are all the
                   position has set off, and named in --jobs also a set-off that leaves the position smaller, whose
                   surplus only your own withdrawal takes out (review T32-5), and a position with a holding fee; each
                   ends the exit tickets of the positions it takes, which the loop places again); the sort (job sort, off unless named: where a key of yours is long against one participant
                   and short against another in DIR's positions of both margins in the position, one out a round,
                   `position out` at the market's newest grid reading where both of your lines stand above their
                   lines there, signed to send at once, and kept until it lands: one that has not by its reading's time
                   and max delay while both positions stand is killed, its coin spent to your own key, and the pair
                   sorted again once the kill lands; with --withdraw-first each such position you never stated
                   on withdrawn to its floor first where that frees 0.1 KAS or more); a side's time past what a statement of the present writes said as a LOCK every round;
                   token positions (docs/DESIGN-TOKEN-LIVE.md, step T1): their statements judged, disputed, answered,
                   lapsed, applied and voided as any, a shield answered and the lie disputed, the token's price at the
                   committee's price of the token's market the loop holds, else at the token's log (--feed-log
                   TOKEN-MARKET=FILE, `tools/feed/kob_token.py`) held to the cap; with liquidate, the other side
                   liquidated whole, its token counted at that log's reading of the market's grid time; their vault
                   notes paid, the vault and its tokens read from DIR; a ticket on one executed past its line with
                   the token at its log's reading of that time;
                   the other side's deposit of tokens (job deposit-token, off unless named, with --accept-token: the
                   token's id, the most KAS a unit counts, the least haircut in basis points, the most KAS its market
                   pays for the units, and the units its price is of, 1): what
                   `position deposit-token --ask-counterparty` carried on chain, or a file of it in DIR, signed last and landed within one of
                   the terms named; any other left in DIR and said once;
                   the jobs liquidate and days are on by default where the loop holds a watched key: the other side
                   of a position of yours stepped or liquidated, by your key alone (never a position of strangers; a
                   loop given no key of --keys leaves it out and says so), and the day's duties of options, whose
                   note keeps 1 KAS for good;
                   and the alarms. A price is judged by the feed of its market at the statement's own grid time, disputed
                   beyond the tolerance and --margin-bps alone; a dispute answered right is said until its statement
                   leaves the folder, a verdict of its lie, or a day, and stops nothing (--resume FILE ends what is said
                   of that position). --watch-for: a delegate with no key of the participant's, which never
                   liquidates, offers, sets off, takes or marks. With --node it reads the chain each round through the
                   node's covenant index, its place in DIR/watch-place.json, as `registry sync` reads (what a
                   reorganization takes out undone to DIR/undone and read again from the new chain; a lie is disputed
                   as soon as it is read, settled or not; --from-now begins its reading at the present); without, the
                   folder alone, one round unless
                   --rounds. --listen: one connection, subscribed to the DAA score and to the
                   outputs of the watched objects and the funder; a round where one changes, where the score reaches
                   a time the folder waits for, where a file is written into DIR, and --resync-daa DAA after the
                   last round that read the chain (a third of the shortest dispute period watched at the most, 600
                   at the most where none is shorter; a larger one refused unless --force); a duty that failed is
                   tried again 5 DAA on, the pause doubling to 40; nothing asked between rounds; the load's line in
                   DIR/node-load.txt. --sync-dir: the registry's folder kept as `registry sync` keeps it, on the same
                   connection (a bilateral registry's; that of the default library, the 171-byte family's, is refused):
                   the keys' positions it learns from the chain, a match's or a taking's, are watched from the next
                   round on, and the markets of --feed-log MARKET=FILE named by their files give its orders their
                   terms. What that folder owes
                   (what landed after its reading, a spender not read yet, an output not rebuilt) is an alarm every
                   round, and what landed after its reading is read on in a round soon, the pause doubling from 5 to
                   40 DAA. Its liquidations are not waited for: a later round kills one that did not land.
                   Docs/DESIGN-IR-CORRECTIONS.md, the tool's corrections: the 249 form's lies are read from the chain
                   with no --sync-dir; a claimant's loop with --sync-dir watches, closes and judges a called reserve's
                   other positions and applies their notes; the disputes of a round go each on the change of the one
                   before, the largest bond first; a copy held by a waiting transaction is met by another copy or a
                   replacement at the node's estimate, never waited for; the walk of the chain reads a statement's
                   or a dispute's copies first and is bounded while a spender is unread; a dismissal is an alarm,
                   never a stop; another's statement is applied at a time of the loop's own drawing within a period
                   after; a late statement of the 249 form voided; its funder's statements answered (an end, a row,
                   a price by the committee's price note it writes from the members' signed prices of --signed-prices
                   DIR on --epoch-table FILE, cited once in a block); a price judged one-sided (in the stater's favour
                   beyond the citation's most spread and --margin-bps), its own ends stated at the reading moved 16
                   basis points against their stater. --bond-max bounds a price point's dispute alone (an end or a row
                   is disputed whatever its bond); without it, the largest bond a statement on what it watches can
                   carry, counted each round.
                   Form P (docs/RESEARCH-COMMITTEE-ONCHAIN.md, section 9): where no --signed-prices DIR is given, the
                   members' posts of each price disputed in the folder are read at the node (waiting, and in the chain
                   from the price's time on, each transaction asked by its landing), held to the epoch table of their
                   time (an --epoch-table FILE, or a table of the committee followed on chain under its id from the
                   files given or its record, DIR/committee-ID16.json), and the note is written from them; a statement carries the position's legs
                   in its own payload and a dispute of a price writes the hint kpf-ask-1 and the legs in its own (the
                   members hold them to the statement's own transaction, never trusting a hint); two prices of one key
                   read are proof (DIR/proof-*.json),
                   and with --committee R.json (or --exit E.json of that key) the loop sends `member forfeit`, once.
                   The tool's open items (docs/DESIGN-IR-CORRECTIONS.md): a price is judged at the committee's price
                   of its time where the loop holds it (a price note in DIR, or the members' signed prices of
                   --signed-prices on --epoch-table), exactly as its citation answers; where it holds none, at the
                   feed, and a wrong price inside the loop's band (beyond the committee's spread, within the most
                   spread a citation carries and --margin-bps, in the stater's favour) is said, not disputed. A
                   disputed price is answered on both forms with the committee's price note it cites or writes: WRONG
                   where the statement is another's, RIGHT where the dispute is none of the loop's own and the
                   statement is its own or right whole (the other side's own key holding the position off; an end or
                   a row likewise). A point nobody answered is lapsed in the round it may be (decision 260 of
                   docs/DESIGN-STAKE-CAP.md), neither while a transaction waiting at the node spends it
  position merge   --position FILE --with FILE [--alone | --both [--partial FILE]]   anyone: two positions of the
                   same two keys (one market, or both marked) made one at the first's place, legs side by side,
                   margins and counter margins summed, no price; nobody signs where neither side ever stated on them;
                   where one did, the other side's key alone (--alone: yours, your own side cooldown nothing or
                   even) or both keys (--both). Unless both sign, two max delays after each position landed
  position out     --long FILE --short FILE --price KAS [--script FILE]   your key in the middle of two positions
                   of both margins in the position, one leg each, of one market and terms: long against one
                   participant in --long, short against another in --short; the two face each other after it
                   (KpfBiOut: docs/DESIGN-SORT-LIVE.md, its As built of S1). The smaller is re-paired whole; what stays of
                   the larger stays yours with its counterparty. No price is read: each counterparty's new one holds
                   at least what you held against it (the pot rule), and each position rested a minute. Refused where
                   your line in either stands below its maintenance less the tolerance at --price. Funded and signed
                   by your key over the whole: a signed out is an option on your limit until it lands, so it is
                   signed to send (--submit)
  leg net          --position FILE [--legs I,J] [--alone | --both [--partial FILE]] [--price KAS | --feed-log FILE]
                   [--withdraw-surplus [--t0 DAA] [--withdraw-script FILE] [--force]]   anyone: two legs of one market
                   netted (the counter margins scaled down by what cancels) or combined; two that cancel whole end the
                   position; who signs as for `position merge`. After a netting each side's surplus at the price is
                   offered; --withdraw-surplus withdraws the funder's side's in the same pass (held as `position
                   withdraw` is). A position with a holding fee is netted by KpfBiNetHoldingFee (docs/DESIGN-
                   SWITCHES.md, its last section): two fee legs pay the earlier clock's fee to the later clock, two
                   of one direction keep the two days summed, two that cancel and owe each other a fee on balance pay
                   it to the coin's landing and are signed by the side it is paid to (--alone or --both); each sum is
                   rounded against its payer unless its payee signs; no --withdraw-surplus
  key sign         --tx PARTIAL.json --key YOURS --lib GENESIS-tx.json [--price KAS] [--least-margin KAS]
                   [--agree-merge] [--token ID --cap KAS --haircut BP --depth KAS [--scale N]] [--spend KAS]
                   [--registry REGISTRY-tx.json] --node URL
                   (--submit | --out NEXT.json)   a transaction another wrote and signed (`--partial FILE` of a
                   hand-over, a merge, a net, a deposit of tokens, a taking from a leaver behind, an option closed by
                   both): every input looked up at the node, what it does to you said in plain words, and nothing signed
                   that is not within your terms (whoever takes a side or pays reads the registry too: --registry): --price the least you are paid for a side you leave or an option you
                   end; --least-margin what a newcomer brings where the side against you changes what backs it;
                   --agree-merge two positions of yours facing a reserve made one; --token, --cap, --haircut and --depth
                   the token you take as a margin against you, the most a unit counts, the least taken off, the most its
                   market pays for the units; --spend the most it takes of your own coins (nothing unless said)
  offer place      --position FILE --price KAS [--to KEY] [--gift KAS] [--expiry DAA | --days N] [--offer-coins KAS]
                   (--anchor FILE --registry REGISTRY-tx.json | --registry REGISTRY-tx.json --node URL) [--dir DIR]
                   [--committee FILE [--judge-stake FILE]] [--small] [--force]   your side offered by a note beside the
                   position, which it does not spend (a note of your side that stands in --dir is cancelled first):
                   whoever pays it takes the side by its own signature, the side that stays not asked. You are paid the
                   price, the margin added to your side after the offer and the note's coins less the gift (--gift:
                   what the taker keeps of them). Expiry one hour unless said (soft: taken until somebody refunds it).
                   Refused before your side's cooldown, of a broken position, and (unless --force) with a max delay
                   below 50 DAA or, in --dir, a resting order of your key or positions that merge first
  offer take       --offer FILE --position FILE --lib GENESIS-tx.json --registry REGISTRY-tx.json [--delta KAS] --committee FILE [--dir DIR] [--judge-stake FILE]
                   (--price KAS | --feed-log FILE) [--force]   the funder takes the side and adds --delta to its
                   margin; it alone signs. What stands under a committee counts the --delta (review T34-4).
                   Refused with no way to force it: a broken position, a max delay below 50 DAA, a committee of a leg
                   not given or below the line (what stands under it in --dir passes half the least stake of a
                   quorum). Refused unless --force: the side with its delta below its maintenance and the tolerance at
                   the price, or at a grid time of the feed's last max delay or its present
  offer cancel     --offer FILE   its leaver ends the note: all it holds back
  offer refund     --offer FILE   anyone ends a note after its expiry: all it holds back to the leaver but 0.1 KAS,
                   the sender's
  book             --form bilateral --dir DIR --market M.json [--committee FILE] [--price KAS]   the offered sides
                   and the orders of a folder alone (the one book, narrowed), best first, each expiry marked soft; an
                   offered side of one leg at its effective entry (the entry and what is paid beyond the margin, a
                   unit); not ranked: one whose committee is below the line or not given, or of a max delay below 50 DAA
  LIMITS, told before every entry of this form is signed (order place, buy, sell, offer take, position hand-over;
                   docs/DESIGN-IR-CORRECTIONS.md, \"As built, the tool's open items\"): prices are checked only where
                   the committee signs (a price disputed and not answered lapses, both bonds back). The bond rate r
                   (--bond-bps) sets where a lie breaks even: it loses on average only where it is caught and answered
                   more than 1/(1 + 2r) of the time (0.833 at 1,000 basis points, 0.980 at 100, 0.9998 at 1). A loop
                   that holds no committee's price of a time disputes a price in the stater's favour only beyond the
                   most spread a citation carries and its margin (28 basis points at a tolerance of 50), against it
                   beyond the tolerance and its margin (66): a wrong price inside stands unless disputed by hand. A
                   loop lapses an unanswered point in the round it may be. A watch's funder holds the bonds of a
                   lie on every position it watches at once
";

/// The commands here that send one transaction: sent again where the node refused it for an output another
/// transaction spent, and this try sent nothing (`run`, docs 15.20). `library create --form bilateral` sends two.
pub const AGAIN: [&str; 17] = ["order place", "order match", "order cancel", "order refund", "position deposit", "position withdraw", "position close", "position liquidate", "statement dispute", "statement answer", "statement apply", "statement void", "statement lapse", "statement dismiss", "position merge", "leg net", "offer refund"];

/// The least the tool writes under an id (docs 15.21), unless `--small`.
pub(crate) const TOOL_MIN: i64 = 500_000_000;

/// The options of a command, and its network: testnet-10 alone where a node is named or a transaction sent (the
/// paper's section 11). No file is written partly signed but a hand-over's: both keys are given here.
pub(crate) fn opts(a: &Args, extra: &[&str]) -> R<Network> {
    opts_with(a, extra, false)
}

fn opts_with(a: &Args, extra: &[&str], partial: bool) -> R<Network> {
    if a.has("partial") && !partial {
        return Err("this bilateral transaction is not written partly signed: give both keys here (--key twice). A hand-over is (position hand-over --partial)".into());
    }
    only(a, extra)?;
    let said = a.get("network").unwrap_or("testnet-10");
    match Network::parse(said) {
        Ok(Network::Testnet10) => Ok(Network::Testnet10),
        Err(x) if a.has("submit") || a.has("node") => Err(format!("REFUSED: bilateral positions are sent to testnet-10 alone (docs/DESIGN-BILATERAL-STEP1.md 11), never to `{said}`: {x}")),
        Err(x) => Err(x.to_string()),
    }
}

/// The terms every order of a market's one book hashes (docs/DESIGN-ONE-BOOK.md): the 201 bytes. The fee is each
/// order's own number, not its terms'.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Book {
    pub(crate) terms: BilateralTerms,
}

impl Book {
    pub(crate) fn of(terms: BilateralTerms) -> Book {
        Book { terms }
    }
    pub(crate) fn bytes(&self) -> Vec<u8> {
        self.terms.bytes()
    }
    pub(crate) fn hash(&self) -> [u8; 32] {
        blake2b(&self.bytes())
    }
    /// 201 bytes. The 210 of a fee book of a library written before 8 December 2026 are refused, said.
    pub(crate) fn read(b: &[u8]) -> kpf_protocol::error::Result<Book> {
        if b.len() == 210 {
            return Err(kpf_protocol::error::Error::Decode("the terms of a fee book (210 bytes), of a library written before 8 December 2026: one book a market now, every order of the 201 bytes and its own fee (docs/DESIGN-ONE-BOOK.md, 9)".into()));
        }
        BilateralTerms::from_bytes(b).map(Book::of)
    }
}

/// What the line of a resting order whose number is `fee` (what its side pays a day) asks of whoever takes it, in
/// hundredths of a basis point (below zero: what the taker is paid): its number turned (docs/DESIGN-ONE-BOOK.md, 6).
pub(crate) fn taker_pays(fee: i64) -> i64 {
    -fee
}

/// The note a market file that names fee books is given: one book a market, and `fee_book_bps` is read no more (the
/// market's id never hashed it; docs/DESIGN-ONE-BOOK.md, 9).
pub(crate) fn fee_books_note(path: &str) -> Option<String> {
    read_json(path).ok()?.get("fee_book_bps").map(|_| format!("{path} names fee books (`fee_book_bps`): it is read no more, one book a market (docs/DESIGN-ONE-BOOK.md): every order carries its own fee"))
}

/// The holding fee of a position's legs said in words, one line a fee leg: its fee a unit a day, who pays, its clock;
/// with the present `now`, what is owed to it, the ticks of the thousand days left, and at a constant price the days
/// before the payer stands at its maintenance less the tolerance (B.2, B.3).
pub(crate) fn fee_lines(x: &Bilateral, now: Option<i64>) -> Vec<String> {
    let mut v = vec![];
    for (i, l) in x.legs.iter().enumerate() {
        let Some(f) = x.fee_of(i) else { continue };
        let a_pays = f.a_pays(l);
        let day = f.day(l);
        let bps = if l.entry > 0 { fmt_units(f.fee.unsigned_abs() as i128 * 1_000_000 / l.entry as i128, 100) } else { "?".into() };
        let mut line = format!("  leg {}: a holding fee of {} sompi a unit a day ({bps} bp of its entry), {} KAS a day: {} pays {} (the long pays where the fee is above zero, the short where it is below); counted from DAA {}", i + 1, f.fee.abs(), fmt_kas(day as i128), if a_pays { "A" } else { "B" }, if a_pays { "B" } else { "A" }, f.from);
        if let Some(t) = now {
            let (owed, _) = f.paid_to(l, t);
            let left = kpf_protocol::bilateral::FEE_TICKS_MAX - f.ticks(t);
            line.push_str(&format!("; owed to DAA {t}: {} KAS; {} of the thousand days left before what is older is forgiven at a close", fmt_kas(owed as i128), left / 1_000));
        }
        let payer_margin = if a_pays { x.a_margin } else { x.b_margin };
        let w = kpf_protocol::bilateral::worth(l.size, l.entry, l.scale);
        let line_at = (w as i128 * (x.t.mmr_bps - x.t.g_bps).max(0) as i128 / 10_000) as i64;
        if day > 0 && payer_margin > line_at {
            line.push_str(&format!("; at its entry's price the payer's margin stands above its maintenance less the tolerance for {} days", (payer_margin - line_at) / day));
        }
        v.push(line);
    }
    v
}

/// The library `--lib` names: the file of its genesis (`library create --form bilateral` writes it: `<txid>-tx.json`), read
/// and held to every script of the live library (`bilateral_lib_names`) and nothing else under its id
/// (`bilateral_lib_check`), or a bare id with `--lib-unchecked` alone.
pub(crate) fn lib_of(a: &Args) -> R<[u8; 32]> {
    let v = a.need("lib")?;
    if v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit()) {
        if !a.has("lib-unchecked") {
            return Err("REFUSED: --lib is a bare id, and a library is safe only if its genesis wrote nothing but the scripts. Give the file of its genesis transaction (--lib <txid>-tx.json), which is checked, or --lib-unchecked if you checked it yourself".into());
        }
        println!("WARNING: the library's genesis was NOT checked (--lib-unchecked)");
        return hex32(v).map_err(e);
    }
    let tx = tx_file(v)?;
    let id = tb::bilateral_lib_check(&tx).map_err(|x| format!("{v}: {x}"))?;
    let made = tb::bilateral_lib_scripts(&tx, 0);
    println!("library {}: its genesis writes the {} scripts of a library with bilateral positions and nothing else under its id", to_hex(&id), made.iter().map(|s| s.s).collect::<std::collections::BTreeSet<_>>().len());
    Ok(id)
}

/// The market an order's or a reserve's coins are put under (review A24D-6, decision 445): its file must show how its
/// committee began (`ccmds::checked_market`: a committee that did not begin empty can hold forged epoch tables, and
/// whoever forged them makes its prices); taken without with `--market-unchecked`.
pub(crate) fn market_for_money(a: &Args) -> R<()> {
    let path = a.need("market")?;
    match crate::ccmds::checked_market(path) {
        Ok(_) => Ok(()),
        Err(x) if a.has("market-unchecked") => {
            // (A file that is no market's at all is refused either way.)
            crate::ccmds::cmarket_from(path)?;
            println!("WARNING: {} (--market-unchecked)", x.trim_start_matches("REFUSED: "));
            Ok(())
        }
        Err(x) => Err(format!("{x}. Your coins would be judged by its prices: take the market's file from whoever you trust, or --market-unchecked if you checked its committee yourself. Nothing is sent")),
    }
}

/// What a builder returns of a transaction it built: the transaction alone, or first of what it says besides.
pub(crate) trait Built {
    fn built(&self) -> &OBuilt;
}
impl Built for OBuilt {
    fn built(&self) -> &OBuilt {
        self
    }
}
impl<A> Built for (OBuilt, A) {
    fn built(&self) -> &OBuilt {
        &self.0
    }
}
impl<A, B> Built for (OBuilt, A, B) {
    fn built(&self) -> &OBuilt {
        &self.0
    }
}
impl<A, B, C> Built for (OBuilt, A, B, C) {
    fn built(&self) -> &OBuilt {
        &self.0
    }
}
impl<T: Built> Built for Option<T> {
    fn built(&self) -> &OBuilt {
        self.as_ref().expect("a transaction is built, or the command is refused before").built()
    }
}

/// The part of `source` a call runs (docs/DESIGN-SPLIT.md): the call built once on a copy named by the source, which a
/// builder takes as a copy of whichever part its arguments are, and what it built read back. Nothing of it is sent.
pub(crate) fn part_run<T: Built>(lib: &[u8; 32], source: &'static str, call: impl Fn(&LibScript) -> kpf_protocol::error::Result<T>) -> R<&'static str> {
    part_of_built(source, &call(&no_copy(source, Some(lib))).map_err(e)?)
}

/// A copy named by `source` that stands nowhere: of the library `lib`, what a call is built on to see which part it runs;
/// of none, what no builder takes.
fn no_copy(source: &'static str, lib: Option<&[u8; 32]>) -> LibScript {
    OLive { s: source, value: tb::bilateral_lib_copy_least(1), id: lib.map(|l| kaspa_consensus_core::Hash::from_bytes(*l)), op: TransactionOutpoint { transaction_id: Default::default(), index: u32::MAX }, daa: 0 }
}

fn part_of_built<T: Built>(source: &'static str, t: &T) -> R<&'static str> {
    copies_spent(&t.built().tx).into_iter().chain(copies_planned(t.built())).find(|n| kpf_protocol::split::whole_of(n) == source).ok_or_else(|| format!("the call runs no script of {source}"))
}

/// The scripts whose copies a transaction not signed yet spends, by the outputs it writes them again at.
fn copies_planned(b: &OBuilt) -> Vec<&'static str> {
    let names = tb::bilateral_lib_names();
    b.tx.outputs.iter().filter(|o| o.covenant.is_some()).filter_map(|o| names.iter().copied().find(|n| tb::bilateral_script_spk(n).is_ok_and(|s| s == o.script_public_key))).collect()
}

/// A copy of the part of `source` that the call runs (`part_run`), as `script_in` finds it. Where the builder refuses the
/// call, a copy of no library: the command's own call, right after, is refused the same, in the command's words.
pub(crate) fn part_in<T: Built>(a: &Args, lib: &[u8; 32], source: &'static str, node: &mut N, net: Network, call: impl Fn(&LibScript) -> kpf_protocol::error::Result<T>) -> R<LibScript> {
    match call(&no_copy(source, Some(lib))) {
        Ok(t) => script_in(a, lib, part_of_built(source, &t)?, node, net),
        Err(_) => Ok(no_copy(source, None)),
    }
}

/// The copies the transactions of one command spend one after the other: each found the first time it is asked for, and
/// after that as the transaction before left it (written again at its own index, in no block yet).
#[derive(Default)]
pub(crate) struct Copies(Vec<LibScript>);

impl Copies {
    pub(crate) fn copy(&mut self, a: &Args, lib: &[u8; 32], name: &'static str, node: &mut N, net: Network) -> R<LibScript> {
        if let Some(c) = self.0.iter().find(|c| c.s == name) {
            return Ok(c.clone());
        }
        let c = script_in(a, lib, name, node, net)?;
        self.0.push(c.clone());
        Ok(c)
    }
    /// The copies `tx` wrote again, taken from now on.
    pub(crate) fn sent(&mut self, tx: &Transaction) {
        for c in tb::bilateral_lib_scripts(tx, 0) {
            self.0.retain(|x| x.s != c.s);
            self.0.push(c);
        }
    }
}

/// The copy of `name` in the library `lib`: the file `--script`, or a copy found at the node.
pub(crate) fn script_in(a: &Args, lib: &[u8; 32], name: &'static str, node: &mut N, net: Network) -> R<LibScript> {
    script_in_as(a, lib, name, "script", node, net)
}

/// `script_in` of the copy the flag `flag` names (a second script of a command: `--settle-script` of a mark with both
/// sides behind, `--take-script` of a writer's order's match or end), or found at the node. With a node, a copy given
/// that the node does not hold gives way to one found there, said in one line, as an anchor does (live run 54, its third
/// finding: every use of a copy writes it again, so a copy's file is stale after the next use of it by anyone).
pub(crate) fn script_in_as(a: &Args, lib: &[u8; 32], name: &'static str, flag: &str, node: &mut N, net: Network) -> R<LibScript> {
    let Some(given) = a.get(flag) else { return script_at_node(lib, name, flag, node, net, "") };
    // (`--script FILE,FILE...`: a command that runs copies of several scripts one after the other is given one of each,
    // and each is known by its own bytes.)
    let path = match given.split(',').collect::<Vec<_>>().as_slice() {
        [one] => *one,
        many => match many.iter().copied().find(|p| read_json(p).ok().and_then(|v| ObjFile::from_json(&v).ok()).is_some_and(|f| tb::code_of(name).is_ok_and(|c| f.redeem == c))) {
            Some(p) => p,
            None if node.is_some() => return script_at_node(lib, name, flag, node, net, ""),
            None => return Err(format!("--{flag} gives no copy of {name} (this command's script)")),
        },
    };
    match script_file_in(path, flag, lib, name, node, net)? {
        Some(c) => Ok(c),
        None => {
            println!("--{flag} {path} is not at the node (spent, or not yet in a block: each use of a copy writes it again): another copy of {name} is looked for there");
            script_at_node(lib, name, flag, node, net, " in its place")
        }
    }
}

/// A copy of `name` in the library `lib` found at the node (`found`: none a transaction waiting there spends where
/// another is free), said with `said` after it.
fn script_at_node(lib: &[u8; 32], name: &'static str, flag: &str, node: &mut N, net: Network, said: &str) -> R<LibScript> {
    let code = tb::code_of(name).map_err(e)?.to_vec();
    let f = found(node, net, code, lib, &format!("copy of the script {name}"), flag)?;
    println!("script {name}: the copy at {}:{}, found at the node{said}", f.op.transaction_id, f.op.index);
    Ok(OLive { s: name, value: f.amount, id: Some(f.covenant_id), op: f.op, daa: f.daa.unwrap_or(0) })
}

/// The copy of `name` in the library `lib` that the file `path` (of `--{flag}`) gives, held to this tool's bytes and to
/// the library; with a node, as the node holds it. `None` where the node does not hold it (spent, or not yet in a
/// block): the caller looks for another (`script_in_as`, the loop's `quiet_copy`).
pub(crate) fn script_file_in(path: &str, flag: &str, lib: &[u8; 32], name: &'static str, node: &mut N, net: Network) -> R<Option<LibScript>> {
    let code = tb::code_of(name).map_err(e)?;
    let mut f = ObjFile::from_json(&read_json(path)?).map_err(|x| format!("{path}: {x}"))?;
    if f.redeem != code {
        return Err(format!("--{flag} is not a copy of {name} (this command's script) as this tool compiles it: a copy of another version's bytes is not taken, a library is operated only by the tool of its own scripts' bytes (review IR17-2)"));
    }
    // (With a node, its covenant id is the node's, whatever the file says.)
    if let Some(n) = node.as_mut() {
        if !at_node(n, &mut f, net)? {
            return Ok(None);
        }
    }
    if f.covenant_id.as_bytes() != *lib {
        return Err(format!("--{flag} is a copy in another library than the object's"));
    }
    Ok(Some(OLive { s: name, value: f.amount, id: Some(f.covenant_id), op: f.op, daa: f.daa.unwrap_or(0) }))
}

/// A bilateral object read from its file.
pub(crate) struct Loaded {
    pub(crate) f: ObjFile,
    pub(crate) lib: [u8; 32],
    pub(crate) obj: BilateralObj,
    pub(crate) v: Value,
}

/// The object of the file at `path`, its UTXO's facts from the node where one is named: held to the script its
/// output pays to, and to the least its state says (no script ties an object's value to its state: one that holds
/// less pays whoever claims first, up to what it holds).
pub(crate) fn load(path: &str, node: &mut N, net: Network) -> R<Loaded> {
    let v = read_json(path)?;
    let f = with_node_facts(ObjFile::from_json(&v).map_err(|x| format!("{path}: {x}"))?, node, net)?;
    let text = |k: &str| v.get(k).and_then(Value::as_str).ok_or_else(|| format!("{path}: no `{k}`: not the file of a bilateral object"));
    let obj = BilateralObj::decode(&from_hex(text("bilateral")?).map_err(e)?).map_err(|x| format!("{path}: {x}"))?;
    // (A ticket's file keeps its leg and keeps beside its note: docs/DESIGN-LAYOUT-W3.md, 4.2.)
    if let BilateralObj::Offer(o) = &obj {
        crate::exit_cmds::ticket_file_read(o, &v);
    }
    let lib = hex32(text("library")?).map_err(e)?;
    if pinned::kit().read(&f.redeem) != Some((lib, obj.hash())) {
        return Err(format!("{path}: the state in the file is not the one its script carries"));
    }
    let least = match &obj {
        BilateralObj::Order(o) => o.margin + o.tip,
        BilateralObj::Position(x) => x.pot(),
        BilateralObj::Anchor => ANCHOR_VALUE_MIN as i64,
        BilateralObj::Statement { st, .. } => st.held + st.bond,
        BilateralObj::Pointed { q, .. } => q.st.held + 2 * q.st.bond,
        BilateralObj::Offer(o) => o.least(),
        BilateralObj::Either(o) => o.least(),
        BilateralObj::NoPrice(o) => o.st.held + o.st.bond,
        BilateralObj::Frozen { of, f, .. } => of.stated().map(|st| st.held + st.bond + *f).unwrap_or(0),
    };
    if (f.amount as i64) < least {
        return Err(format!("{path}: REFUSED: the object holds {} KAS and its state says at least {}", fmt_kas(f.amount as i128), fmt_kas(least as i128)));
    }
    Ok(Loaded { f, lib, obj, v })
}

pub(crate) fn live<T>(l: &Loaded, s: T) -> OLive<T> {
    OLive { s, value: l.f.amount, id: (l.f.covenant_id != Hash::default()).then_some(l.f.covenant_id), op: l.f.op, daa: l.f.daa.unwrap_or(0) }
}

/// An order of a side in the position, of either file of it (`order place` writes a bilateral order's file, the loop's
/// take an order of tag 32's): the one state (docs/DESIGN-ONE-BOOK.md, 2).
pub(crate) fn side_order(obj: &BilateralObj) -> Option<BilateralOrder> {
    match obj {
        BilateralObj::Order(o) => Some(*o),
        BilateralObj::Either(kpf_protocol::either::EitherObj::Order(o)) => o.in_position(),
        _ => None,
    }
}

/// The order of the file at `path`, and its book: the 201 bytes of terms the file holds, or those
/// of its terms' hash that the folder of the file keeps (`terms/`, as `registry sync` writes it: an order read from the
/// chain shows its hash alone).
fn order_at(path: &str, node: &mut N, net: Network) -> R<(Loaded, BilateralOrder, Book)> {
    let l = load(path, node, net)?;
    let Some(o) = side_order(&l.obj) else { return Err(format!("{path} is an {}, not an order of a side in the position", l.obj.kind())) };
    if let Some(hex) = l.v.get("template").and_then(Value::as_str) {
        let tpl = Book::read(&from_hex(hex).map_err(e)?).map_err(|x| format!("{path}: {x}"))?;
        if tpl.hash() != o.tpl {
            return Err(format!("{path}: the terms are not the order's"));
        }
        return Ok((l, o, tpl));
    }
    let tpl = order_terms(&l, path, &[]).ok_or_else(|| format!("{path}: no `template`, and its folder keeps no terms of its hash: {}", unknown_terms_said(&o)))?;
    Ok((l, o, tpl))
}

/// The terms the folder `dir` keeps (`dir/terms/`, one file a terms' hash): 201 bytes (the 210 of a fee book of a
/// library written before 8 December 2026 are passed over).
pub(crate) fn terms_kept(dir: &Path) -> Vec<Book> {
    let Ok(rd) = std::fs::read_dir(dir.join("terms")) else { return vec![] };
    rd.flatten().filter_map(|x| x.path().to_str().and_then(|p| read_json(p).ok())).filter_map(|v| v.get("terms").and_then(Value::as_str).and_then(|h| from_hex(h).ok())).filter_map(|b| Book::read(&b).ok()).collect()
}

/// Keeps the terms `t` in the folder `dir` (`dir/terms/`), where it keeps none of their
/// hash.
pub(crate) fn keep_terms_in(dir: &Path, t: &Book) -> R<()> {
    let h = to_hex(&t.hash());
    let p = dir.join("terms").join(format!("{}.json", &h[..16]));
    if !p.exists() {
        std::fs::create_dir_all(dir.join("terms")).map_err(e)?;
        write_json(&p, &serde_json::json!({ "format": "kpf-bilateral-terms/1", "hash": h, "terms": to_hex(&t.bytes()) }))?;
    }
    Ok(())
}

/// The terms of an order's file: its `template`, else those of its hash among `known` (what the reader was given: a
/// market's file and the dispute period and bond rate of an order of the user's own) and the terms its folder keeps.
/// A hash is the terms' only where they hash to it. None: of terms not known here.
pub(crate) fn order_terms(l: &Loaded, path: &str, known: &[Book]) -> Option<Book> {
    let o = side_order(&l.obj)?;
    let o = &o;
    if let Some(t) = l.v.get("template").and_then(Value::as_str).and_then(|h| from_hex(h).ok()).and_then(|b| Book::read(&b).ok()) {
        return Some(t).filter(|t| t.hash() == o.tpl);
    }
    let dir = Path::new(path).parent().unwrap_or(Path::new("."));
    known.iter().copied().chain(terms_kept(dir)).find(|t| t.hash() == o.tpl)
}

/// The terms a reader tries for an order that shows its terms' hash alone: each market given (its file's part of the
/// terms) at the tool's dispute period and bond rate (600 DAA, 1,000 basis points) and at each pair `pairs` the folder
/// knows (of its positions and of the terms it keeps): one book a market (docs/DESIGN-ONE-BOOK.md).
pub(crate) fn terms_tried(markets: &[&str], pairs: &[(i64, i64)]) -> R<Vec<Book>> {
    let mut ps: Vec<(i64, i64)> = vec![(600, 1_000)];
    ps.extend(pairs.iter().copied());
    ps.sort_unstable();
    ps.dedup();
    let mut out = vec![];
    for m in markets {
        let (t, market, committee, scale, price_max) = crate::ccmds::market_parts(m)?;
        for (d, b) in &ps {
            out.push(Book::of(BilateralTerms { t, market, committee, scale, price_max, dispute_period: *d, bond_bps: *b }));
        }
    }
    Ok(out)
}

/// The dispute periods and bond rates the bilateral objects `objs` show (of positions and of orders' terms), with the
/// terms the folder `dir` keeps.
pub(crate) fn pairs_in(objs: &[(String, Loaded)], dir: &Path) -> Vec<(i64, i64)> {
    let mut v: Vec<(i64, i64)> = terms_kept(dir).iter().map(|t| (t.terms.dispute_period, t.terms.bond_bps)).collect();
    for (_, l) in objs {
        match &l.obj {
            BilateralObj::Position(x) => v.push((x.dispute_period, x.bond_bps)),
            BilateralObj::Order(_) => v.extend(l.v.get("template").and_then(Value::as_str).and_then(|h| from_hex(h).ok()).and_then(|b| Book::read(&b).ok()).map(|t| (t.terms.dispute_period, t.terms.bond_bps))),
            _ => {}
        }
    }
    v
}

/// An order of terms not known here, said: its direction, price, what is left (in base units: its scale is of its
/// terms) and its terms' hash.
pub(crate) fn unknown_terms_said(o: &BilateralOrder) -> String {
    format!("a {} order at {} KAS a unit, {} base unit(s) left, of terms not known here (their hash {}...): its market's file (--market) at its dispute period and bond rate, or a folder that read a match of its terms, tells them", if o.side_way() == LONG { "long" } else { "short" }, fmt_kas(o.price as i128), o.left, &to_hex(&o.tpl)[..16])
}

fn position_at(a: &Args, node: &mut N, net: Network) -> R<(Loaded, Bilateral)> {
    let path = a.need("position")?;
    let l = load(path, node, net)?;
    let BilateralObj::Position(x) = l.obj.clone() else { return Err(format!("--position is an {}, not a bilateral position", l.obj.kind())) };
    Ok((l, x))
}

/// `--position` of a close by both (review T32-7): as `position_at`, and a position whose count of legs is not its
/// chain's is loaded too, said so (`BilateralObj::decode_to_close`). Only a lie nobody disputed writes one; every statement
/// on it is answered wrong and no merge by nobody or net takes it, so a close by both ends it. No other command
/// loads it.
fn position_to_close(a: &Args, node: &mut N, net: Network) -> R<(Loaded, Bilateral)> {
    let first = match position_at(a, node, net) {
        Ok(r) => return Ok(r),
        Err(m) => m,
    };
    let path = a.need("position")?;
    let v = read_json(path)?;
    let f = with_node_facts(ObjFile::from_json(&v).map_err(|x| format!("{path}: {x}"))?, node, net)?;
    let Some(x) = v.get("bilateral").and_then(Value::as_str).and_then(|h| from_hex(h).ok()).and_then(|b| BilateralObj::decode_to_close(&b).ok()) else { return Err(first) };
    let lib = hex32(v.get("library").and_then(Value::as_str).ok_or_else(|| format!("{path}: no `library`"))?).map_err(e)?;
    if pinned::kit().read(&f.redeem) != Some((lib, x.hash())) {
        return Err(format!("{path}: the state in the file is not the one its script carries"));
    }
    if (f.amount as i64) < x.pot() {
        return Err(format!("{path}: REFUSED: the object holds {} KAS and its state says at least {}", fmt_kas(f.amount as i128), fmt_kas(x.pot() as i128)));
    }
    println!("WARNING: this position's count of legs ({}) is not its chain's ({}): only a statement nobody disputed that lied of its legs writes one. Every statement on it is answered wrong, and no merge by nobody or net takes it: a close by both ends it", x.legs_n(), x.legs.len());
    Ok((Loaded { f, lib, obj: BilateralObj::Position(x.clone()), v }, x))
}

/// What a transaction made that a later command takes as a file.
pub(crate) enum Made2 {
    /// A bilateral object at an output (an order with its terms).
    Obj(usize, BilateralObj, Option<Book>),
    /// The copy of a script, gone on.
    Script(usize, &'static str),
    /// Any object's file at an output: its name, the fields its family's reader takes (`kind`, its family's field,
    /// `library`...) and its redeem script (the statement of no price's commands: docs/DESIGN-SILENCE.md, "As built").
    File(usize, String, Value, Vec<u8>),
}

/// The files of what `tx` made, in `dir`: their paths, in the order of `made`.
pub(crate) fn write_bilateral(tx: &Transaction, made: &[Made2], lib: &[u8; 32], net: Network, dir: &Path) -> R<Vec<String>> {
    crate::files::write_named(dir, bilateral_files(tx, made, lib, net)?)
}

/// The files `write_bilateral` writes, each its name and its contents (decision 120: kept in a send's record before it
/// is sent).
pub(crate) fn bilateral_files(tx: &Transaction, made: &[Made2], lib: &[u8; 32], net: Network) -> R<Vec<(String, Value)>> {
    let tag: String = tx.id().to_string().chars().take(8).collect();
    let mut files = vec![];
    for m in made {
        let (i, name, v) = match m {
            Made2::Obj(i, o, t) => {
                let mut v = file_of(tx.id(), None, tx, *i, pinned::kit().object(lib, &o.hash()), net);
                v["kind"] = Value::from(o.kind());
                v["bilateral"] = Value::from(to_hex(&o.encode()));
                v["library"] = Value::from(to_hex(lib));
                if let Some(t) = t {
                    v["template"] = Value::from(to_hex(&t.bytes()));
                }
                v["state"] = Value::from(format!("{o:?}"));
                if let BilateralObj::Offer(n) = o {
                    if let Some(t) = crate::exit_cmds::ticket_file_field(n) {
                        v["ticket"] = t;
                    }
                }
                // (The copies of the library's scripts the transaction spent: what made the object. Review IR3-3: a
                // statement that stands again was written by an answer or by a dismissal, which write the same object.)
                v["by"] = Value::from(copies_spent(tx));
                if let BilateralObj::Either(x) = o {
                    crate::either_cmds::file_fields(x, &mut v);
                }
                (*i, o.kind().replace(' ', "-"), v)
            }
            Made2::Script(i, n) => {
                // (Of a source of several scripts, the part this transaction ran: the one the output pays to.)
                let n = kpf_protocol::split::written(tx, *i, n);
                let mut v = file_of(tx.id(), None, tx, *i, tb::code_of(n).map_err(e)?.to_vec(), net);
                v["kind"] = Value::from("library script");
                v["script"] = Value::from(n);
                v["library"] = Value::from(to_hex(lib));
                (*i, format!("script-{n}"), v)
            }
            Made2::File(i, name, fields, redeem) => {
                let mut v = file_of(tx.id(), None, tx, *i, redeem.clone(), net);
                if let Some(m) = fields.as_object() {
                    for (k, x) in m {
                        v[k] = x.clone();
                    }
                }
                v["by"] = Value::from(copies_spent(tx));
                (*i, name.clone(), v)
            }
        };
        files.push((format!("{tag}-out{i}-{name}.json"), v));
    }
    Ok(files)
}

/// The names of the library's scripts whose copies `tx` spends (each input whose last push is a script's code), in the
/// order of its inputs.
pub(crate) fn copies_spent(tx: &Transaction) -> Vec<&'static str> {
    let names = tb::bilateral_lib_names();
    tx.inputs.iter().filter_map(|i| kpf_protocol::thin_read::pushes(&i.signature_script).and_then(|p| p.last().cloned())).filter_map(|last| names.iter().copied().find(|n| tb::code_of(n).ok() == Some(&last[..]))).collect()
}

/// Verifies, prints, saves and (with `--submit`) sends the signed transaction, then writes the files of what it
/// made: under `dry-run/` unless the node accepted it, as the position family's commands do. Nothing is written of a
/// transaction the engine refuses.
pub(crate) fn sent(a: &Args, title: &str, sg: &OSigned, net: Network, node: &mut N, lib: &[u8; 32], made: &[Made2]) -> R<()> {
    sent_files(a, title, sg, net, node, lib, made).map(|_| ())
}

/// As `sent`, and the paths of the files written (none with `--no-save`).
pub(crate) fn sent_files(a: &Args, title: &str, sg: &OSigned, net: Network, node: &mut N, lib: &[u8; 32], made: &[Made2]) -> R<Vec<String>> {
    if !kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok() {
        return finish_signed(a, title, sg, net, node, false).map(|_| vec![]);
    }
    let submit = a.has("submit");
    if submit && !a.has("no-save") {
        crate::sending::plan(&sg.tx, &out_dir(a, false), bilateral_files(&sg.tx, made, lib, net)?);
    }
    let r = finish_signed(a, title, sg, net, node, submit);
    let mut paths = vec![];
    if !a.has("no-save") {
        paths = write_bilateral(&sg.tx, made, lib, net, &out_dir(a, !(submit && r.is_ok())))?;
    }
    r.map(|_| paths)
}

/// The library's scripts by what they are of, for a reader: a source of several scripts by its name, its parts after it.
fn families() -> Vec<(&'static str, Vec<String>)> {
    use kpf_protocol::{either_artifacts as ei, hold_artifacts as ho, option_artifacts as op, silence_artifacts as si, split, token_artifacts as to};
    let live = tb::bilateral_lib_names();
    let own = |v: &[&'static str]| -> Vec<String> { v.iter().filter(|n| live.contains(n)).map(|n| n.to_string()).collect() };
    let mut parts: Vec<String> = vec![];
    for s in split::PARTS.iter().map(|p| p.source) {
        let line = format!("{s} ({})", split::PARTS.iter().filter(|p| p.source == s).map(|p| p.name).collect::<Vec<_>>().join(", "));
        if !parts.contains(&line) {
            parts.push(line);
        }
    }
    vec![
        ("shared", own(&kpf_protocol::thin_artifacts::SHARED)),
        ("both margins in the position", own(&kpf_protocol::bilateral_artifacts::BILATERAL)),
        ("a reserve on either side", own(&ei::EITHER)),
        ("token collateral", own(&[&to::TOKEN[..], &to::TOKEN_BEHIND, &to::TOKEN_WITHDRAW].concat())),
        ("options", own(&[&op::OPTION[..], &op::OPTION_LEGS, &op::OPTION_BEHIND, &op::OPTION_WRITER].concat())),
        ("a committee that says nothing, and the hold", own(&[&si::SILENCE[..], &ho::HOLD].concat())),
        ("one script a call, by the source it is of", parts),
        ("ends beside them", own(&split::OWN)),
    ]
}

/// `library create --form bilateral`: a library of the live forms' scripts, then a registry of `--anchors` under it,
/// paid by the genesis' change. With `--lib GENESIS-tx.json`: a registry of that library alone.
pub fn lib_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["anchors", "carrier", "lib", "lib-unchecked", "no-copies"])?;
    let mut node = connect(a)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let anchors = int_or(a, "anchors", 4)? as usize;
    let (lib, funds, genesis) = if a.has("lib") {
        (lib_of(a)?, fu, None)
    } else {
        let value = if a.has("carrier") { price(a, "carrier")? as u64 } else { tb::bilateral_lib_copy_least(1) };
        let (mut g, lib) = tb::bilateral_lib_genesis(1, value, None, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
        // (Of the mass a block counts: docs/LIVE-35.md, its third note.)
        crate::fees::on_block_mass(&mut g);
        tb::bilateral_lib_check(&g.tx).map_err(e)?;
        let ch = &g.tx.outputs[0];
        if ch.covenant.is_some() || ch.script_public_key != kpf_protocol::tx::p2pk_spk(&fk) {
            return Err("the genesis' output 0 is not the funder's change: no registry is paid from it".into());
        }
        let made: Vec<Made2> = tb::bilateral_lib_scripts(&g.tx, 0).iter().map(|s| Made2::Script(s.op.index as usize, s.s)).collect();
        let gs = g.sign(&keys).map_err(e)?;
        sent(a, "library create --form bilateral: a library with bilateral positions", &gs, net, &mut node, &lib, &made)?;
        println!("library {} ({} scripts, {} KAS a copy, a second copy of KpfOrderMatchBehind and KpfResTakeLeg (review IR10-1; `library copy` writes more); one script a call: docs/DESIGN-SPLIT.md):", to_hex(&lib), tb::bilateral_lib_names().len(), fmt_kas(value as i128));
        for (what, names) in families() {
            println!("  {what}: {}", names.join(", "));
        }
        // (Review IR14-6: the genesis holds one copy of each script of EXIT_COPIES; its storage mass takes no more. The
        // three `library copy` transactions are run here after the registry, unless --no-copies.)
        if a.has("no-copies") {
            println!("NEXT, THE EXIT'S COPIES (--no-copies: by your hand): the genesis holds one copy each of {}; every ticket's placement, renewal and cancel, every statement on a 249 position, every statement of the 183 form that stood and every mark, part and step behind a reserve goes through a copy of its own script, one a block a copy (review IR22-6). Run, once the genesis is in a block:", tb::EXIT_COPIES.join(", "));
            for name in tb::more_copies() {
                println!("  kpf library copy --lib GENESIS-tx.json --copy {name} --count 3 --funder KEY --node URL --submit");
            }
            println!("(three more of each; `library status` says how many stand, and the loop's job exits alarms while fewer than four do)");
        }
        // (The registry is paid by the genesis' change, output 0: with --submit it spends an output of a
        // transaction the node holds and has not put in a block yet. Should the node refuse that, `library create --form bilateral --lib`
        // with the genesis' file makes the registry alone.)
        (lib, vec![KeyUtxo { outpoint: TransactionOutpoint { transaction_id: gs.tx.id(), index: 0 }, amount: gs.tx.outputs[0].value, daa: 0, key: fk }], Some(gs.tx.clone()))
    };
    let (mut r, rid) = tb::bilateral_registry_genesis(&lib, anchors, ANCHOR_VALUE_MIN, Payer { funds: &funds, change_to: fk, rate: rate(a)? }).map_err(e)?;
    crate::fees::on_block_mass(&mut r);
    let made: Vec<Made2> = tb::bilateral_registry_anchors(&r.tx, &lib, 0).iter().map(|x| Made2::Obj(x.op.index as usize, BilateralObj::Anchor, None)).collect();
    let rs = r.sign(&keys).map_err(e)?;
    sent(a, "library create --form bilateral: a bilateral registry of the library", &rs, net, &mut node, &lib, &made)?;
    println!("registry {}: {anchors} bilateral anchors (tag 28) of the library, {} KAS each. Its genesis' file (the second written above) is --registry; the library's is --lib", to_hex(&rid), fmt_kas(ANCHOR_VALUE_MIN as i128));
    if let (Some(g), false) = (genesis, a.has("no-copies")) {
        exit_copies(a, net, &mut node, &lib, &g, &rs, &keys, fk)?;
    }
    Ok(())
}

/// The three `library copy` transactions of the exit's scripts (docs/DESIGN-EXIT-ONE.md 2.9, review IR14-6; as built in
/// "the exit's leftovers"), run by `library create` after the registry: three more copies of each of `EXIT_COPIES`,
/// so that four of each stand at once. Each spends the genesis' copy of its script (written again beside the three)
/// and the copy of `KpfLibCopy` the one before wrote, paid by the registry's change and then each one's own, chained on
/// transactions the node may not have put in a block yet, as the registry is on the genesis. Without --submit, dry runs.
#[allow(clippy::too_many_arguments)]
fn exit_copies(a: &Args, net: Network, node: &mut N, lib: &[u8; 32], genesis: &Transaction, registry: &kpf_protocol::oracle_build::OSigned, keys: &KeySet, fk: [u8; 32]) -> R<()> {
    let scripts = tb::bilateral_lib_scripts(genesis, 0);
    let mut copier = scripts.iter().find(|s| s.s == "KpfLibCopy").cloned().ok_or("the genesis wrote no copy of KpfLibCopy")?;
    let spk = kpf_protocol::tx::p2pk_spk(&fk);
    let change_of = |tx: &Transaction| -> Vec<KeyUtxo> { tx.outputs.iter().enumerate().filter(|(_, o)| o.script_public_key == spk && o.covenant.is_none()).map(|(i, o)| KeyUtxo { outpoint: TransactionOutpoint { transaction_id: tx.id(), index: i as u32 }, amount: o.value, daa: 0, key: fk }).collect() };
    let mut funds = change_of(&registry.tx);
    println!("THE EXIT'S COPIES: three more of each of {} by `library copy`, here (--no-copies leaves them to your hand): every ticket's placement, renewal and cancel, every statement on a 249 position, every statement of the 183 form that stood and every mark, part and step behind a reserve goes through a copy of its own script (review IR22-6), one a block a copy, so four of each stand at once (KpfBiState has four from the genesis); and three more of the sort's out, {}, whose every copy a signed out spends (docs/DESIGN-SORT-LIVE.md 12.7); and of {}, which writes every market's price notes (docs/DESIGN-STAKE-CAP.md, decision 376)", tb::EXIT_COPIES.join(", "), tb::SORT_COPIES.join(", "), tb::NOTE_COPIES.join(", "));
    for name in tb::more_copies() {
        if funds.is_empty() {
            return Err(format!("the copies of {name} were not written: the funder has no coin left (`library copy --lib GENESIS-tx.json --copy {name} --count 3` writes them)"));
        }
        let of = scripts.iter().find(|s| s.s == name).cloned().ok_or_else(|| format!("the genesis wrote no copy of {name}"))?;
        let b = tb::bilateral_lib_copy(lib, &copier, &of, 3, Payer { funds: &funds, change_to: fk, rate: rate(a)? }).map_err(e)?;
        println!("3 more copies of {name}, each holding {} KAS (put away in the library for good), written beside the genesis' copy", fmt_kas(of.value as i128));
        let mut made = vec![Made2::Script(0, "KpfLibCopy"), Made2::Script(1, name)];
        made.extend((0..3).map(|i| Made2::Script(2 + i, name)));
        let sg = b.sign(keys).map_err(e)?;
        sent(a, &format!("library create --form bilateral: three more copies of {name} (KpfLibCopy)"), &sg, net, node, lib, &made).map_err(|x| format!("{x} (the copies of {name} and after: `library copy --lib GENESIS-tx.json --copy NAME --count 3` writes them)"))?;
        copier = OLive { s: "KpfLibCopy", value: sg.tx.outputs[0].value, id: sg.tx.outputs[0].covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, daa: 0 };
        funds = change_of(&sg.tx);
    }
    println!("four copies each of {} stand once these are in a block (`library status` says how many do)", tb::more_copies().collect::<Vec<_>>().join(", "));
    Ok(())
}

/// The library `--lib` of `library copy`, `check` and `status`: one of the live forms; the default library, the 171-byte
/// family's, is answered by that family's one line.
fn live_lib_of(a: &Args) -> R<[u8; 32]> {
    lib_of(a).map_err(|x| match a.get("lib").and_then(|v| tx_file(v).ok()) {
        Some(tx) if kpf_protocol::thin_build::lib_check(&tx).is_ok() => crate::entrance::legacy_171("`library copy`, `library check` or `library status` of the default library"),
        _ => x,
    })
}

/// A copy of `name` in the library `lib` for `library copy`: the newest file of it in `--scripts DIR` (the folder
/// `library create --form bilateral` wrote), or one found at the node among those no waiting transaction spends.
fn lib_copy_of(a: &Args, lib: &[u8; 32], name: &'static str, node: &mut N, net: Network) -> R<LibScript> {
    let mut s = a.with_only(&["node", "network"]);
    if let Some(d) = a.get("scripts") {
        let want = format!("script-{name}.json");
        let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(d).map_err(|x| format!("--scripts {d}: {x}"))?.flatten().map(|f| f.path()).filter(|p| p.to_string_lossy().ends_with(&want)).collect();
        files.sort();
        let f = files.last().ok_or_else(|| format!("--scripts {d} holds no copy of {name}"))?;
        s.set("script", &f.display().to_string());
    }
    script_in(&s, lib, name, node, net)
}

/// `library copy --lib GENESIS-tx.json --copy NAME [--count K]` of a library of the live forms (review IR10-7): K more
/// copies (1 to 8, one transaction) of its script NAME, each holding what the copy it is made from holds, by
/// `KpfLibCopy.copy`, which anyone sends; the two scripts that collect the oracle fees are not copied. Every operation
/// spends a copy of its script, and a match of a side behind a reserve spends only a copy that stood 20 DAA unspent
/// (review IR10-1): more copies are more matches a block, and more that whoever wants to hold matches back must keep
/// spending. The copies are found at the node (`--node`), or are the files of `--scripts DIR`.
pub fn lib_copy_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["lib", "lib-unchecked", "copy", "count", "scripts"])?;
    let mut node = connect(a)?;
    let lib = live_lib_of(a)?;
    let want = a.need("copy")?;
    let name = tb::bilateral_lib_names().into_iter().find(|n| *n == want).ok_or_else(|| format!("--copy {want}: not a script of a library of the live forms"))?;
    if kpf_protocol::thin_artifacts::COLLECTORS.contains(&name) {
        return Err(format!("--copy {name}: the two scripts that collect the oracle fees are not copied"));
    }
    let k = int_or(a, "count", 1)?;
    let many = kpf_protocol::thin_build::COPY_MANY as i64;
    if !(1..=many).contains(&k) {
        return Err(format!("--count: 1 to {many} copies a transaction (run it again for more)"));
    }
    let copier = lib_copy_of(a, &lib, "KpfLibCopy", &mut node, net)?;
    let of = lib_copy_of(a, &lib, name, &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let b = tb::bilateral_lib_copy(&lib, &copier, &of, k as usize, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("{k} more cop{} of {name}, each holding {} KAS (put away in the library for good: a sweep keeps each copy at its floor), written beside the copy they are made from", if k == 1 { "y" } else { "ies" }, fmt_kas(of.value as i128));
    let mut made = vec![Made2::Script(0, "KpfLibCopy")];
    if name != "KpfLibCopy" {
        made.push(Made2::Script(1, name));
    }
    made.extend((0..k as usize).map(|i| Made2::Script(2 + i, name)));
    let sg = b.sign(&keys).map_err(e)?;
    sent(a, "library copy (KpfLibCopy)", &sg, net, &mut node, &lib, &made)
}

/// `library check --lib GENESIS-tx.json [--registry REGISTRY-tx.json]` of a library of the live forms: its genesis wrote
/// the scripts of the live forms and nothing else under its id, and the registry anchors of it and nothing else.
pub fn lib_check_cmd(a: &Args) -> R<()> {
    opts(a, &["lib", "lib-unchecked", "registry"])?;
    let lib = live_lib_of(a)?;
    if let Some(path) = a.get("registry") {
        let id = tb::bilateral_registry_check(&tx_file(path)?, &lib).map_err(|x| format!("{path}: {x}"))?;
        println!("registry {}: its genesis writes bilateral anchors of this library and nothing else under its id", to_hex(&id));
    }
    Ok(())
}

/// `library status --lib GENESIS-tx.json --node URL` of a library of the live forms: the live copies of each of its
/// scripts at the node this moment, one query; a script a match of a side behind runs with one copy is said (review
/// IR10-1: whoever spends that copy every 20 DAA holds back every such match).
pub fn lib_status_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["lib", "lib-unchecked"])?;
    let mut node = connect(a)?;
    let lib = live_lib_of(a)?;
    let Some(n) = &mut node else { return Err("library status reads the node: give --node URL".into()) };
    let names = tb::bilateral_lib_names();
    let addrs: Vec<String> = names.iter().map(|m| p2sh_address(tb::code_of(m).expect("a script of the library"), net)).collect();
    let list = n.utxos(&addrs)?;
    let mut none = vec![];
    let mut one = vec![];
    let mut short: Vec<String> = vec![];
    for name in names {
        let spk = tb::bilateral_script_spk(name).map_err(e)?;
        let of: Vec<_> = list.iter().filter(|u| u.spk.as_ref() == Some(&spk) && u.covenant_id.map(|c| c.as_bytes()) == Some(lib)).collect();
        println!("{name:<34} {} live, {} KAS", of.len(), fmt_kas(of.iter().map(|u| u.amount as i128).sum()));
        if of.is_empty() {
            none.push(name);
        } else if of.len() == 1 && tb::RACE_COPIES.contains(&name) {
            one.push(name);
        }
        if of.len() < 4 && tb::more_copies().any(|n| n == name) {
            short.push(format!("{name} ({})", of.len()));
        }
    }
    if !one.is_empty() {
        println!("NOTE: one copy at the node of {}: a match of a side behind spends a copy that stood 20 DAA unspent, so whoever spends it every 2 s holds back every such match; `library copy --copy NAME --count K` writes more", one.join(", "));
    }
    if !short.is_empty() {
        println!("NOTE: fewer than four copies at the node of {}: every ticket, every statement on a 249 position, every apply of a statement or a mark and every price note goes through one, one a block a copy (reviews IR14-6, IR22-6, A24E-1); `library copy --copy NAME --count 3` writes three more", short.join(", "));
    }
    if !none.is_empty() {
        println!("NOTE: no live copy this moment of {} (in a transaction not yet in a block)", none.join(", "));
    }
    Ok(())
}

/// `order place`: a bilateral order in the funder's name, through an anchor of the registry.
pub fn place_cmd(a: &Args) -> R<()> {
    place(a, true).map(|_| ())
}

/// `order place`, and the path of the order's file it wrote (none with `--no-save`). `told`: the cell's sentences said
/// (a `buy` says them once, before its first order).
fn place(a: &Args, told: bool) -> R<Option<String>> {
    let net = opts(a, &["market", "direction", "units", "price", "margin", "counter-margin-bps", "margin-cap-bps", "tip", "min-fill", "expiry", "days", "dispute-period", "bond-bps", "anchor", "registry", "registry-unchecked", "market-unchecked", "lib", "lib-unchecked", "script", "small", "market-only", "apart", "committee", "dir", "judge-stake", "force", "fee-bps", "coins-only", "takes-behind", "series"])?;
    // (Options, step O1, docs/DESIGN-OPTIONS.md, "As built, O1": the match of a series' book is built and pinned beside
    // the library, in no library's genesis; the option position's statement, its answers and its companion are not. A
    // series' order is refused until a position it is matched into can be ended.)
    if a.has("series") {
        return Err("REFUSED: an order of a series is not placed by this build: the series' match is built (KpfOrderMatchOption, pinned beside the library and written by no library's genesis), but the statement of an option position and its answers are not, so a position it matched could be closed by nobody (docs/DESIGN-OPTIONS.md, \"As built, O1\")".into());
    }
    // (One book a market, docs/DESIGN-ONE-BOOK.md: --fee-bps N is the order's number, what this side pays a day, N basis
    // points of the match's price a unit; below zero what it is paid; 0, no fee. Resting, the fee it asks; crossing, the
    // most it pays.)
    let fee_h = crate::entrance::fee_bps_signed(a, true)?.unwrap_or(0);
    if a.has("coins-only") && a.has("takes-behind") {
        return Err("--coins-only faces a side in the position alone; --takes-behind (the default) may face a side behind: not both".into());
    }
    if told {
        let cell = if fee_h == 0 { crate::entrance::Cell::Bilateral } else { crate::entrance::Cell::BilateralFee { mine: fee_h, up_to: false } };
        crate::entrance::told(cell).iter().for_each(|s| println!("{s}"));
    }
    crate::ccmds::book_open(a.need("market")?)?;
    market_for_money(a)?;
    let mut node = connect(a)?;
    let (t, market, committee, scale, price_max) = crate::ccmds::market_parts(a.need("market")?)?;
    let tpl = BilateralTerms { t, market, committee, scale, price_max, dispute_period: int_or(a, "dispute-period", 600)?, bond_bps: int_or(a, "bond-bps", 1_000)? };
    tpl.tool_check().map_err(e)?;
    if told {
        crate::entrance::watch_told(tpl.bond_bps, tpl.t.g_bps, tpl.t.late_daa, tpl.dispute_period, true).iter().for_each(|s| println!("{s}"));
    }
    // (What the tool shows before a signature: docs/DESIGN-STEP3-OFFERED.md 4.1 to 4.3.)
    period_held(a, tpl.t.late_daa, tpl.dispute_period, "the terms")?;
    if let Some(w) = crate::entrance::epoch_told(tpl.t.late_daa, tpl.dispute_period, crate::ccmds::committee_epoch_of(a.need("market")?)) {
        println!("{w}");
    }
    if a.has("committee") {
        let given = committees_given(a, &mut node, net)?;
        let c = given.iter().find(|(g, _)| *g == committee).map(|(_, c)| c.clone()).ok_or_else(|| format!("--committee is not the committee {} the market names", &to_hex(&committee)[..16]))?;
        let under: i128 = match a.get("dir") {
            Some(dir) => positions_in(dir, &mut node, net)?.iter().filter(|y| y.legs.iter().any(|g| g.committee == committee)).map(|y| y.pot() as i128).sum(),
            None => 0,
        };
        // (The order's margin, and as much again of whoever fills it: the position it makes.)
        let mine = 2 * price(a, "margin")? as i128;
        match line_of(a, &committee, &c, under + mine, &[(market, price_max)], false, &mut node, net)? {
            Ok(text) => println!("{text}"),
            Err(why) if a.has("force") => println!("WARNING: {why} (--force)"),
            Err(why) => return Err(format!("REFUSED: {why}. --force places it all the same")),
        }
    } else {
        println!("NOTE: the committee is not checked: --committee FILE shows the fewest of its members that make a quorum and its stake against what stands under it (docs/DESIGN-STEP3-OFFERED.md 4.1). {QUORUM_LIES}");
    }
    for w in warnings_43(tpl.t.late_daa, tpl.dispute_period, &[1, 2, 3, 4, 5, 6], None) {
        println!("{w}");
    }
    // (Decision 185: the committee's answers of statements of no price read at the node, in the library --lib or the
    // anchor's file names.)
    let lib_named = if a.has("lib") { lib_of(a).ok() } else { a.get("anchor").and_then(|p| read_json(p).ok()).and_then(|v| v.get("library").and_then(Value::as_str).and_then(|h| hex32(h).ok())) };
    println!("{}", crate::nprice_cmds::order_words_read(a, &mut node, net, tpl.t.quiet_daa, lib_named.as_ref(), &committee, &market));
    let side_way = match a.need("direction")? {
        "long" => LONG,
        "short" => SHORT,
        w => return Err(format!("--direction is long or short, not `{w}`")),
    };
    // The mark by default (docs/DESIGN-STEP2-LEGS.md 3.1, decided): 10 more on the direction; --market-only none. And
    // by default the order may face a side behind a reserve, on the market's one book (20 more: 21, 22, 31, 32);
    // --coins-only faces a side in the position alone (docs/DESIGN-ONE-BOOK.md, 8).
    let marked = !a.has("market-only");
    let way = BilateralOrder::way_facing(side_way, marked, !a.has("coins-only"));
    let book = Book::of(tpl);
    if let Some(note) = fee_books_note(a.need("market")?) {
        println!("NOTE: {note}");
    }
    let left = parse_amount(a.need("units")?, scale)?;
    let (margin, tip) = (price(a, "margin")?, if a.has("tip") { price(a, "tip")? } else { 0 });
    if margin + tip < TOOL_MIN && !a.has("small") {
        return Err("REFUSED: the tool writes no order holding less than 5 KAS of margin and tip (docs 15.21); --small writes it".into());
    }
    // CHOSEN (7.3): the min fill is the units whose share of the margin is 5 KAS, one at the least, all at the most.
    let least = if a.has("min-fill") { parse_amount(a.need("min-fill")?, scale)? } else { ((TOOL_MIN as i128 * left as i128 + margin.max(1) as i128 - 1) / margin.max(1) as i128).clamp(1, left as i128) as i64 };
    // S9: no end in the past. The present is --daa, or the node's. An order with a fee number expires a day on unless
    // said otherwise, so that nobody matches it late and starts its fee from a landing long past (review T41-8; one book:
    // docs/DESIGN-ONE-BOOK.md, 8).
    let end = if fee_h != 0 && !a.has("expiry") && !a.has("days") {
        match now(a, &mut node) {
            Ok(now) => {
                println!("an order with a fee number: it expires a day from now, at DAA {} (--expiry or --days to say otherwise), so that nobody matches it late", now as i64 + 864_000);
                now as i64 + 864_000
            }
            Err(_) => {
                println!("an order with a fee number WITH NO EXPIRY (the present is not known: --daa or --node, or --expiry): a match held back starts its fee from its landing");
                0
            }
        }
    } else if a.has("expiry") || a.has("days") {
        if !a.has("daa") && node.is_none() {
            return Err("an end is checked against the present: give --daa NOW, or --node URL (the chain's time)".into());
        }
        let now = now(a, &mut node)? as i64;
        let end = if a.has("expiry") { int_or(a, "expiry", 0)? } else { now + int_or(a, "days", 0)? * 864_000 };
        if end <= now {
            return Err(format!("REFUSED: the end {end} is not after the present {now}"));
        }
        end
    } else {
        0
    };
    // The library: the genesis --lib names, or the one of the anchor's file.
    let lib = crate::partial::lib_or_anchors(a)?;
    let anchor = anchor_bilateral_of(a, &lib, &mut node, net)?;
    let s = script_in(a, &lib, "KpfOrderPlace", &mut node, net)?;
    let (fk, mut keys, fu) = funding(a, net, &mut node)?;
    // --apart: a key of its own, derived from the funder's secret and this anchor's outpoint, and written beside the
    // files (docs/DESIGN-STEP2-LEGS.md 4): anyone merges only positions of the same two keys.
    let owner = if a.has("apart") {
        let k = crate::keys::load(Path::new(a.need("funder")?))?;
        let secret = blake2b(&[&b"kpf two apart key"[..], &k.secret, &anchor.op.transaction_id.as_bytes(), &anchor.op.index.to_le_bytes()].concat());
        let dir = out_dir(a, false);
        let kf = crate::keys::write_key(&dir.join(format!("apart-{}.key.json", &to_hex(&kpf_protocol::tx::pubkey_of(&secret).map_err(e)?)[..16])), &secret, net)?;
        keys.add_secret(&secret).map_err(e)?;
        println!("--apart: the order is placed from a key of its own, {} (its file is written beside the others; keep it: it signs for this position)", p2pk_address(&kf.public, net));
        kf.public
    } else {
        fk
    };
    let o = BilateralOrder { tpl: book.hash(), owner, direction: way, left, price: price(a, "price")?, margin, tip, counter_margin: int_or(a, "counter-margin-bps", 0)?, margin_cap: int_or(a, "margin-cap-bps", 0)?, min_fill: least, expiry: end, fee: fee_h, first: 0, seed: fresh_seed() };
    o.check().map_err(e)?;
    // What a user is told of a fee before it signs (B.2): what it pays (or is paid) a day at its limit and size, from
    // when, when it is paid, and at a constant price how long its margin stands above the line.
    if fee_h != 0 {
        let mine = fee_h;
        let unit = kpf_protocol::bilateral::unit_fee(o.price, mine).map_err(|x| format!("REFUSED: at its limit {}", x))?.abs();
        let day = kpf_protocol::bilateral::worth(left, unit, scale);
        let w = kpf_protocol::bilateral::worth(left, o.price, scale);
        let line_at = (w as i128 * (tpl.t.mmr_bps - tpl.t.g_bps).max(0) as i128 / 10_000) as i64;
        // (Review T38a-5: the unit's fee is of the match's price, the resting order's limit: this order's own where it
        // rests, and where it crosses an older one no worse for it (a long's limit is the most it matches at, a short's
        // the least). So a long pays or is paid at most what its limit says, a short at least; and a payer's margin
        // lasts the fewer days the higher the price.)
        let long = side_way == LONG;
        let (most, way_of_price) = if long { ("at most", "at or below") } else { ("at least", "at or above") };
        let lasts = if mine > 0 && day > 0 && margin > line_at { format!("; at a constant price your margin above the maintenance less the tolerance lasts {} {} days", if long { "at least" } else { "at most" }, (margin - line_at) / day) } else { String::new() };
        println!("HOLDING FEE: {} of the match's price a unit a day{}: {most} {} KAS a day at this size ({} sompi a unit at your limit; the match's price, {way_of_price} your limit, sets it), counted from the later order's landing, paid at each withdrawal, close or liquidation; a fee you are paid is paid no further than the other side's margin{lasts}", if mine > 0 { format!("you pay {} bp", crate::entrance::bp2(mine)) } else { format!("you are paid {} bp", crate::entrance::bp2(-mine)) }, crate::entrance::yearly_said(mine), fmt_kas(day as i128), unit);
        // (docs/DESIGN-ONE-BOOK.md, 14: a match writes a unit's fee of the market's limit over 200 at the most.)
        let fits = kpf_protocol::bilateral::max_fee_at(o.price, tpl.price_max);
        if mine.abs() > fits {
            println!("WARNING: at your limit a match writes a fee of {} bp a day at the most (a unit's fee is the market's limit over 200 at the most, as every script that reads a fee leg holds it): your number matches only at a price where it fits", crate::entrance::bp2(fits));
        }
        println!("{}", crate::entrance::FEE_NO_NET);
    }
    println!("{}", crate::entrance::one_book_told(fee_h));
    // What the order's position will be, said before it is placed (WHOLE 4.7).
    if marked {
        println!("MARKED: its position will be one margin with everything this key holds with whoever fills it, in every market whose orders were marked too (--market-only keeps it to this market; --apart to a key of its own)");
        println!("{MARKED_NOTE}");
    } else {
        println!("its position will be one margin with everything this key holds with whoever fills it, in this market");
    }
    println!("{}", legs_limits(tpl.t.late_daa, tpl.dispute_period));
    let b = tb::bilateral_place(&lib, &anchor, &s, &o, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let sg = b.sign(&keys).map_err(e)?;
    let files = sent_files(a, "order place", &sg, net, &mut node, &lib, &[Made2::Obj(0, BilateralObj::Order(o), Some(book)), Made2::Script(1, "KpfOrderPlace"), Made2::Obj(2, BilateralObj::Anchor, None)])?;
    println!("NOTE: the most the bilateral position can pay you is the other side's margin, at least the counter margin this order asks; no cover");
    println!("NOTE: only order cancel protects an order whose price is stale or whose expiry is past: until somebody refunds it, it is matched, at its own limit where it rests (it landed first), at the resting order's limit where it crosses one");
    Ok(files.into_iter().next())
}

/// The files of the order of the folder `dir` that are of direction `way` (with a node, those whose outputs it lists).
fn orders_in(dir: &str, way: i64, node: &mut N, net: Network) -> R<Vec<String>> {
    let mut files: Vec<String> = std::fs::read_dir(dir).map_err(|x| format!("{dir}: {x}"))?.flatten().map(|en| en.path()).filter(|p| p.extension().and_then(|x| x.to_str()) == Some("json")).map(|p| p.display().to_string()).collect();
    files.sort();
    Ok(files.into_iter().filter(|p| order_at(p, node, net).is_ok_and(|(_, o, _)| o.side_way() == way)).collect())
}

/// `order match` of two orders of sides in the position: the funder matches the long order and the short one (`--long`,
/// `--short`; or one of each direction that the folder `--dir` holds) by `KpfOrderMatch`. The units are `--units` or
/// all both allow; the price is `--price` or the limit of the order whose output landed first, the long at one DAA
/// score (the paper's 3.4), and the fee is that order's (docs/DESIGN-ONE-BOOK.md, 3): the tool picks nothing else.
pub fn match_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["long", "short", "dir", "units", "price", "past-expiry", "small", "script"])?;
    let mut node = connect(a)?;
    let mut path = |flag: &str, way: i64| -> R<String> {
        if let Some(p) = a.get(flag) {
            return Ok(p.to_string());
        }
        let dir = a.get("dir").ok_or_else(|| format!("give --{flag} FILE, or --dir DIR (a folder with one long and one short order)"))?;
        match orders_in(dir, way, &mut node, net)?.as_slice() {
            [one] => Ok(one.clone()),
            [] => Err(format!("{dir} holds no {flag} bilateral order")),
            more => Err(format!("{dir} holds {} {flag} bilateral orders: the tool picks none of them; name the one with --{flag} FILE", more.len())),
        }
    };
    let (lp, sp) = (path("long", LONG)?, path("short", SHORT)?);
    let (ll, l, tpl) = order_at(&lp, &mut node, net)?;
    let (sl, s, t2) = order_at(&sp, &mut node, net)?;
    if t2 != tpl || sl.lib != ll.lib {
        return Err("the two orders do not have the same terms and library".into());
    }
    if l.side_way() != LONG || s.side_way() != SHORT {
        return Err("--long is a long order and --short a short one".into());
    }
    // F7: no script can show that a time has not come, so the tool refuses an order past its end.
    if !a.has("past-expiry") {
        if !a.has("daa") && node.is_none() {
            return Err("give --daa NOW or --node URL: the tool refuses to match an order past its end (or --past-expiry)".into());
        }
        let now = now(a, &mut node)? as i64;
        for (o, which) in [(&l, "long"), (&s, "short")] {
            if past_expiry(o, now) {
                return Err(format!("REFUSED: the {which} order ended at DAA {} (now {now}): its owner expects it back, not matched. `order refund` returns it; --past-expiry matches it", o.expiry));
            }
        }
    }
    let n = if a.has("units") { parse_amount(a.need("units")?, tpl.terms.scale)? } else { l.left.min(s.left) };
    // (The script reads each order's landing: the order that landed first by its first landing rests (what rests of an
    // order carries the landing of the order it is a part of), the long at one DAA score; its fee is written, counted from
    // the later of the outputs' landings, and its limit is the price (docs/DESIGN-ONE-BOOK.md, 3, and the corrections of
    // review IR20). With a node the tool reads them; with none nothing is sent, and an order whose file says no DAA is
    // taken to land at --daa, the present said, so that the dry run shows the match. Two orders of one limit and no fee
    // matched whole write the same whoever rests.)
    let dry = if node.is_none() && a.has("daa") { Some(int_or(a, "daa", 0)? as u64) } else { None };
    let landed = |x: &Loaded| x.f.daa.or(dry);
    let (dl, ds) = match (landed(&ll), landed(&sl)) {
        (Some(dl), Some(ds)) => (dl, ds),
        _ if l.fee == 0 && s.fee == 0 && l.price == s.price && n == l.left && n == s.left => (0, 0),
        _ => return Err("REFUSED: the price and the fee written are the resting order's, the one that landed first by its first landing, which the script reads (and what rests of an order carries its landing): an order's file says no DAA (--node URL reads it)".into()),
    };
    if ll.f.daa.is_none() || sl.f.daa.is_none() {
        println!("NOTE: an order's landing is not known: taken as DAA {} (--daa) for this dry run; with a node the tool reads it, as the script does", dry.unwrap_or(0));
    }
    let first = [kpf_protocol::bilateral::first_landing(l.first, dl as i64), kpf_protocol::bilateral::first_landing(s.first, ds as i64)];
    let at = kpf_protocol::bilateral::match_price(l.price, s.price, first);
    let x = if a.has("price") {
        let x = price(a, "price")?;
        if x != at {
            return Err(format!("REFUSED: the price is the resting order's limit, {} KAS ({}): the script writes no other, and --price {} is not it. Nothing is sent", fmt_kas(at as i128), rests_said(first), fmt_kas(x as i128)));
        }
        x
    } else {
        println!("the price: the {} order's limit, {} KAS ({})", if kpf_protocol::bilateral::long_rests(first) { "long" } else { "short" }, fmt_kas(at as i128), rests_said(first));
        at
    };
    let script = script_in(a, &ll.lib, "KpfOrderMatch", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let pay = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    println!("{}", fee_said(l.fee, s.fee, first));
    let (b, m) = tb::bilateral_match(&ll.lib, &tpl.terms, &OLive { daa: dl, ..live(&ll, l) }, &OLive { daa: ds, ..live(&sl, s) }, &script, n, x, pay).map_err(e)?;
    let small = [Some(m.position.pot()), if let BilateralRest::Order(_, v) = m.long { Some(v) } else { None }, if let BilateralRest::Order(_, v) = m.short { Some(v) } else { None }];
    if small.iter().flatten().any(|v| *v < TOOL_MIN) && !a.has("small") {
        return Err("REFUSED: the match writes a position or a rest of less than 5 KAS (docs 15.21); --small writes it".into());
    }
    let sg = b.sign(&keys).map_err(e)?;
    if m.tips < sg.fee as i64 + ORACLE_FEE {
        println!("NOTE: the tips ({} KAS) do not pay this match's fees ({} KAS): a sender looking for a gain does not send it", fmt_kas(m.tips as i128), fmt_kas((sg.fee as i64 + ORACLE_FEE) as i128));
    }
    let find = |h: &[u8; 32]| sg.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&ll.lib, h));
    let mut made = vec![Made2::Obj(find(&m.position.hash()).ok_or("the position is not written")?, BilateralObj::Position(m.position.clone()), None), Made2::Script(2, "KpfOrderMatch")];
    for r in [m.long, m.short] {
        if let BilateralRest::Order(o, _) = r {
            made.push(Made2::Obj(find(&o.hash()).ok_or("a rest is not written")?, BilateralObj::Order(o), Some(tpl)));
        }
    }
    let w = kpf_protocol::bilateral::worth(n, x, tpl.terms.scale);
    if let Some(f) = m.position.fee_of(0) {
        let now = if a.has("daa") || node.is_some() { Some(now(a, &mut node)? as i64) } else { None };
        println!("a holding fee of {} sompi a unit a day ({} KAS a day): the {} pays the {}; counted from DAA {} (the later order's landing{})", f.fee.abs(), fmt_kas(f.day(&m.position.legs[0]) as i128), if f.fee > 0 { "long (A)" } else { "short (B)" }, if f.fee > 0 { "short (B)" } else { "long (A)" }, f.from, now.map(|t| format!(", {} DAA before this match", t - f.from)).unwrap_or_default());
    }
    println!("{}", if m.position.marked() { "the position is MARKED (both orders were): it may be merged across markets" } else { "the position is of this market alone (an order was not marked)" });
    println!("{}", crate::nprice_cmds::order_words_read(a, &mut node, net, m.position.t.quiet_daa, Some(&ll.lib), &tpl.terms.committee, &tpl.terms.market));
    println!("a bilateral position: A long {} units at {} KAS, notional {} KAS; A's margin {}, B's {}; the counter margins {} (B keeps) and {} (A keeps); its births {} (each of its side's order: docs/DESIGN-LAYOUT-W3.md, \"As built, build BIRTH\")", fmt_kas(n as i128 * 100_000_000 / tpl.terms.scale as i128), fmt_kas(x as i128), fmt_kas(w as i128), fmt_kas(m.position.a_margin as i128), fmt_kas(m.position.b_margin as i128), fmt_kas(m.position.a_counter_margin as i128), fmt_kas(m.position.b_counter_margin as i128), kpf_protocol::bilateral::births_hex(&m.position.birth));
    sent(a, "order match", &sg, net, &mut node, &ll.lib, &made)
}

/// Which of two orders whose first landings are `first` (the long's, the short's) rests, and why, in words.
/// A fresh order's seed, its twelfth number (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH"): 8 random bytes, so that
/// no two of one owner's orders landing at one DAA score are born alike, and nobody else knows a side's birth before its
/// match.
pub(crate) fn fresh_seed() -> [u8; 8] {
    let mut s = [0u8; 8];
    secp256k1::rand::RngCore::fill_bytes(&mut secp256k1::rand::thread_rng(), &mut s);
    s
}

pub(crate) fn rests_said(first: [i64; 2]) -> String {
    if kpf_protocol::bilateral::long_rests(first) {
        format!("the long rests: it landed first, at DAA {}{}; a part of an order counts from the landing of the order it is a part of", first[0], if first[0] == first[1] { ", the short at the same DAA: a tie goes to the long" } else { "" })
    } else {
        format!("the short rests: it landed first, at DAA {}; a part of an order counts from the landing of the order it is a part of", first[1])
    }
}

/// The fee a match of a long order whose number is `lf` and a short one whose number is `sf`, whose first landings are
/// `landed`, writes, said with which order rests and why (docs/DESIGN-ONE-BOOK.md, 3).
pub(crate) fn fee_said(lf: i64, sf: i64, landed: [i64; 2]) -> String {
    let who = if kpf_protocol::bilateral::long_rests(landed) { format!("the long rests (it landed first, at DAA {}{})", landed[0], if landed[0] == landed[1] { ", the short at the same DAA: a tie goes to the long" } else { "" }) } else { format!("the short rests (it landed first, at DAA {})", landed[1]) };
    match kpf_protocol::bilateral::fee_written(lf, sf, landed) {
        Err(_) => format!("THE FEE: the two orders' fees do not meet (the long pays at most {} bp a day and the short at most {}; they sum below nothing): no match", crate::entrance::bp2(lf), crate::entrance::bp2(sf)),
        Ok(0) => format!("THE FEE: none: {who} and asks no fee, so the position has none"),
        Ok(k) => format!("THE FEE: {who}; the fee is the one it asks: the {} pays {} bp of the match's price a unit a day, counted from the later landing (the crossing order's number, {} bp, is the most it pays)", if k > 0 { "long" } else { "short" }, crate::entrance::bp2(k.abs()), crate::entrance::bp2(if kpf_protocol::bilateral::long_rests(landed) { sf } else { lf })),
    }
}

/// What a bilateral `buy` or `sell` may take: an offered side of one leg, a resting order of the other direction, or
/// one behind a reserve (reviews IR20-2 and IR20-6).
enum Taken {
    Offer { note: String, position: String, units: i64, at: i64, what: String },
    Order { file: String, o: BilateralOrder, value: i64, book: Book, landed: Option<u64> },
    Behind { file: String, o: kpf_protocol::either::EitherOrder, value: i64, book: Book, landed: Option<u64> },
}

impl Taken {
    fn at(&self) -> i64 {
        match self {
            Taken::Offer { at, .. } => *at,
            Taken::Order { o, .. } => o.price,
            Taken::Behind { o, .. } => o.price,
        }
    }
    fn landed(&self) -> u64 {
        match self {
            Taken::Order { landed, .. } | Taken::Behind { landed, .. } => landed.unwrap_or(u64::MAX),
            Taken::Offer { .. } => 0,
        }
    }
}

/// The file of the copy of `name` in the folder `--scripts DIR` (as `library create` writes them), where it holds one.
fn script_file(a: &Args, name: &str) -> Option<String> {
    let dir = a.get("scripts")?;
    let want = format!("-script-{name}.json");
    std::fs::read_dir(dir).ok()?.flatten().map(|en| en.path().display().to_string()).find(|f| f.ends_with(&want))
}

/// The arguments of a command a `buy` or `sell` runs: the funder's, the node's and the files' of `a`, and `more`.
fn sub_args(a: &Args, command: &str, more: &[&str], script: Option<&str>) -> Args {
    let mut names: Vec<&str> = vec!["funder", "funding", "key", "node", "network", "fee-rate", "fee-max", "out-dir", "no-save", "submit", "daa"];
    names.extend_from_slice(more);
    let mut b = a.with_only(&names);
    b.command = command.into();
    if let Some(f) = script.and_then(|n| script_file(a, n)) {
        b.set("script", &f);
    }
    b
}

/// A crossing order of a bilateral `buy` ends this many max delays after the present (review T37-10).
const CROSSING_LIFE: i64 = 4;

/// What is said of a bilateral `buy` between its crossing order and its match (review SW-4).
pub(crate) const BETWEEN_THE_TWO: &str = "BETWEEN THE TWO TRANSACTIONS (an order and its match, about 6 s each: docs/LIVE-35.md): once your crossing order has landed anyone may match it before your match does, with that resting order or another of these terms, at a price no worse for you than the level's (your limit is the level's price, and its least fill all of it); whoever matches first has the resting order's tip; and where the resting order is gone first (matched, cancelled or refunded), your order rests at that price until you cancel it (`order cancel --order FILE`)";

/// `buy` and `sell` without `--reserve FILE` (docs/DESIGN-SWITCHES.md, A.2, as the review's SW-4 left it): a bilateral
/// position of `--units` at the limit `--price` (KAS a unit) against the book of the folder `--dir` in the market
/// `--market`, by the funder. `buy` takes offered longs and resting short orders, `sell` offered shorts and resting
/// long orders, best first; at one price an offered side first (one transaction):
///   an offered side of one leg whose effective entry crosses the limit is taken whole (`offer take`, with
///     `--committee FILE`; its maintenance judged at `--feed-log` or at the limit);
///   a resting order whose limit crosses is met by an order of the funder's own at THAT order's limit, its least fill
///     its whole size, and at once a match of the two at that price (`order place`, `order match`): never one order at
///     the user's limit, which anyone could match anywhere up to it and take the tip.
/// Orders are of the terms the user's order would have (the market's, `--dispute-period`, `--bond-bps`); others are
/// passed over and said. `--margin KAS` is the margin for all the units; each order brings its share. What is left is
/// said, or with `--rest` placed as the funder's order at the limit. `--at-market [--slippage 3]` in place of `--price`.
/// With a node each order is waited for in a block before its match, and each step for the funder's coins of the one
/// before. One book a market (docs/DESIGN-ONE-BOOK.md): `--fee-bps N` meets every line whose fee for this side is N
/// basis points a day or less either way; without it, the lines of no fee alone (review IR20-4). Each crossing order
/// carries exactly the level's price and fee, so that the same are written (the resting order's). An order behind a
/// reserve is taken the same way from its rest's end, its reserve's file in the folder and the copies of the match of a
/// side behind and its take in `--scripts` (reviews IR20-2 and IR20-6); before it, or where the take asks coins brought
/// into the reserve, it is passed over and said.
pub fn trade_cmd(a: &Args, buy: bool) -> R<()> {
    use crate::entrance::{fee_words, told, Cell};
    // (--fee-bps N: the lines whose fee for this side is N basis points a day or less either way; below zero, those that
    // pay it at least that much. No flag: the lines of no fee alone, on the market's one book (review IR20-4).)
    let fee_most = crate::entrance::fee_bps_signed(a, true)?;
    let bound = fee_most.unwrap_or(0);
    let takes = |mine: i64| crate::entrance::trade_takes(fee_most, mine);
    if a.has("position") {
        return Err("REFUSED: `buy` and `sell --position FILE` without --reserve (leaving a bilateral position) are not built (docs/DESIGN-SWITCHES.md, \"As built, Part A\"): offer your side (`offer place --position FILE --price KAS`), or close it alone (`position close --position FILE --side a|b --feed-log FEED`)".into());
    }
    let net = opts(a, &["dir", "market", "units", "price", "at-market", "slippage", "margin", "counter-margin-bps", "margin-cap-bps", "dispute-period", "bond-bps", "market-only", "lib", "lib-unchecked", "anchor", "registry", "registry-unchecked", "market-unchecked", "scripts", "committee", "judge-stake", "rest", "tip", "min-fill", "expiry", "days", "small", "force", "fee-bps"])?;
    // (Review T37-10: an order sent and no file of it written could not be cancelled where its match fails.)
    if a.has("no-save") && a.has("submit") {
        return Err("REFUSED: --no-save with --submit: a crossing order sent with no file of it could not be cancelled where its match fails. Drop --no-save".into());
    }
    crate::ccmds::book_open(a.need("market")?)?;
    market_for_money(a)?;
    let mut node = connect(a)?;
    let (t, market, committee, scale, price_max) = crate::ccmds::market_parts(a.need("market")?)?;
    let tpl = BilateralTerms { t, market, committee, scale, price_max, dispute_period: int_or(a, "dispute-period", 600)?, bond_bps: int_or(a, "bond-bps", 1_000)? };
    tpl.tool_check().map_err(e)?;
    let at_market = a.has("at-market");
    let slip = int_or(a, "slippage", 3)?;
    if at_market && a.has("price") {
        return Err("--at-market is an order of no limit price: not with --price".into());
    }
    if !at_market && a.has("slippage") {
        return Err("--slippage is of an order at the market (--at-market)".into());
    }
    if at_market && a.has("rest") {
        return Err("--rest places what is left at the limit: an order at the market has none".into());
    }
    if !(0..=50).contains(&slip) {
        return Err("--slippage: whole percent, from 0 to 50".into());
    }
    let want = parse_amount(a.need("units")?, scale)?;
    if want <= 0 {
        return Err("--units: the units of the order, above nothing".into());
    }
    let mut limit = if at_market { if buy { price_max } else { 1 } } else { price(a, "price")? };
    let margin = price(a, "margin").map_err(|x| format!("{x} (the margin for all the units: each order of yours brings its share)"))?;
    if !a.has("daa") && node.is_none() {
        return Err("give --daa NOW or --node URL: the orders' expiries and the offered sides' cooldowns are checked against the present".into());
    }
    let now = now(a, &mut node)? as i64;
    let f = crate::cmds::funder_and_keys(a, true)?.expect("a funder");
    let fk = f.key;
    let lib = crate::partial::lib_or_anchors(a)?;
    let registry = anchor_bilateral_of(a, &lib, &mut node, net)?.id;
    let marked = !a.has("market-only");
    let (way, other) = if buy { (LONG, SHORT) } else { (SHORT, LONG) };
    let word = if buy { "bought" } else { "sold" };
    let units_of = |u: i64| crate::args::fmt_units(u as i128, scale as i128);
    let crosses = |p: i64, lim: i64| if buy { p <= lim } else { p >= lim };
    // What the folder holds that crosses, and what is passed over and why.
    let dir = a.need("dir")?;
    let objs = loaded_in(dir, &mut node, net)?;
    let own_books: Vec<Book> = vec![Book::of(tpl)];
    if let Some(note) = fee_books_note(a.need("market")?) {
        println!("NOTE: {note}");
    }
    let mut found: Vec<Taken> = vec![];
    let mut passed: Vec<String> = vec![];
    for (path, l) in &objs {
        match (&l.obj, side_order(&l.obj)) {
            (_, Some(r)) if r.side_way() == other => {
                // (An order read from the chain shows its terms' hash alone: of the terms of your own order, in one of
                // the market's books, where they hash to it; of terms not known here, it is said and passed over.)
                let Some(rt) = order_terms(l, path, &own_books) else {
                    if crosses(r.price, limit) {
                        passed.push(format!("{}; it is met only by an order of its terms", unknown_terms_said(&r)));
                    }
                    continue;
                };
                if rt.terms.market != market {
                    continue;
                }
                if rt.terms == tpl && l.v.get("template").is_none() {
                    keep_terms_in(Path::new(path).parent().unwrap_or(Path::new(".")), &rt)?;
                }
                // (What this side pays a day where the resting order's fee is written: its number turned.)
                let mine = taker_pays(r.fee);
                let at = format!("a resting {} order at {} KAS for {} unit(s)", if other == LONG { "long" } else { "short" }, fmt_kas(r.price as i128), units_of(r.left));
                if !crosses(r.price, limit) {
                    continue;
                }
                if rt.terms != tpl || l.lib != lib || Some(l.f.covenant_id) != registry {
                    passed.push(format!("{at}: of other terms (its dispute period {} DAA, bond rate {} basis points), or of another library or registry: give --dispute-period and --bond-bps to meet it", rt.terms.dispute_period, rt.terms.bond_bps));
                } else if !takes(mine) {
                    passed.push(format!("{at}: {}", crate::entrance::trade_fee_passed(fee_most, mine)));
                } else if r.owner == fk {
                    passed.push(format!("{at}: your own"));
                } else if past_expiry(&r, now) {
                    passed.push(format!("{at}: past its expiry (DAA {})", r.expiry));
                } else {
                    found.push(Taken::Order { file: path.clone(), o: r, value: l.f.amount as i64, book: rt, landed: l.f.daa });
                }
            }
            // (An order behind a reserve, on the one book: taken from its rest's end where its price and fee are within
            // the user's bounds, as any line. Reviews IR20-2 and IR20-6.)
            (BilateralObj::Either(kpf_protocol::either::EitherObj::Order(r)), None) if r.behind() && r.side_way() == other => {
                if !crosses(r.price, limit) {
                    continue;
                }
                let at = format!("a resting {} order behind the reserve {} at {} KAS for {} unit(s)", if other == LONG { "long" } else { "short" }, &to_hex(&r.sid)[..16], fmt_kas(r.price as i128), units_of(r.left));
                let Some(rt) = l.v.get("template").and_then(Value::as_str).and_then(|h| from_hex(h).ok()).and_then(|b| Book::read(&b).ok()).filter(|t| t.hash() == r.tpl) else {
                    passed.push(format!("{at}: its file shows no terms of its hash"));
                    continue;
                };
                if rt.terms.market != market {
                    continue;
                }
                let mine = taker_pays(r.fee);
                if rt.terms != tpl || l.lib != lib || Some(l.f.covenant_id) != registry {
                    passed.push(format!("{at}: of other terms (its dispute period {} DAA, bond rate {} basis points), or of another library or registry: give --dispute-period and --bond-bps to meet it", rt.terms.dispute_period, rt.terms.bond_bps));
                } else if !takes(mine) {
                    passed.push(format!("{at}: {}", crate::entrance::trade_fee_passed(fee_most, mine)));
                } else if r.owner == fk {
                    passed.push(format!("{at}: your own"));
                } else if r.expiry > 0 && now >= r.expiry {
                    passed.push(format!("{at}: past its expiry (DAA {})", r.expiry));
                } else {
                    found.push(Taken::Behind { file: path.clone(), o: *r, value: l.f.amount as i64, book: rt, landed: l.f.daa });
                }
            }
            (BilateralObj::Offer(o), _) => {
                let Some((pp, x)) = objs.iter().find_map(|(p, y)| match &y.obj {
                    BilateralObj::Position(x) if o.of_position(x) && y.lib == l.lib && y.f.covenant_id == l.f.covenant_id => Some((p, x)),
                    _ => None,
                }) else { continue };
                // (Its effective entry counts the holding fee owed to the present: review T38a-4.)
                let ([g], Some(long), Some(at)) = (x.legs.as_slice(), o.side_long(x), o.effective_entry_at(x, now)) else { continue };
                if g.market != market || long != buy || !crosses(at, limit) {
                    continue;
                }
                let said = format!("an offered {} at {} KAS a unit (effective entry) for {} unit(s)", if long { "long" } else { "short" }, fmt_kas(at as i128), units_of(g.size));
                // (A side of a fee leg: what its taker pays a day, of its entry.)
                let side_fee = x.fee_of(0).map(|f| (if (f.fee > 0) == long { 1 } else { -1 }) * (f.fee.unsigned_abs() as i128 * 1_000_000 / g.entry.max(1) as i128) as i64).unwrap_or(0);
                if !takes(side_fee) {
                    passed.push(format!("{said}: {}", crate::entrance::trade_fee_passed(fee_most, side_fee)));
                } else if x.t.late_daa < OFFER_MAX_DELAY_MIN {
                    passed.push(format!("{said}: its max delay is below {OFFER_MAX_DELAY_MIN} DAA"));
                } else if !o.anyone() && o.to != fk {
                    passed.push(format!("{said}: offered to another key alone"));
                } else if o.key == fk || x.key_of(3 - o.side) == Some(fk) {
                    passed.push(format!("{said}: a side of your own position"));
                } else if !a.has("committee") {
                    passed.push(format!("{said}: not taken without --committee FILE (the committee's line is checked before a side is taken)"));
                } else {
                    let what = format!("the offered {} for {} KAS (the gift {} KAS)", if long { "long" } else { "short" }, fmt_kas(o.price as i128), fmt_kas(o.gift as i128));
                    found.push(Taken::Offer { note: path.clone(), position: pp.clone(), units: g.size, at, what });
                }
            }
            _ => {}
        }
    }
    // Best first; at one price an offered side first, then the order that landed first (price, then time: one book,
    // docs/DESIGN-ONE-BOOK.md, 6).
    found.sort_by_key(|c| (if buy { c.at() } else { -c.at() }, !matches!(c, Taken::Offer { .. }), c.landed()));
    if at_market {
        if let Some(best) = found.first().map(|c| c.at() as i128) {
            let worst = crate::reserve_cmds::worst_of(best, slip, buy);
            found.retain(|c| crosses(c.at(), worst as i64));
            limit = worst as i64;
            println!("at the market: the best is at {} KAS a unit; nothing beyond {} KAS a unit is taken ({slip} %)", fmt_kas(best), fmt_kas(worst));
        }
    }
    let cell = match fee_most {
        Some(h) => Cell::BilateralFee { mine: h, up_to: true },
        None => Cell::Bilateral,
    };
    println!("{}", crate::entrance::one_book_told(bound));
    told(cell).iter().for_each(|s| println!("{s}"));
    crate::entrance::watch_told(tpl.bond_bps, tpl.t.g_bps, tpl.t.late_daa, tpl.dispute_period, true).iter().for_each(|s| println!("{s}"));
    println!("{}", crate::nprice_cmds::order_words_read(a, &mut node, net, tpl.t.quiet_daa, Some(&lib), &committee, &market));
    if let Some(w) = crate::entrance::epoch_told(tpl.t.late_daa, tpl.dispute_period, crate::ccmds::committee_epoch_of(a.need("market")?)) {
        println!("{w}");
    }
    for p in &passed {
        println!("passed over: {p}");
    }
    let live = a.has("submit") && node.is_some();
    let me = p2pk_address(&fk, net);
    let mut before: Vec<TransactionOutpoint> = vec![];
    // (With a node, a step after the first waits for the funder's coins the one before gave back.)
    // (`--funding FILE` names coins the first step spends: with a node and --submit there is no second.)
    let coins_back = |node: &mut N, before: &[TransactionOutpoint]| -> R<bool> {
        if !live || before.is_empty() {
            return Ok(true);
        }
        if a.has("funding") {
            return Ok(false);
        }
        crate::node::wait_outputs(node, &me, std::time::Duration::from_secs(30), &mut |node| funding(a, net, node).map(|(_, _, fu)| !fu.is_empty() && fu.iter().all(|c| !before.contains(&c.outpoint))))
    };
    let coins_now = |node: &mut N| -> Vec<TransactionOutpoint> { funding(a, net, node).map(|(_, _, fu)| fu.iter().map(|c| c.outpoint).collect()).unwrap_or_default() };
    let (mut done, mut used, mut said_between) = (0i64, 0i64, false);
    for c in found {
        if done >= want {
            break;
        }
        if !coins_back(&mut node, &before)? {
            println!("the funder's coins the step before spent are not back in a block (after thirty seconds, or never with --funding): the order stops here; {} unit(s) of it are left", units_of(want - done));
            return Ok(());
        }
        // (The coins as they stand before this step: the next step waits for them to change, where this one sent.)
        let snap = if live { coins_now(&mut node) } else { vec![] };
        match c {
            Taken::Offer { note, position, units, at, what } => {
                if units > want - done {
                    println!("passed over: {what} at {} KAS a unit: an offered side is taken whole, and its {} unit(s) are more than the {} left", fmt_kas(at as i128), units_of(units), units_of(want - done));
                    continue;
                }
                // (Review T37-9: an offered side's maintenance is judged at the feed's reading alone, never at the user's
                // limit, which flatters a side bought at it; and `--force` given to the order lifts nothing of the
                // taking's refusals.)
                if !a.has("feed-log") {
                    println!("passed over: {what} at {} KAS a unit: an offered side is taken only where its maintenance is judged at the feed's reading (--feed-log FILE); at your limit it would look sounder than it stands", fmt_kas(at as i128));
                    continue;
                }
                let mut b = sub_args(a, "offer take", &["committee", "dir", "judge-stake", "feed-log", "lib", "lib-unchecked", "registry", "registry-unchecked"], Some("KpfOfferTakeBilateral"));
                b.set("offer", &note);
                b.set("position", &position);
                match offer_take_cmd(&b) {
                    Ok(()) => {
                        done += units;
                        before = snap;
                        println!("{word} {} unit(s) at {} KAS a unit: {what} is taken{}", units_of(units), fmt_kas(at as i128), if done < want { format!("; {} unit(s) of the order are left", units_of(want - done)) } else { String::new() });
                    }
                    Err(x) => println!("passed over: {what} at {} KAS a unit: {x}", fmt_kas(at as i128)),
                }
            }
            Taken::Order { file, o, value, book, landed } => {
                let n = (want - done).min(o.left);
                let m = kpf_protocol::bilateral::share(margin, n, want);
                // (The crossing order at the level's price and fee: its number is exactly what this side pays there, so
                // that whoever rests, the same fee is written. docs/DESIGN-ONE-BOOK.md, 8 and 11, 2.)
                let pays = taker_pays(o.fee);
                let mine = BilateralOrder { tpl: book.hash(), owner: fk, direction: BilateralOrder::way_facing(way, marked, true), left: n, price: o.price, margin: m, tip: 0, counter_margin: int_or(a, "counter-margin-bps", 0)?, margin_cap: int_or(a, "margin-cap-bps", 0)?, min_fill: n, expiry: 0, fee: pays, first: 0, seed: fresh_seed() };
                let (long, lv, short, sv) = if buy { (&mine, mine.value(), &o, value) } else { (&o, value, &mine, mine.value()) };
                let level = format!("the resting order at {} KAS ({} unit(s) left)", fmt_kas(o.price as i128), units_of(o.left));
                let rested = landed.unwrap_or(0) as i64;
                let checked = kpf_protocol::bilateral::bilateral_match_at(&book.terms, long, lv, short, sv, n, o.price, if buy { [now, rested] } else { [rested, now] });
                if let Err(x) = checked {
                    println!("passed over: {level}: your order of {} unit(s) at its price with {} KAS of margin would not match it: {x}", units_of(n), fmt_kas(m as i128));
                    continue;
                }
                if !said_between {
                    println!("{BETWEEN_THE_TWO}");
                    said_between = true;
                }
                println!("{level}: your order of {} unit(s) at {} KAS, its least fill all of it, with {} KAS of margin; then the match", units_of(n), fmt_kas(o.price as i128), fmt_kas(m as i128));
                let mut b = sub_args(a, "order place", &["market", "lib", "lib-unchecked", "anchor", "registry", "registry-unchecked", "market-unchecked", "counter-margin-bps", "margin-cap-bps", "dispute-period", "bond-bps", "market-only", "committee", "dir", "judge-stake", "small", "force"], Some("KpfOrderPlace"));
                // (An anchor's file is spent by the first order: with a node the next is found there.)
                if node.is_some() {
                    b.unset("anchor");
                }
                b.set("direction", if buy { "long" } else { "short" });
                b.set("fee-bps", &fmt_units(pays as i128, 100));
                if pays != 0 {
                    println!("the level asks a holding fee: {} (your order's number is exactly that, so that whoever rests, it is the fee written)", fee_words(pays));
                }
                b.set("units", &format!("{n}s"));
                b.set("min-fill", &format!("{n}s"));
                b.set("price", &format!("{}s", o.price));
                b.set("margin", &format!("{m}s"));
                // (Review T37-10: a crossing order ends a few max delays on, so that one whose match failed or was never
                // sent is not matched hours later at a stale price, and anyone may refund it from then.)
                let expiry = now + CROSSING_LIFE * tpl.t.late_daa;
                b.set("expiry", &expiry.to_string());
                let Some(placed) = place(&b, false)? else {
                    println!("the order's file was not written (--no-save): its match is not sent; the order stops here");
                    return Ok(());
                };
                used += m;
                if live {
                    let at = p2sh_address(&crate::files::ObjFile::load(&placed)?.redeem, net);
                    let landed = crate::node::wait_outputs(&mut node, &at, std::time::Duration::from_secs(30), &mut |node| Ok(load(&placed, node, net).is_ok_and(|l| l.f.daa.is_some())))?;
                    if !landed {
                        println!("your order ({placed}) is in no block after thirty seconds: its match is not sent. Match it (`order match --long FILE --short FILE --price KAS`) or cancel it (`order cancel --order {placed}`); it ends at DAA {expiry}, from which anyone may refund it. The order stops here");
                        return Ok(());
                    }
                }
                let mut b = sub_args(a, "order match", &["small"], Some("KpfOrderMatch"));
                b.set(if buy { "long" } else { "short" }, &placed);
                b.set(if buy { "short" } else { "long" }, &file);
                b.set("units", &format!("{n}s"));
                b.set("price", &format!("{}s", o.price));
                match match_cmd(&b) {
                    Ok(()) => {
                        done += n;
                        before = snap;
                        println!("{word} {} unit(s) at {} KAS a unit: a bilateral position with the owner of that order{}", units_of(n), fmt_kas(o.price as i128), if done < want { format!("; {} unit(s) of the order are left", units_of(want - done)) } else { String::new() });
                    }
                    Err(x) => {
                        println!("the match was not sent: {x}");
                        println!("YOUR ORDER RESTS at {} KAS ({placed}) until DAA {expiry}: `order cancel --order {placed}` takes it off now; from DAA {expiry} anyone may refund it (`order refund --order {placed}`). The order stops here; {} unit(s) of it are left", fmt_kas(o.price as i128), units_of(want - done));
                        return Ok(());
                    }
                }
            }
            Taken::Behind { file, o, value, book, landed } => {
                // (An order behind a reserve, at its rest's end: an order of yours at its price and fee, its least fill
                // all of it, and at once their match by the match of a side behind and the reserve's take. Reviews IR20-2
                // and IR20-6.)
                let n = (want - done).min(o.left);
                let level = format!("the order behind the reserve {} at {} KAS ({} unit(s) left)", &to_hex(&o.sid)[..16], fmt_kas(o.price as i128), units_of(o.left));
                if n < o.min_fill && n != o.left {
                    println!("passed over: {level}: a match takes {} unit(s) of it at the least, or all it has left; {} are wanted", units_of(o.min_fill), units_of(n));
                    continue;
                }
                let m = kpf_protocol::bilateral::share(margin, n, want);
                let pays = taker_pays(o.fee);
                let mine = BilateralOrder { tpl: book.hash(), owner: fk, direction: BilateralOrder::way_facing(way, marked, true), left: n, price: o.price, margin: m, tip: 0, counter_margin: int_or(a, "counter-margin-bps", 0)?, margin_cap: int_or(a, "margin-cap-bps", 0)?, min_fill: n, expiry: 0, fee: pays, first: 0, seed: fresh_seed() };
                let (reserve, take, mscript) = match crate::either_cmds::behind_taken(a, dir, &o, landed, &book, &kpf_protocol::either::EitherOrder::of_side(&mine), mine.value(), value, n, now) {
                    Ok(x) => x,
                    Err(why) => {
                        println!("passed over: {level}: {why}");
                        continue;
                    }
                };
                if !said_between {
                    println!("{BETWEEN_THE_TWO}");
                    said_between = true;
                }
                println!("{level}: your order of {} unit(s) at {} KAS, its least fill all of it, with {} KAS of margin; then the match, with the reserve's take (the exposure rule: its rest ended)", units_of(n), fmt_kas(o.price as i128), fmt_kas(m as i128));
                let mut b = sub_args(a, "order place", &["market", "lib", "lib-unchecked", "anchor", "registry", "registry-unchecked", "market-unchecked", "counter-margin-bps", "margin-cap-bps", "dispute-period", "bond-bps", "market-only", "committee", "dir", "judge-stake", "small", "force"], Some("KpfOrderPlace"));
                if node.is_some() {
                    b.unset("anchor");
                }
                b.set("direction", if buy { "long" } else { "short" });
                b.set("fee-bps", &fmt_units(pays as i128, 100));
                if pays != 0 {
                    println!("the level asks a holding fee: {} (your order's number is exactly that, so that it is the fee written)", fee_words(pays));
                }
                b.set("units", &format!("{n}s"));
                b.set("min-fill", &format!("{n}s"));
                b.set("price", &format!("{}s", o.price));
                b.set("margin", &format!("{m}s"));
                let expiry = now + CROSSING_LIFE * tpl.t.late_daa;
                b.set("expiry", &expiry.to_string());
                let Some(placed) = place(&b, false)? else {
                    println!("the order's file was not written (--no-save): its match is not sent; the order stops here");
                    return Ok(());
                };
                used += m;
                if live {
                    let at = p2sh_address(&crate::files::ObjFile::load(&placed)?.redeem, net);
                    let landed = crate::node::wait_outputs(&mut node, &at, std::time::Duration::from_secs(30), &mut |node| Ok(load(&placed, node, net).is_ok_and(|l| l.f.daa.is_some())))?;
                    if !landed {
                        println!("your order ({placed}) is in no block after thirty seconds: its match is not sent. Match it (`order match --long FILE --short FILE --reserve {reserve} --take {take} --script {mscript}`) or cancel it (`order cancel --order {placed}`); it ends at DAA {expiry}, from which anyone may refund it. The order stops here");
                        return Ok(());
                    }
                }
                let mut b = sub_args(a, "order match", &["small"], None);
                b.set(if buy { "long" } else { "short" }, &placed);
                b.set(if buy { "short" } else { "long" }, &file);
                b.set("reserve", &reserve);
                b.set("take", &take);
                b.set("script", &mscript);
                b.set("units", &format!("{n}s"));
                b.set("price", &format!("{}s", o.price));
                match crate::either_cmds::route("order match", &b).unwrap_or_else(|| Err("not an order of the one book".into())) {
                    Ok(()) => {
                        done += n;
                        before = snap;
                        println!("{word} {} unit(s) at {} KAS a unit: a position with a side behind the reserve {}{}", units_of(n), fmt_kas(o.price as i128), &to_hex(&o.sid)[..16], if done < want { format!("; {} unit(s) of the order are left", units_of(want - done)) } else { String::new() });
                    }
                    Err(x) => {
                        println!("the match was not sent: {x}");
                        println!("YOUR ORDER RESTS at {} KAS ({placed}) until DAA {expiry}: `order cancel --order {placed}` takes it off now; from DAA {expiry} anyone may refund it (`order refund --order {placed}`). The order stops here; {} unit(s) of it are left", fmt_kas(o.price as i128), units_of(want - done));
                        return Ok(());
                    }
                }
            }
        }
    }
    if done < want {
        let left = want - done;
        if a.has("rest") {
            if !coins_back(&mut node, &before)? {
                println!("the coins the step before gave back are in no block after thirty seconds: nothing rests; {} unit(s) of the order are left", units_of(left));
                return Ok(());
            }
            println!("what is left rests: your order of {} unit(s) at {} KAS (--rest)", units_of(left), fmt_kas(limit as i128));
            let mut b = sub_args(a, "order place", &["market", "lib", "lib-unchecked", "anchor", "registry", "registry-unchecked", "market-unchecked", "counter-margin-bps", "margin-cap-bps", "dispute-period", "bond-bps", "market-only", "committee", "dir", "judge-stake", "tip", "min-fill", "expiry", "days", "small", "force"], Some("KpfOrderPlace"));
            if node.is_some() && done > 0 {
                b.unset("anchor");
            }
            b.set("direction", if buy { "long" } else { "short" });
            b.set("units", &format!("{left}s"));
            b.set("price", &format!("{limit}s"));
            b.set("margin", &format!("{}s", margin - used));
            place(&b, false)?;
        } else {
            println!("{} unit(s) of the order are left{}: --rest places them as your order at the limit (`order place --direction {} --units {} --price {} --margin {} ...`)", units_of(left), if done == 0 { ", nothing crosses" } else { "; nothing else crosses" }, if buy { "long" } else { "short" }, units_of(left), if at_market { "KAS".into() } else { fmt_kas(limit as i128) }, fmt_kas((margin - used) as i128));
        }
    }
    if done > 0 {
        println!("the order: {} of {} unit(s) {word}", units_of(done), units_of(want));
    }
    Ok(())
}

/// `order cancel` (its owner, `by_owner`) and `order refund` (anyone, after its end). An end shows an input that landed at or
/// after it: where the funder has none, with `--submit` and a node it sends itself one first (`fresh_coin_at`).
pub fn cancel_cmd(a: &Args, by_owner: bool) -> R<()> {
    let net = opts(a, &["order", "script"])?;
    let mut node = connect(a)?;
    let (l, o, _) = order_at(a.need("order")?, &mut node, net)?;
    order_ended(a, by_owner, net, &mut node, &l, o)
}

/// The order `o` of the file `l` ended by `KpfOrderCancel`, which reads the order's fields and its template's hash alone:
/// by its owner's key (`by_owner`) or by anyone after its end. Of a market's order (`cancel_cmd`) and of a series' order
/// (`option_cmds`: live run 44, its eighth finding).
pub(crate) fn order_ended(a: &Args, by_owner: bool, net: Network, node: &mut N, l: &Loaded, o: BilateralOrder) -> R<()> {
    let step = |node: &mut N| -> R<()> {
        let (fk, keys, fu) = funding(a, net, node)?;
        let p = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
        let b = if by_owner {
            let script = script_in(a, &l.lib, "KpfOrderCancelOwner", node, net)?;
            let b = tb::bilateral_cancel(&l.lib, &live(&l, o), &script, p).map_err(e)?;
            println!("all it holds, {} KAS, back to its owner {}", fmt_kas(l.f.amount as i128), p2pk_address(&o.owner, net));
            b
        } else {
            let script = script_in(a, &l.lib, "KpfOrderCancelRefund", node, net)?;
            let (b, to_owner, k) = tb::bilateral_refund(&l.lib, &live(&l, o), &script, p).map_err(e)?;
            println!("its owner is paid {} KAS; the sender keeps {} KAS of its tip", fmt_kas(to_owner as i128), fmt_kas(k as i128));
            b
        };
        let sg = b.sign(&keys).map_err(e)?;
        sent(a, if by_owner { "order cancel" } else { "order refund" }, &sg, net, node, &l.lib, &[Made2::Script(1, "KpfOrderCancel")])
    };
    match step(&mut *node) {
        Err(x) if !by_owner && x.contains(LATE_COIN) && a.has("submit") && node.is_some() => {
            println!("the order's end asks a coin that landed at or after it, and the funder has none: it sends itself one");
            fresh_coin_at(a, o.expiry)?;
            step(node)
        }
        r => r,
    }
}

/// `position deposit`: anyone adds to a side's margin. What is done on the position at will shows an input that landed at or
/// after its time: where the funder has none, with `--submit` and a node it sends itself one first.
pub fn deposit_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["position", "side", "amount", "script", "lib", "lib-unchecked", "registry", "registry-unchecked"])?;
    let mut node = connect(a)?;
    let (l, x) = position_at(a, &mut node, net)?;
    // (The time written is the position's landing and its max delay: the script reads where it landed.)
    let landed = l.f.known_daa()?;
    let side = side_of(a.need("side")?)?;
    let amount = price(a, "amount")?;
    if amount < NOTE_MIN {
        return Err("an addition is 0.2 KAS or more (docs/DESIGN-BILATERAL-STEP1.md 10, S5)".into());
    }
    let script = script_in(a, &l.lib, "KpfBiDeposit", &mut node, net)?;
    let pos = OLive { daa: landed, ..live(&l, x.clone()) };
    let step = |node: &mut N| -> R<()> {
        let (fk, keys, fu) = funding(a, net, node)?;
        crate::partial::coins_in_checked(a, &l.lib, l.f.covenant_id)?;
        let (b, next) = tb::bilateral_deposit(&l.lib, &pos, &script, side, amount, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
        println!("{} KAS added to side {}; the position cooldown is DAA {}", fmt_kas(amount as i128), crate::tcmds::word(side), next.cooldown);
        let sg = b.sign(&keys).map_err(e)?;
        sent(a, "position deposit", &sg, net, node, &l.lib, &[Made2::Obj(0, BilateralObj::Position(next), None), Made2::Script(1, "KpfBiDeposit")])
    };
    match step(&mut node) {
        Err(m) if m.contains(LATE_COIN) && a.has("submit") && node.is_some() => {
            println!("the position's time asks a coin that landed at or after it, and the funder has none: it sends itself one");
            fresh_coin_at(a, x.cooldown)?;
            step(&mut node)
        }
        r => r,
    }
}

/// `position close --both`: both users sign (`--key` twice, or the funder and `--key`); the position is paid out as they say, and
/// the two parts are all it holds (review T28-6): nothing of it goes to whoever funds the close.
pub fn close_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["position", "to-a", "to-b", "script"])?;
    let mut node = connect(a)?;
    let (l, x) = position_to_close(a, &mut node, net)?;
    let (to_a, to_b) = (price(a, "to-a")?, price(a, "to-b")?);
    both_paid(l.f.amount as i64, to_a, to_b).map_err(|m| format!("REFUSED: {m}. The position holds {} KAS: --to-a and --to-b are all of it", fmt_kas(l.f.amount as i128)))?;
    let script = script_in(a, &l.lib, "KpfBiCloseBoth", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let b = tb::bilateral_close_both(&l.lib, &live(&l, x.clone()), &script, to_a, to_b, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("A ({}) is paid {} KAS and B ({}) {} KAS: all the position holds", p2pk_address(&x.a_key, net), fmt_kas(to_a as i128), p2pk_address(&x.b_key, net), fmt_kas(to_b as i128));
    let sg = b.sign(&keys).map_err(e)?;
    sent(a, "position close --both", &sg, net, &mut node, &l.lib, &[Made2::Script(1, "KpfBiCloseBoth")])
}

// ================================================================ step 2 (docs/DESIGN-BILATERAL-STEP2.md 6.3; its section 10 holds)
//
// The statements on a bilateral position (`position withdraw`, `position close`, `position liquidate`), what follows them (`statement dispute`,
// `statement answer`, `statement apply`, `statement void`, `statement lapse`, `statement dismiss`), a side handed on (`position hand-over`, partly signed,
// then `key sign`), and one pass over one position or statement (`executor run`). The common part of the reserve-backed
// family's `statement *` commands is their builders' (`thin_build::point_dispute`, `stated_apply`, `stated_void`,
// `point_lapse`, `point_dismiss`, `answer_row_at`), which these commands use as they are (through `bilateral_build`'s names
// for them); the reserve-backed commands themselves read files of `posobj`, which knows no object of two (step 1, 11).

/// The format of a partly signed transaction of two (`position hand-over --partial`), which `key sign` reads.
pub const BILATERAL_PARTIAL: &str = "kpf-two-partial/1";

/// An anchor of a bilateral registry: `--anchor FILE` (a bilateral anchor's file), held to the registry `--registry`
/// (the file of its genesis, read and held to bilateral anchors of `lib` and nothing else); or, without `--anchor`, one
/// of that registry found at the node. An `--anchor` the node does not hold (another transaction spent it since its
/// file was written: live run 38) gives way to one of `--registry` found at the node, said in one line. As
/// `tcmds::anchor_of` (review T1b, F14), for anchors of tag 28.
pub(crate) fn anchor_bilateral_of(a: &Args, lib: &[u8; 32], node: &mut N, net: Network) -> R<Anchor> {
    let checked = |path: &str| -> R<[u8; 32]> {
        let id = tb::bilateral_registry_check(&tx_file(path)?, lib).map_err(|x| format!("{path}: {x}"))?;
        println!("registry {}: its genesis writes bilateral anchors of this library and nothing else under its id", to_hex(&id));
        Ok(id)
    };
    // (One of the registry `id` at the node, none a transaction waiting there spends where another is free: `found`.)
    let at_the_node = |node: &mut N, id: &[u8; 32]| -> R<Anchor> {
        let f = found(node, net, pinned::kit().object(lib, &anchor_bilateral_hash()), id, "anchor of the bilateral registry", "anchor")?;
        if f.amount < ANCHOR_VALUE_MIN {
            return Err("the anchor found holds less than an anchor does".into());
        }
        println!("anchor: the one at {}:{}, found at the node", f.op.transaction_id, f.op.index);
        Ok(OLive { s: (), value: f.amount, id: Some(f.covenant_id), op: f.op, daa: f.daa.unwrap_or(0) })
    };
    if !a.has("anchor") {
        let path = a.get("registry").ok_or("give --anchor FILE, or --registry REGISTRY-tx.json and --node URL to find an anchor of that registry at the node")?;
        let id = checked(path)?;
        return at_the_node(node, &id);
    }
    // (The file first, then the node: an anchor the node does not hold is not refused before it is known whether the
    // registry is checked, which lets another of it be taken.)
    let path = a.need("anchor")?;
    let mut l = load(path, &mut None, net)?;
    if !matches!(l.obj, BilateralObj::Anchor) {
        return Err(format!("--anchor is an {}, not a bilateral anchor (an anchor of a registry of the reserve-backed form is no way in: docs/DESIGN-BILATERAL-STEP2.md 1.1)", l.obj.kind()));
    }
    if l.lib != *lib {
        return Err("--anchor is of another library".into());
    }
    let registry = match a.get("registry") {
        Some(p) => Some(checked(p)?),
        None if a.has("registry-unchecked") => None,
        None => return Err("REFUSED: the anchor's registry is not checked. Give the file of the registry's genesis transaction (--registry <txid>-tx.json: `library create --form bilateral` writes it), which is read and held to bilateral anchors and nothing else; or --registry-unchecked, if you checked it yourself".into()),
    };
    let of_registry = |l: &Loaded, id: &[u8; 32]| -> R<()> {
        if l.f.covenant_id.as_bytes() != *id {
            return Err("REFUSED: --anchor is not of the registry --registry begins".into());
        }
        Ok(())
    };
    if let Some(n) = node.as_mut() {
        if !at_node(n, &mut l.f, net)? {
            let gone = format!("--anchor {path} ({}:{}) is not at the node (spent, or not yet in a block)", l.f.op.transaction_id, l.f.op.index);
            let Some(id) = registry else {
                return Err(format!("{gone}. Give --registry REGISTRY-tx.json in place of --registry-unchecked, and another anchor of that registry is found at the node"));
            };
            of_registry(&l, &id)?;
            println!("{gone}: another anchor of the registry is found there in its place");
            return at_the_node(node, &id);
        }
        if l.f.amount < ANCHOR_VALUE_MIN {
            return Err(format!("{path}: REFUSED: the anchor holds {} KAS at the node, less than an anchor does", fmt_kas(l.f.amount as i128)));
        }
    }
    match registry {
        Some(id) => of_registry(&l, &id)?,
        None => println!("WARNING: the registry of this anchor ({}) was NOT checked (--registry-unchecked)", l.f.covenant_id),
    }
    Ok(live(&l, ()))
}

/// The time and the price a statement of the max delay `late` is of (`KpfBiState` takes a time of the members' grid
/// alone; review T31-9), as the reserve-backed family's (`reserve_cmds::stated_t0`): `--t0 DAA`, refused off the grid (`on_grid`),
/// and `--price KAS`; or the feed's last reading on the grid no older than the max delay less sixty DAA, else the next
/// (`--feed-log FILE`, docs 15.23; `reserve_cmds::grid_tick_pick`), its time and its reading. With neither time, the node's:
/// the last time of the grid that leaves sixty DAA of the max delay, or the next, waited for.
pub(crate) fn tick_of(a: &Args, node: &mut N, late: i64) -> R<(i64, i64)> {
    let t0 = crate::reserve_cmds::stated_t0(a, node, late)?;
    let p = if !a.has("price") && a.has("feed-log") { crate::reserve_cmds::grid_tick_pick(a, node, late)?.1 } else { price_of(a)? };
    Ok((t0, p))
}

/// Review T29-4: a price typed by hand (`--price`) is held to the feed's last reading (`--feed-log`), or where there is
/// none to `reference` (a statement's own price, for a watch or a dispute): one further than the position's tolerance
/// (`g_bps`) from it is refused unless `--force`. With neither, a statement's price is refused unless `--force`: a
/// price checked against nothing is answered wrong where it is typed wrong, and its bond is lost. The feed's own
/// reading (`--feed-log` and no `--price`) is used as it is.
///
/// `feed`: the feed's reading the price is held to where there is `--feed-log` (a statement's: the grid time it
/// is of, `reserve_cmds::grid_tick_pick`; a watch's or a dispute's: the last reading, `reserve_cmds::tick_pick`).
fn price_checked(a: &Args, p: i64, g_bps: i64, feed: Option<i64>, reference: Option<(i64, &str)>) -> R<()> {
    // (`--next-grid`: the price is the feed's own reading of the statement's time, as `--feed-log` with no `--price`.)
    if !a.has("price") || crate::next_grid::given() {
        return Ok(());
    }
    let (r, what) = if let Some(f) = feed {
        (f, "the feed's last reading")
    } else if let Some(x) = reference {
        x
    } else if a.has("force") {
        println!("WARNING: --price {} KAS is held to nothing (no --feed-log): taken as it is (--force)", fmt_kas(p as i128));
        return Ok(());
    } else {
        return Err(format!("REFUSED: --price {} KAS is held to nothing: give --feed-log FILE (the feed's last reading), and the price is held to it within the position's tolerance ({g_bps} basis points). A price typed wrong is answered wrong: the bond lost and the side's cooldown written for two lives. --force if you mean it. Nothing is sent", fmt_kas(p as i128)));
    };
    let off = (p as i128 - r as i128).abs() * 10_000;
    if off <= r as i128 * g_bps as i128 {
        return Ok(());
    }
    let bps = off / (r as i128).max(1);
    if a.has("force") {
        println!("WARNING: --price {} KAS is {bps} basis points from {what} ({} KAS), beyond the tolerance of {g_bps}: taken as it is (--force)", fmt_kas(p as i128), fmt_kas(r as i128));
        return Ok(());
    }
    Err(format!("REFUSED: --price {} KAS is {bps} basis points from {what} ({} KAS), beyond the position's tolerance of {g_bps}: a typing error is answered against you and costs the bond. Nothing is sent; --force if that is the market", fmt_kas(p as i128), fmt_kas(r as i128)))
}

/// Review T35-4: `--feed-log FILE` is the log of one feed and names no market. On a position whose legs are of several
/// markets its reading would be held against every market's price: refused.
fn one_market_log(a: &Args, x: &Bilateral) -> R<()> {
    if !a.has("feed-log") {
        return Ok(());
    }
    let mut ms: Vec<[u8; 32]> = vec![];
    for l in &x.legs {
        if !ms.contains(&l.market) {
            ms.push(l.market);
        }
    }
    if ms.len() > 1 {
        return Err(format!("REFUSED: --feed-log FILE is the log of one feed and names no market, and this position's legs are of {} markets: its reading would be held against every market's price. Give --price KAS once a market, in the order its legs name them, each held to its own feed by you, and --force. Nothing is sent", ms.len()));
    }
    Ok(())
}

/// The feed's reading of its last grid time where there is `--feed-log` (a watch's or a dispute's reference).
fn last_tick(a: &Args) -> R<Option<i64>> {
    Ok(if a.has("feed-log") { Some(crate::reserve_cmds::tick_pick(a)?.1) } else { None })
}

/// The price: `--price KAS`, or the feed's reading of its last grid time (`--feed-log FILE`).
fn price_of(a: &Args) -> R<i64> {
    if a.has("price") {
        price(a, "price")
    } else if a.has("feed-log") {
        Ok(crate::reserve_cmds::tick_pick(a)?.1)
    } else {
        Err("give --price KAS (the price of the statement's time), or --feed-log FILE (the feed's last reading)".into())
    }
}

/// The statement of the file at `path`: what it binds, the statement and its words, and the disputed point if any.
#[allow(clippy::type_complexity)]
pub(crate) fn stated_at(path: &str, node: &mut N, net: Network) -> R<(Loaded, Bilateral, Statement, Vec<u8>, Option<Pointed>)> {
    let l = load(path, node, net)?;
    match l.obj.clone() {
        BilateralObj::Statement { on, st, said } => Ok((l, on, st, said, None)),
        BilateralObj::Pointed { on, q, said } => Ok((l, on, q.st, said, Some(q))),
        o => Err(format!("{path} is an {}, not a bilateral statement", o.kind())),
    }
}

pub(crate) fn side_word(side: i64) -> &'static str {
    if side == SIDE_A {
        "A"
    } else {
        "B"
    }
}

pub(crate) fn kind_word(kind: i64) -> &'static str {
    match kind {
        KIND_POSITION_WITHDRAW => "a withdrawal (kind 2)",
        KIND_POSITION_LIQUIDATE => "a liquidation (kind 3)",
        _ => "a close alone (kind 4)",
    }
}

/// What a statement says of itself, before it is sent or when it is watched.
fn show_stated(on: &Bilateral, st: &Statement, tk: &PosWithdraw, landed: Option<u64>) {
    let stater = stater_of(st.kind, tk.side);
    println!("{} on side {}, stated by side {} at the price {} KAS of DAA {}; bond {} KAS", kind_word(st.kind), side_word(tk.side), side_word(stater), tk.rows.last().map(|r| fmt_kas(r.a as i128)).unwrap_or_default(), st.t0, fmt_kas(st.bond as i128));
    println!("side {}'s cooldown is written into the position it binds: it states nothing of a time before DAA {}, whatever becomes of this statement (docs/DESIGN-BILATERAL-STEP2.md 10, U2)", side_word(stater), on.time_of(stater).unwrap_or(0));
    if st.kind == KIND_POSITION_WITHDRAW && tk.cut() != 0 {
        if let Some(l) = on.legs.first() {
            println!("a part: the leg is cut by {} of its {} units, {} stay (docs/DESIGN-PORTS-LIVE.md 3.3)", fmt_units(tk.cut() as i128, l.scale as i128), fmt_units(l.size as i128, l.scale as i128), fmt_units((l.size - tk.cut()) as i128, l.scale as i128));
        }
    }
    for (i, o) in st.outs.list().iter().enumerate() {
        if o.key {
            println!("  entry {i}: {} KAS to {}", fmt_kas(o.value as i128), if o.to == on.a_key { "A" } else if o.to == on.b_key { "B" } else { "another key" });
        } else {
            println!("  entry {i}: the position goes on, holding {} KAS", fmt_kas(o.value as i128));
        }
    }
    if let Some(d) = landed {
        println!("applied by anyone once it stood {} DAA nobody disputing it (from DAA {}); disputed by DAA {} at the latest", st.dispute_period, d as i64 + st.dispute_period, st.last_dispute());
    }
}

/// The leg `--leg K` names of a part (docs/DESIGN-LAYOUT-W3.md, 3.1: any leg, 1 by default), held to the position's legs.
pub(crate) fn part_leg(a: &Args, x: &Bilateral) -> R<i64> {
    let k = int_or(a, "leg", 1)?;
    if k < 1 || k as usize > x.legs.len() {
        return Err(format!("REFUSED: --leg {k}: the position has {} leg(s), 1 to {}. Nothing is sent", x.legs.len(), x.legs.len()));
    }
    Ok(k)
}

/// The units `--cut` says of a part (docs/DESIGN-LAYOUT-W3.md, 3.1), 0 where it is not said: of `position withdraw` alone,
/// of leg `--leg K` (any leg, with a holding fee or without; 1 by default), 1 to n - 1 of its n units, read as `--units` of
/// an order (decimal units of the market's scale, or base units with the suffix `s`).
pub(crate) fn part_units(a: &Args, kind: i64, x: &Bilateral) -> R<i64> {
    if !a.has("cut") {
        return Ok(0);
    }
    if kind != KIND_POSITION_WITHDRAW {
        return Err("--cut is of `position withdraw` (a part: `position exit --units N`)".into());
    }
    let k = part_leg(a, x)?;
    let l = &x.legs[k as usize - 1];
    let u = parse_amount(a.need("cut")?, l.scale).map_err(|m| format!("--cut: {m}"))?;
    if u >= l.size {
        return Err(format!("REFUSED: a cut of all the leg's {} units is a close: `position exit --now`. Nothing is sent", fmt_units(l.size as i128, l.scale as i128)));
    }
    if u <= 0 {
        return Err("REFUSED: --cut is 1 unit (in base units) to all the leg's units less one. Nothing is sent".into());
    }
    if l.dir != LONG && l.dir != SHORT {
        return Err("REFUSED: a part cuts a futures leg. Nothing is sent".into());
    }
    Ok(u)
}

/// Which exit tickets a withdrawal of `side` (a part where `part`) ends, and why (docs/DESIGN-EXIT-ONE.md 2.2; the founder's
/// decision: the user's own operations take priority over its tickets): told before it is signed.
pub(crate) fn tickets_ended(side: i64, part: bool) -> String {
    let (me, other) = (side_word(side), side_word(3 - side));
    let what = if part { "a part" } else { "a withdrawal" };
    format!("TICKETS: {what} of side {me} ends side {me}'s own exit ticket when it is stated, whatever becomes of it: its time is written into the position the statement binds, and the ticket binds the side's time (your own operation takes priority over your ticket). Side {other}'s ticket stands: a ticket binds no units, entries or margins, and the other side's time is no longer raised (docs/DESIGN-LAYOUT-W3.md, 4.1: EXIT-ONE's (D) retired){}; a standing offer of side {me} ends as its ticket does, when it is stated (the offer's note binds the side's time), and one of side {other} when it is applied (review IR16-4). Your loop places your ticket again at the levels it keeps (`exits.json`) once the position after it is read; without a loop, place it again (`position exit --stop ... --take ...`)", if part { format!(", a level of side {other}'s that keeps more units of the cut leg than stay cutting nothing") } else { String::new() })
}

/// What a part tells before it is signed (docs/DESIGN-LAYOUT-W3.md, 3.1): the leg cut, the units cut and kept, what is taken
/// out and the most, the floor on what stays, the counter margins scaled by the notional that stays, the tickets it ends.
#[allow(clippy::too_many_arguments)]
fn part_told(x: &Bilateral, side: i64, k: i64, u: i64, amount: i64, max: i64, prices: &[i64], t0: i64) {
    let l = &x.legs[k as usize - 1];
    let rows = x.trace_cut_at(prices, t0, k, u);
    let after = rows.last().and_then(|_| x.bound(KIND_POSITION_WITHDRAW, side, t0).took_cut_at(side, amount, k, u, &rows, t0));
    let units = |v: i64| fmt_units(v as i128, l.scale as i128);
    let w = x.cut_piece(k, u, prices[k as usize - 1]);
    let floor = rows.last().map(|r| x.floor_cut(side, r, w)).unwrap_or(0);
    let (ca, cb) = rows.last().map(|r| x.cut_asks(r.wa, w)).unwrap_or((x.a_counter_margin, x.b_counter_margin));
    let paid = x.bound(KIND_POSITION_WITHDRAW, side, t0).part_pays(side, amount, k, u, &rows);
    println!("A PART (docs/DESIGN-LAYOUT-W3.md 3.1): side {} cuts leg {k} by {} of its {} units at {} KAS; {} units stay, entered again at that price with every other leg at its own, and each side's gain to it is settled in its margin. The cut units leave at the new entry: they move no coin of their own. The cut is written in row {k} of the trace, and no leg is shown", side_word(side), units(u), units(l.size), fmt_kas(prices[k as usize - 1] as i128), units(l.size - u));
    println!("side {} takes out {} (the most with this cut: {} KAS); its floor on what stays: {} KAS (the maintenance and the tolerance of what stays at the price, or the counter margin side {} asked of it scaled to what stays, where that is more)", side_word(side), if amount == 0 && paid == 0 { "nothing: the position is the statement's one entry".to_string() } else if amount == 0 { "nothing".to_string() } else { format!("{} KAS", fmt_kas(amount as i128)) }, fmt_kas(max as i128), fmt_kas(floor as i128), side_word(3 - side));
    println!("the counter margins scale to what stays, rounded up: A's ask (B keeps) {} to {} KAS, B's ask (A keeps) {} to {} KAS", fmt_kas(x.a_counter_margin as i128), fmt_kas(ca as i128), fmt_kas(x.b_counter_margin as i128), fmt_kas(cb as i128));
    println!("{}", tickets_ended(side, true));
    if let Some(y) = after {
        let other = 3 - side;
        println!("THE OTHER SIDE'S MARGIN (review IR19-2): side {}'s margin scales with the leg as the counter margins do: {} KAS stay{} (its margin a unit kept; below 0.1 KAS it stays), so a false close of side {}'s stakes {} KAS against what stays, as before the part; side {} states nothing for it", side_word(other), fmt_kas(y.margin_of(other) as i128), if paid > 0 { format!(" and {} KAS are paid to its key when the part is applied", fmt_kas(paid as i128)) } else { String::new() }, side_word(side), fmt_kas(y.bond_of(side) as i128), side_word(other));
    }
    println!("THE LEAST A PART CUTS (review IR19-3): a piece worth the tolerance's share of the position's notional and 0.2 KAS at the price (this one: {} KAS)", fmt_kas(w as i128));
}

/// `position withdraw`, `position close`, `position liquidate`: a statement on `--position` of `--side` at the price of `--t0` (or of the
/// feed's reading). A withdrawal and a close alone are the side's own key's; a liquidation of a side is the other side's.
pub fn state_cmd(a: &Args, kind: i64) -> R<()> {
    let net = opts(a, &["position", "side", "amount", "leave", "cut", "leg", "market", "take", "whole", "price", "prices", "t0", "script", "force", "no-wait"])?;
    if (a.has("market") || a.has("take")) && kind != KIND_POSITION_CLOSE {
        return Err("--market and --take are of `position close` (a leg out: `position close --leg K | --market MARKET [--take KAS]`)".into());
    }
    // (A price a leg, review IR22-5: of one grid time, typed or the loop's own reading, held to nothing.)
    if a.has("prices") {
        if a.has("price") || a.has("feed-log") {
            return Err("--prices X,Y,... gives a price a leg: without --price or --feed-log".into());
        }
        if !a.has("t0") {
            return Err("--prices X,Y,... are of one grid time: give --t0 DAA".into());
        }
        if !a.has("force") {
            return Err("REFUSED: --prices X,Y,... are held to nothing (one feed's log prices one market): a price typed wrong is answered wrong, the bond lost and the side's cooldown written for two lives. --force if you mean it. Nothing is sent".into());
        }
    }
    if a.has("whole") && kind != KIND_POSITION_LIQUIDATE {
        return Err("--whole is of `position liquidate` (the whole liquidated where no step restores)".into());
    }
    let mut node = connect(a)?;
    let (l, x) = position_at(a, &mut node, net)?;
    one_market_log(a, &x)?;
    let side = side_of(a.need("side")?)?;
    // (A part, docs/DESIGN-PORTS-LIVE.md 3.3: `--cut UNITS` of the position's one leg, 1 to n - 1, as `--units` of an order.)
    let cut = part_units(a, kind, &x)?;
    // (A leg out, docs/DESIGN-LEG-OUT.md 2 and 4.5: `position close --leg K | --market MARKET [--take KAS]` is the side's
    // own withdrawal that takes that leg out whole, the position going on; without them the close of the whole.)
    let out_leg = if kind == KIND_POSITION_CLOSE && (a.has("leg") || a.has("market")) { crate::exit_cmds::leg_named(a, &x, false)? } else { None };
    if a.has("take") && out_leg.is_none() {
        return Err("--take KAS is of a leg out: `position close --leg K | --market MARKET --take KAS`".into());
    }
    if out_leg.is_some() && x.legs.len() < 2 {
        return Err("REFUSED: the position has one leg: a leg out is of a position of two legs or more, and its one leg leaves by the close of the whole (`position close` without --leg or --market). Nothing is sent".into());
    }
    let given = leg_prices(a, &x)?;
    let (t0, p) = match &given {
        Some(v) => (crate::reserve_cmds::stated_t0(a, &mut node, x.t.late_daa)?, v[0]),
        None => tick_of(a, &mut node, x.t.late_daa)?,
    };
    // (The feed's reading a typed price is held to: of the statement's grid time, where its time is the feed's; of
    // the last reading, where `--t0` is said.)
    let feed = if !a.has("feed-log") {
        None
    } else if a.has("t0") {
        Some(crate::reserve_cmds::tick_pick(a)?.1)
    } else {
        Some(crate::reserve_cmds::grid_tick_pick(a, &mut node, x.t.late_daa)?.1)
    };
    price_checked(a, p, x.t.g_bps, feed, None)?;
    if a.has("feed-log") && x.t.g_bps < 25 {
        println!("NOTE: the position's tolerance is {} basis points: two readers of one grid time differ by up to 15.5 (docs/DESIGN-BILATERAL-STEP2.md 2.8); a watcher may dispute a right statement", x.t.g_bps);
    }
    let prices = match given {
        Some(v) => {
            println!("a price a leg (--prices, held to nothing: --force): {}", v.iter().map(|p| format!("{} KAS", fmt_kas(*p as i128))).collect::<Vec<_>>().join(", "));
            v
        }
        None => market_prices(a, &x, p)?,
    };
    let stater = stater_of(kind, side);
    if t0 < x.time_of(stater).unwrap_or(0) {
        let d = x.time_of(stater).unwrap_or(0) - t0;
        return Err(format!("REFUSED: side {} states nothing of a time before DAA {} (its last statement's time and twice the longest a statement lives): {d} DAA after this one, about {} s. Nothing is sent", side_word(stater), x.time_of(stater).unwrap_or(0), d / 10 + 1));
    }
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let stater_key = x.key_of(stater).ok_or("a side is a or b")?;
    if !keys.has(&stater_key) {
        return Err(format!("REFUSED: {} is stated by side {}'s key ({}), which is not given: --key FILE (or as --funder)", kind_word(kind), side_word(stater), p2pk_address(&stater_key, net)));
    }
    let pos = live(&l, x.clone());
    let pay = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    // (Review IR16-1: a side below its maintenance less the tolerance on the whole leg is the other side's to liquidate;
    // its withdrawal, a part too, is answered wrong.)
    if kind == KIND_POSITION_WITHDRAW {
        if let Some(last) = x.trace_at(&prices, t0).last() {
            let (due, line) = x.line_at(side, last);
            if due < line {
                return Err(format!("REFUSED: side {} stands below its maintenance less the tolerance on the whole leg at {} KAS (its due {} KAS, its line {} KAS): it is side {}'s to liquidate, and its withdrawal, a part too, is answered wrong (review IR16-1). Add margin (`position deposit`), close by both (`position close --both`), or wait for the liquidation. Nothing is sent", side_word(side), fmt_kas(p as i128), fmt_kas(due as i128), fmt_kas(line as i128), side_word(3 - side)));
            }
        }
    }
    let (b, st, tk) = match kind {
        KIND_POSITION_WITHDRAW if cut != 0 => {
            let k = part_leg(a, &x)?;
            let max = x.take_max_cut_at(side, &prices, t0, k, cut);
            let mut amount = if a.has("amount") { price(a, "amount")? } else { (max - if a.has("leave") { price(a, "leave")? } else { 0 }).max(0) };
            // (Review IR16-5: what the tool would take out of itself, all above the floor on what stays or that less
            // --leave, below the least payment: a part takes nothing out then.)
            if !a.has("amount") && amount > 0 && amount < kpf_protocol::bilateral::PAY_MIN {
                println!("side {} takes out nothing: what it would take out, {} KAS, is below the least payment (0.1 KAS), and a part may take nothing out (review IR16-5)", side_word(side), fmt_kas(amount as i128));
                amount = 0;
            }
            part_told(&x, side, k, cut, amount, max, &prices, t0);
            if amount > max {
                return Err(format!("REFUSED: side {} takes out at most {} KAS with this cut at {} KAS (all above its floor on what stays): {} KAS asked. Nothing is sent", side_word(side), fmt_kas(max as i128), fmt_kas(p as i128), fmt_kas(amount as i128)));
            }
            let script = script_in(a, &l.lib, "KpfBiStateCut", &mut node, net)?;
            tb::bilateral_part_leg(&l.lib, &pos, &script, side, amount, k, cut, &prices, t0, pay).map_err(e)?
        }
        KIND_POSITION_WITHDRAW => {
            let max = x.take_max_at(side, &prices, t0);
            let amount = if a.has("amount") { price(a, "amount")? } else { (max - if a.has("leave") { price(a, "leave")? } else { 0 }).max(0) };
            println!("side {} withdraws {} KAS (the most it withdraws at {} KAS: {} KAS)", side_word(side), fmt_kas(amount as i128), fmt_kas(p as i128), fmt_kas(max as i128));
            println!("{}", tickets_ended(side, false));
            let script = script_in(a, &l.lib, "KpfBiStateWithdraw", &mut node, net)?;
            tb::bilateral_withdraw(&l.lib, &pos, &script, side, amount, &prices, t0, pay).map_err(e)?
        }
        KIND_POSITION_LIQUIDATE => liquidated(a, &x, &l.lib, &pos, &mut node, net, side, &prices, t0, pay)?,
        KIND_POSITION_CLOSE if out_leg.is_some() => {
            let k = out_leg.unwrap_or(1);
            let max = x.take_max_out_at(side, &prices, t0, k);
            let mut amount = if a.has("take") { price(a, "take")? } else { max };
            if !a.has("take") && amount > 0 && amount < kpf_protocol::bilateral::PAY_MIN {
                println!("side {} takes out nothing: what is above its floor on what stays, {} KAS, is below the least payment (0.1 KAS), and a leg out may take nothing out", side_word(side), fmt_kas(amount as i128));
                amount = 0;
            }
            if amount > max {
                return Err(format!("REFUSED: side {} takes out at most {} KAS with leg {k} out (all above its floor on what stays): {} KAS asked. Nothing is sent", side_word(side), fmt_kas(max as i128), fmt_kas(amount as i128)));
            }
            let script = part_in(a, &l.lib, "KpfBiState", &mut node, net, |s| tb::bilateral_leg_out(&l.lib, &pos, s, side, amount, k, &prices, t0, pay))?;
            let (b, st, tk) = tb::bilateral_leg_out(&l.lib, &pos, &script, side, amount, k, &prices, t0, pay).map_err(|m| format!("REFUSED: {m}. Nothing is sent"))?;
            out_told(&x, side, k, amount, max, &prices, t0, &st);
            (b, st, tk)
        }
        _ => {
            let script = part_in(a, &l.lib, "KpfBiState", &mut node, net, |s| tb::bilateral_close(&l.lib, &pos, s, side, &prices, t0, pay))?;
            let (b, st, tk, end) = tb::bilateral_close(&l.lib, &pos, &script, side, &prices, t0, pay).map_err(e)?;
            println!("the position ends: A is paid {} KAS, B {} KAS, the fee {} KAS; {} KAS to whoever applies it", fmt_kas(end.pay_a as i128), fmt_kas(end.pay_b as i128), fmt_kas(end.fee as i128), fmt_kas((end.to_applier + pos.value as i64 - x.pot()) as i128));
            (b, st, tk)
        }
    };
    let on = x.bound(st.kind, side, t0);
    show_stated(&on, &st, &tk, None);
    // (What the fee moves in the row: docs/DESIGN-SWITCHES.md, B.3.)
    for (i, l) in x.legs.iter().enumerate() {
        if let Some(f) = x.fee_of(i) {
            let (owed, next) = f.paid_to(l, t0);
            println!("the holding fee to DAA {t0} of leg {}: {} KAS, side {} pays: it moves in the row's gain{}", i + 1, fmt_kas(owed as i128), if f.a_pays(l) { "A" } else { "B" }, if kind == KIND_POSITION_WITHDRAW { format!("; applied, the leg is counted from DAA {} (whole ticks; the part of a tick stays owed)", next.from) } else { String::new() });
        }
    }
    if x.legs.len() > 1 && out_leg.is_none() {
        println!("of the whole: {} legs, one price a market of one grid time; one leg leaves alone by its leg out (`position close --leg K | --market MARKET`)", x.legs.len());
    }
    if kind == KIND_POSITION_WITHDRAW || x.legs.len() > 1 {
        println!("{}", legs_limits(x.t.late_daa, x.dispute_period));
    }
    // (Bound to its time: it lands within the max delay of t0, or it is void, 0.1 KAS and a quarter of the rest of its bond
    // lost (its stake where it lands more than twice its life late). LIVE-35, 1; DESIGN-STEP3-OFFERED.md, the section of
    // the late rule.)
    let sg = sign_bound(a, &mut node, b, &keys, Bound::Land(t0 + x.t.late_daa))?;
    let title = match kind {
        KIND_POSITION_WITHDRAW => "position withdraw",
        KIND_POSITION_LIQUIDATE => "position liquidate",
        _ if out_leg.is_some() => "position close (a leg out)",
        _ => "position close",
    };
    let landed_at = p2sh_address(&pinned::kit().object(&l.lib, &st.hash()), net);
    sent(a, title, &sg, net, &mut node, &l.lib, &[Made2::Obj(0, BilateralObj::Statement { on, st, said: tk.said() }, None), Made2::Script(1, "KpfBiState")])?;
    // (Review T35-7: one that has not landed by its time and max delay is killed, before anyone lands it late.)
    // (Review T36-3: the position's output it spends, where that landed: once another transaction takes it, the wait ends.)
    let on = l.f.daa.map(|_| (p2sh_address(&l.f.redeem, net), l.f.op));
    crate::ocmds::landed_or_killed(a, &mut node, &sg, &landed_at, on, t0 + x.t.late_daa, &keys, &fu, net)
}

/// What a leg out tells before it is signed (docs/DESIGN-LEG-OUT.md, 2 and 4.5): the leg that leaves and at what price,
/// the legs that stay entered again, what is taken out and the most, the floor on what stays, the counter margins and the
/// other side's margin scaled by the notional that stays (`f` paid to it), the count, the tickets.
#[allow(clippy::too_many_arguments)]
fn out_told(x: &Bilateral, side: i64, k: i64, amount: i64, max: i64, prices: &[i64], t0: i64, st: &Statement) {
    let l = &x.legs[k as usize - 1];
    let rows = x.trace_without_at(prices, k, t0);
    let w = kpf_protocol::bilateral::worth(l.size, prices[k as usize - 1], l.scale);
    let floor = rows.last().map(|r| x.floor_cut(side, r, w)).unwrap_or(0);
    let b = x.bound(KIND_POSITION_WITHDRAW, side, t0);
    let after = b.took_out_at(side, amount, k, &rows, t0);
    let paid = b.out_pays(side, amount, k, &rows);
    let n = x.legs.len();
    println!("A LEG OUT (docs/DESIGN-LEG-OUT.md): side {} takes leg {k} out whole ({} units of market {}) at {} KAS, its notional {} KAS; the other {} leg(s) stay, each entered again at its market's price, and each side's gain to them is settled in its margin. The position goes on with {} leg(s){}", side_word(side), fmt_units(l.size as i128, l.scale as i128), &to_hex(&l.market)[..16], fmt_kas(prices[k as usize - 1] as i128), fmt_kas(w as i128), n - 1, n - 1, if n - 1 == 1 { " (of one leg: a ticket on it then closes it whole)" } else { "" });
    println!("side {} takes out {} (the most with leg {k} out: {} KAS); its floor on what stays: {} KAS (the maintenance and the tolerance of what stays at the prices, or the counter margin side {} asked of it scaled to what stays, where that is more)", side_word(side), if amount == 0 { "nothing".to_string() } else { format!("{} KAS", fmt_kas(amount as i128)) }, fmt_kas(max as i128), fmt_kas(floor as i128), side_word(3 - side));
    if let Some(y) = after {
        let other = 3 - side;
        println!("the counter margins scale to what stays, rounded up: A's ask {} to {} KAS, B's ask {} to {} KAS; side {}'s margin scales with them, {} KAS stay{}", fmt_kas(x.a_counter_margin as i128), fmt_kas(y.a_counter_margin as i128), fmt_kas(x.b_counter_margin as i128), fmt_kas(y.b_counter_margin as i128), side_word(other), fmt_kas(y.margin_of(other) as i128), if paid > 0 { format!(" and {} KAS (its margin on the leg) are paid to its key when the leg out is applied", fmt_kas(paid as i128)) } else { " (what it held on the leg, below 0.1 KAS, stays)".to_string() });
    }
    println!("THE LINES (docs/DESIGN-LEG-OUT.md 2.1): a leg out is answered WRONG where side {} stands below its own line on the whole, or side {} below its line (step it first, `position liquidate`); no piece least: a leg leaves once; its bond {} KAS", side_word(side), side_word(3 - side), fmt_kas(st.bond as i128));
    println!("TICKETS: a leg out by side {}'s own key writes its time, so it ends side {}'s own tickets on this position (your own operation takes priority); your loop places one again on each leg that stays at its market's levels. Side {}'s tickets stand, the one on the leg that leaves firing on nothing", side_word(side), side_word(side), side_word(3 - side));
}

/// What a step tells of side `side`'s tickets (docs/DESIGN-LAYOUT-W3.md, 2.1 and 4.1).
pub const STEP_TICKETS: &str = "TICKETS: a step writes the stepping side's time alone: it ends that side's own tickets (its own operation), and the stepped side's stand on what stays, each level keeping at most its units of the cut leg (a level that keeps as many units as stay, or more, cuts nothing; the stop of the whole stands). docs/DESIGN-LAYOUT-W3.md 4.1: a ticket follows its position through everything others do";

/// `position liquidate` (docs/DESIGN-LAYOUT-W3.md, 2): of `side`, below its line at the prices of `t0`, by the other side's
/// key. By default the least step that restores it (the largest leg whose step restores), else the whole where none
/// does or the least fee allows it; `--leg K` the least step of leg K; `--whole` the whole, refused where a step of any
/// leg restores (its end would be answered WRONG: docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS", SL.2).
#[allow(clippy::too_many_arguments)]
fn liquidated(a: &Args, x: &Bilateral, lib: &[u8; 32], pos: &OLive<Bilateral>, node: &mut N, net: Network, side: i64, prices: &[i64], t0: i64, pay: Payer) -> R<(OBuilt, Statement, PosWithdraw)> {
    let held = pos.value as i64;
    let rows = x.trace_at(prices, t0);
    let below = rows.last().is_some_and(|l| x.below_line(side, l));
    if !below {
        return Err(format!("REFUSED: side {} is not below its maintenance less the tolerance at these prices: no step and no liquidation. Nothing is sent", side_word(side)));
    }
    let whole_told = |end: &BilateralEnd| println!("the whole: the position ends: A is paid {} KAS, B {} KAS, the fee {} KAS; {} KAS to whoever applies it", fmt_kas(end.pay_a as i128), fmt_kas(end.pay_b as i128), fmt_kas(end.fee as i128), fmt_kas((end.to_applier + held - x.pot()) as i128));
    if a.has("whole") {
        if x.whole_refused(side, &rows) {
            let (_, kd) = kpf_protocol::bilateral::deepest_step_at(&x.legs, &rows);
            return Err(format!("REFUSED: a step of leg {kd} restores side {} (docs/DESIGN-LAYOUT-W3.md 2.1 and \"STEP-LEGS\", SL.2: the whole is refused where a step of any leg restores): the whole is answered WRONG there. State the step (without --whole). Nothing is sent", side_word(side)));
        }
        let script = &part_in(a, lib, "KpfBiState", node, net, |s| tb::bilateral_liquidate(lib, pos, s, side, prices, t0, pay))?;
        let (b, st, tk, end) = tb::bilateral_liquidate(lib, pos, script, side, prices, t0, pay).map_err(e)?;
        whole_told(&end);
        return Ok((b, st, tk));
    }
    let (b, st, tk, end) = if a.has("leg") {
        let k = part_leg(a, x)?;
        let refused = |m: String| format!("REFUSED: leg {k}: {m}. Nothing is sent");
        let script = &part_in(a, lib, "KpfBiState", node, net, |s| tb::bilateral_step(lib, pos, s, side, k, prices, t0, pay)).map_err(refused)?;
        let (b, st, tk) = tb::bilateral_step(lib, pos, script, side, k, prices, t0, pay).map_err(e).map_err(refused)?;
        (b, st, tk, None)
    } else {
        let of = |s: &LibScript| tb::bilateral_liq_or_step(lib, pos, s, side, prices, t0, pay)?.ok_or_else(|| kpf_protocol::error::Error::Invalid("REFUSED: the side is not below its line. Nothing is sent".into()));
        let script = part_in(a, lib, "KpfBiState", node, net, of)?;
        of(&script).map_err(e)?
    };
    match end {
        Some(end) => {
            println!("no step restores side {} at these prices{}: the whole", side_word(side), if rate_down(rows.last().map(|r| r.wa.max(r.wb)).unwrap_or(0), x.t.liq_fee_bps) <= STEP_FEE_MIN { " (or the least fee of a step reaches the whole's fee)" } else { "" });
            whole_told(&end);
        }
        None => {
            let k = tk.cut_k() as usize;
            let l = &x.legs[k - 1];
            let after = x.bound(KIND_POSITION_LIQUIDATE, side, t0).step_after(&tk, t0).ok_or("the position after the step")?;
            let w = 3 - side;
            println!("a step (docs/DESIGN-LAYOUT-W3.md, 2): leg {k} cut by {} of its {} units, the least that leaves side {} at its floor on what stays after the fee; the fee {} KAS (the liquidation rate of the cut, {} KAS at the least, the whole's at the most)", fmt_units(tk.cut() as i128, l.scale as i128), fmt_units(l.size as i128, l.scale as i128), side_word(side), fmt_kas(tk.amount as i128), fmt_kas(STEP_FEE_MIN as i128));
            println!("  side {} keeps {} KAS on {} units; side {} is paid {} KAS at the apply (the fee and its margin on the cut units{}), keeps {} KAS, and steps again from DAA {} (t0 + 701)", side_word(side), fmt_kas(after.margin_of(side) as i128), fmt_units((l.size - tk.cut()) as i128, l.scale as i128), side_word(w), fmt_kas(st.outs.list().get(1).map(|o| o.value).unwrap_or(0) as i128), if st.outs.list().len() == 1 { "; below a payment, the fee goes into its margin" } else { "" }, fmt_kas(after.margin_of(w) as i128), after.time_of(w).unwrap_or(0));
            println!("{STEP_TICKETS}");
        }
    }
    Ok((b, st, tk))
}

/// The last time the statement of the file `path` lands in, its time and max delay (`statement kill`).
pub(crate) fn statement_deadline(path: &str, net: Network) -> R<i64> {
    let (_, _, st, _, _) = stated_at(path, &mut None, net)?;
    Ok(st.t0 + st.lateness())
}

/// `--prices X,Y,...` of a statement on `x`, one a leg (review IR22-5), where given.
fn leg_prices(a: &Args, x: &Bilateral) -> R<Option<Vec<i64>>> {
    let Some(list) = a.get("prices") else { return Ok(None) };
    let v: Vec<i64> = list.split(',').map(|s| crate::args::kas(s.trim()).map_err(|m| format!("--prices: {m}"))).collect::<R<Vec<i64>>>()?;
    if v.len() != x.legs.len() {
        return Err(format!("--prices gives one price a leg: the position has {} leg(s)", x.legs.len()));
    }
    Ok(Some(v))
}

/// The prices of a statement on `x`, one a leg: `--price KAS` for every leg, or (several legs, several markets) `--price`
/// once a market, in the order the position's legs first name the markets (docs/DESIGN-STEP2-LEGS.md 5.3: a price a
/// market, all of one grid time).
fn market_prices(a: &Args, x: &Bilateral, p: i64) -> R<Vec<i64>> {
    let given = a.all("price");
    if given.len() <= 1 {
        return Ok(vec![p; x.legs.len()]);
    }
    let mut markets: Vec<[u8; 32]> = vec![];
    for l in &x.legs {
        if !markets.contains(&l.market) {
            markets.push(l.market);
        }
    }
    if given.len() != markets.len() {
        return Err(format!("--price is given {} times and the position's legs are of {} markets: once a market, in the order its legs name them", given.len(), markets.len()));
    }
    let ps: Vec<i64> = given.iter().map(|v| crate::args::kas(v).map_err(|m| format!("--price: {m}"))).collect::<R<Vec<_>>>()?;
    println!("a price a market: {}", ps.iter().map(|v| format!("{} KAS", fmt_kas(*v as i128))).collect::<Vec<_>>().join(", "));
    Ok(x.legs.iter().map(|l| ps[markets.iter().position(|m| *m == l.market).expect("a market")]).collect())
}

/// `statement dispute`: the funder disputes one point of the statement `--statement` with a bond as large as the stater's:
/// `--point N`, or the first point that is wrong at `--price` (the committee's for the statement's time).
pub fn dispute_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["statement", "point", "price", "script", "force", "price-note", "epoch-table", "lib", "lib-unchecked", "registry", "registry-unchecked"])?;
    let mut node = connect(a)?;
    let (l, on, st, said, q) = stated_at(a.need("statement")?, &mut node, net)?;
    if q.is_some() {
        return Err("the statement is disputed already".into());
    }
    let tk = PosWithdraw::read(&said).ok_or("the statement's words are not a withdrawal's or an end's")?;
    let point = if a.has("point") {
        int_or(a, "point", 0)?
    } else {
        // (Review IR4-6: judged at the committee's own spread where it is at hand: a price note of the leg's market at
        // the statement's time (its band and spread), or the committee's epoch table (its spread); else at the most
        // spread a citation may carry, `thin::spread_most`. Review IR13-11: by a note, a price is disputed where its band
        // does not prove it right.)
        let (band, spread) = match a.get("price-note") {
            Some(f) => {
                let v = read_json(f)?;
                let n = |k: &str| v.get(k).and_then(Value::as_i64).ok_or_else(|| format!("{f}: no `{k}`: not the file of a price note"));
                if n("t0")? != st.t0 || v.get("market").and_then(Value::as_str) != Some(to_hex(&on.legs[0].market).as_str()) {
                    return Err(format!("{f}: the price note is not of the leg's market at the statement's time (DAA {})", st.t0));
                }
                ((n("least")?, n("most")?), n("spreadBps")?)
            }
            None => {
                let p = price(a, "price")?;
                one_market_log(a, &on)?;
                price_checked(a, p, on.t.g_bps, last_tick(a)?, tk.rows.last().map(|r| (r.a, "the statement's own price")))?;
                let spread = if a.has("epoch-table") { crate::ccmds::epoch_table_of(a, "epoch-table", &mut node, net)?.s.spread_bps } else { kpf_protocol::thin::spread_most(on.t.g_bps) };
                ((p, p), spread)
            }
        };
        let c = vec![band; on.legs.len()];
        on.wrong_point_band(st.kind, &tk, &st.stater_key, &st.outs, st.held, &c, st.t0, spread).ok_or(format!("REFUSED: at this price the statement is the rule's (within the tolerance against its stater and within {spread} basis points in its favour, of every price the band holds): a dispute would be answered right and lose its bond"))?
    };
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    crate::partial::stranger_checked(a, &keys, [on.a_key, on.b_key], &l.lib, l.f.covenant_id)?;
    let obj = OLive { daa: l.f.known_daa()?, ..live(&l, st) };
    // (Form P: a price point's dispute names the committee, the market and the time in its payload, for the members.)
    let script = script_in(a, &l.lib, "KpfStmtDisputeOpen", &mut node, net)?;
    let (b, q) = tb::bilateral_point_asking(&l.lib, &obj, &said, &script, fk, point, &crate::bwatch::hint_183(&on, &st, point), Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    println!("the point {point} is disputed: answered within {} DAA, or it lapses and both bonds go back{}", q.lapse_age(), if q.lapse_age() > st.dispute_period { " (P_PRICE, whatever the point)" } else { "" });
    // (Bound to the last time to dispute: a dispute after it is dismissed.)
    let sg = sign_bound(a, &mut node, b, &keys, crate::fees::dispute_bound(&st, obj.daa as i64))?;
    sent(a, "statement dispute", &sg, net, &mut node, &l.lib, &[Made2::Obj(0, BilateralObj::Pointed { on, q, said }, None), Made2::Script(1, "KpfStmtDisputePoint")])
}

/// How a row of a trace on `x` is opened: the chain before it, the leg and its holding fee, 129 bytes where it has one
/// (`None`: a chain of none of its legs).
pub(crate) fn opening_bilateral(x: &Bilateral, g: &[u8; 32]) -> Option<([u8; 32], XLeg, Option<HoldingFee>)> {
    let mut prev = [0u8; 32];
    for (i, l) in x.legs.iter().enumerate() {
        let next = blake2b(&[&prev[..], &x.leg_bytes_at(i)].concat());
        if next == *g {
            return Some((prev, *l, x.fee_of(i)));
        }
        prev = next;
    }
    (*g == [0; 32]).then(|| ([0; 32], x.legs[0], None))
}

/// Refuses an answer RIGHT before it may land, `RIGHT_AGE` after its dispute landed at `landed` (decision 352 of
/// docs/DESIGN-STAKE-CAP.md), where the present is known; else says from when it may.
pub(crate) fn right_waits(a: &Args, node: &mut N, q: &kpf_protocol::thin::Pointed, landed: i64) -> R<()> {
    let from = landed + kpf_protocol::thin::RIGHT_AGE;
    if a.has("daa") || node.is_some() {
        let now = crate::ocmds::now(a, node)? as i64;
        if now < from {
            return Err(format!("REFUSED: the point {} is right, and an answer RIGHT may land from DAA {from}, {} DAA after its dispute (until then others may answer the statement WRONG: decision 352 of docs/DESIGN-STAKE-CAP.md); now {now}", q.point, kpf_protocol::thin::RIGHT_AGE));
        }
    } else {
        println!("an answer RIGHT may land from DAA {from}");
    }
    Ok(())
}

/// `statement answer`: anyone answers a point of the disputed statement `--statement`: the point disputed, or `--at N`, another
/// that is wrong. The end (0) by `KpfBiAnswerWithdraw` or `KpfBiAnswerClose`, a row by `KpfStmtAnswerRow`, a price by
/// `KpfBiAnswerPrice` with the committee's price in the citation of `--price-note` (a price note's file; `--node`).
pub fn answer_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["statement", "at", "price-note", "script"])?;
    let mut node = connect(a)?;
    let (l, on, st, said, q) = stated_at(a.need("statement")?, &mut node, net)?;
    let q = q.ok_or("the statement is not disputed: `kpf statement dispute` first")?;
    let at = int_or(a, "at", q.point)?;
    let tk = PosWithdraw::read(&said).ok_or("the statement's words are not a withdrawal's or an end's")?;
    let obj = OLive { daa: l.f.known_daa()?, ..live(&l, q) };
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let p = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    let (b, right, name, cited) = if at == 0 {
        // (A step, docs/DESIGN-LAYOUT-W3.md 2.2: a liquidation that cuts a leg is answered by KpfBiAnswerWithdraw.)
        let name = if st.kind == KIND_POSITION_WITHDRAW || kpf_protocol::bilateral::is_step(st.kind, &tk) { "KpfBiAnswerWithdraw" } else { "KpfBiAnswerClose" };
        let s = script_in(a, &l.lib, name, &mut node, net)?;
        let (b, r) = tb::bilateral_answer_withdraw(&l.lib, &obj, &on, &tk, &s, fk, p, None).map_err(e)?;
        (b, r, name, false)
    } else if at % 2 == 1 || (at as usize + 1) / 2 > tk.rows.len() {
        let i = ((at + 1) / 2) as usize;
        let g = tk.rows.get(i - 1).map(|r| r.g).unwrap_or([0; 32]);
        let (prev, leg, fee) = opening_bilateral(&on, &g).ok_or("the row carries a chain that is none of the position's: nobody opens it. The row after it (or the end, if it is the last) is the point that is wrong: answer that one (--at)")?;
        if fee.is_some() && i <= tk.rows.len() {
            // (A row of a leg with a holding fee: its twin, docs/DESIGN-SWITCHES.md, B.9.)
            let s = script_in(a, &l.lib, "KpfBiAnswerRowHoldingFee", &mut node, net)?;
            let (b, r) = tb::bilateral_answer_row_fee(&l.lib, &obj, &on, &tk, at, &prev, &s, fk, p, None).map_err(e)?;
            println!("the row is of a leg with a holding fee: KpfBiAnswerRowHoldingFee answers it");
            (b, r, "KpfBiAnswerRowHoldingFee", false)
        } else {
            let s = script_in(a, &l.lib, "KpfStmtAnswerRow", &mut node, net)?;
            let (b, r) = tb::bilateral_answer_row(&l.lib, &obj, &tk, at, &prev, &leg, &s, fk, p, None).map_err(e)?;
            (b, r, "KpfStmtAnswerRow", false)
        }
    } else {
        let n = node.as_mut().ok_or("a price is answered with the committee's: --price-note FILE (a price note of the leg's market at the statement's time) and --node URL")?;
        let (cited, commit) = crate::ncmds::cited_of(a.need("price-note")?, n)?;
        kpf_protocol::verify::set_chain_view(vec![(cited.witness.block, commit)]);
        let copy = crate::ncmds::copy_at(&l.lib, "KpfPriceCite", &mut node, net, &[])?;
        let name = if on.fee_of((at / 2 - 1) as usize).is_some() { "KpfBiAnswerPriceHoldingFee" } else { "KpfBiAnswerPrice" };
        let s = script_in(a, &l.lib, name, &mut node, net)?;
        let (b, r) = tb::bilateral_answer_price_at(&l.lib, &obj, &on, &tk, &s, (&copy, &cited), at, fk, p, None).map_err(e)?;
        (b, r, name, true)
    };
    // (Decision 352 of docs/DESIGN-STAKE-CAP.md: an answer RIGHT waits RIGHT_AGE; one WRONG waits nothing.)
    if right {
        right_waits(a, &mut node, &obj.s, obj.daa as i64)?;
    }
    let made = if right {
        println!("answered: the point {at} is RIGHT: the statement stands again, and the stater has a quarter of the disputer's bond");
        BilateralObj::Statement { on, st: q.stood(), said }
    } else {
        println!("answered: the point {at} is WRONG: the position again (its stater's cooldown written); the disputer's bond back, half of the stater's, {} KAS, to the funder", fmt_kas((st.bond / 2) as i128));
        BilateralObj::Position(on)
    };
    // (A dispute period after the dispute landed, a lapse may come first, or P_PRICE after where that is longer: `Pointed::lapse_age`.)
    let sg = sign_bound(a, &mut node, b, &keys, crate::fees::answer_bound(&obj.s, obj.daa as i64, right, at))?;
    let mut m = vec![Made2::Obj(0, made, None), Made2::Script(1, name)];
    if cited {
        m.push(Made2::Script(2, "KpfPriceCite"));
    }
    sent(a, "statement answer", &sg, net, &mut node, &l.lib, &m)
}

/// `statement apply`: anyone applies the statement `--statement` nobody disputed, once it stood a dispute period (or at once,
/// standing again after the last time to dispute it): a withdrawal's position goes on as stated, an end's payments are
/// made, and the bond goes back to the stater.
pub fn apply_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["statement", "script"])?;
    let mut node = connect(a)?;
    let (l, on, st, said, q) = stated_at(a.need("statement")?, &mut node, net)?;
    if q.is_some() {
        return Err("the statement is disputed: it is answered (statement answer) or lapses (statement lapse)".into());
    }
    let tk = PosWithdraw::read(&said).ok_or("the statement's words are not a withdrawal's or an end's")?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let obj = OLive { daa: l.f.known_daa()?, ..live(&l, st) };
    let script = script_in(a, &l.lib, kpf_protocol::split::apply_part(&st.outs.bytes()), &mut node, net)?;
    let b = tb::bilateral_apply(&l.lib, &obj, &script, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let mut made = vec![Made2::Script(1, "KpfStmtApply")];
    let first = st.outs.list()[0];
    if !first.key {
        // (Review IR25-2: the position after, of numbers the stater wrote, is read under `unpanicked`: one the model does
        // not count is said, and the statement is applied as stated.)
        let after = crate::bwatch::unpanicked(|| on.after_of_kind(st.kind, &tk, st.t0)).unwrap_or_else(|x| {
            println!("WARNING: the position after is not read ({x})");
            None
        });
        match after.filter(|x| x.hash() == first.to) {
            Some(after) => {
                println!("applied as stated: the position goes on (A {} KAS, B {} KAS), {} KAS to the stater; its bond of {} KAS back", fmt_kas(after.a_margin as i128), fmt_kas(after.b_margin as i128), fmt_kas(tk.amount as i128), fmt_kas(st.bond as i128));
                if kpf_protocol::bilateral::is_step(st.kind, &tk) {
                    let k = tk.cut_k() as usize;
                    println!("a step (docs/DESIGN-LAYOUT-W3.md, 2): leg {k} goes on with {} units from {} KAS; side {} keeps {} KAS at its floor on what stays; side {} is paid the fee and its margin on the cut ({} KAS), and steps again from DAA {}", fmt_units(after.legs[k - 1].size as i128, after.legs[k - 1].scale as i128), fmt_kas(after.legs[k - 1].entry as i128), side_word(tk.side), fmt_kas(after.margin_of(tk.side) as i128), side_word(3 - tk.side), fmt_kas(st.outs.list().get(1).map(|o| o.value).unwrap_or(0) as i128), after.time_of(3 - tk.side).unwrap_or(0));
                    println!("{}", STEP_TICKETS);
                } else if tk.cut() != 0 {
                    println!("a part: the leg goes on with {} units from {} KAS; the counter margins {} and {} KAS; both sides' tickets on it are ended (each loop places its own again)", fmt_units(after.legs[0].size as i128, after.legs[0].scale as i128), fmt_kas(after.legs[0].entry as i128), fmt_kas(after.a_counter_margin as i128), fmt_kas(after.b_counter_margin as i128));
                    // (Review IR19-2: the part scaled the other side's margin with the leg, as the counter margins, the
                    // floor of each bond; what it freed was paid to that side's key, the statement's last entry.)
                    let (me, other) = (tk.side, 3 - tk.side);
                    let paid = on.part_pays(me, tk.amount, tk.cut_k(), tk.cut(), &tk.rows);
                    println!("NOTE (review IR19-2): side {} keeps {} KAS on what stays{} (its margin a unit kept); a false close now stakes {} KAS by side {} against it, and {} KAS by side {} against side {}'s {} KAS", side_word(other), fmt_kas(after.margin_of(other) as i128), if paid > 0 { format!(", and {} KAS were paid to its key at the apply", fmt_kas(paid as i128)) } else { String::new() }, fmt_kas(after.bond_of(me) as i128), side_word(me), fmt_kas(after.bond_of(other) as i128), side_word(other), side_word(me), fmt_kas(after.margin_of(me) as i128));
                } else if st.kind == KIND_POSITION_WITHDRAW && tk.leg_out() > 0 {
                    // (A leg out, docs/DESIGN-LEG-OUT.md 2: the leg leaves whole, the position goes on with the others.)
                    let other = 3 - tk.side;
                    let paid = on.out_pays(tk.side, tk.amount, tk.leg_out(), &tk.rows);
                    println!("a leg out (docs/DESIGN-LEG-OUT.md): leg {} leaves whole; the position goes on with {} leg(s), each from its price; the counter margins {} and {} KAS; side {} keeps {} KAS on what stays{}", tk.leg_out(), after.legs.len(), fmt_kas(after.a_counter_margin as i128), fmt_kas(after.b_counter_margin as i128), side_word(other), fmt_kas(after.margin_of(other) as i128), if paid > 0 { format!(", and {} KAS were paid to its key at the apply", fmt_kas(paid as i128)) } else { String::new() });
                }
                made.insert(0, Made2::Obj(0, BilateralObj::Position(after), None));
            }
            None => println!("WARNING: the statement writes a state that is no withdrawal of this position the tool reads: applied as stated, and no file is written of it"),
        }
    } else {
        println!("applied as stated: the position ends; its bond of {} KAS back to the stater", fmt_kas(st.bond as i128));
        for o in st.outs.list() {
            println!("  {} KAS to {}", fmt_kas(o.value as i128), if o.to == on.a_key { "A" } else if o.to == on.b_key { "B" } else { "another key" });
        }
    }
    let sg = b.sign(&keys).map_err(e)?;
    sent(a, "statement apply", &sg, net, &mut node, &l.lib, &made)
}

/// `statement void`: anyone ends the statement `--statement`, which landed outside the max delay of its time: the position
/// as it binds it (its stater's cooldown written), which is shown. Landed late, before its stater may state again: 0.1 KAS
/// to the funder, a quarter of the rest to the other side's margin in the position written again, the rest of the bond
/// back to the stater; of a time ahead, or later than that: half the bond to the funder and half burned
/// (`reserve_cmds::void_told`).
pub fn void_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["statement", "script"])?;
    let mut node = connect(a)?;
    let (l, on, st, _, q) = stated_at(a.need("statement")?, &mut node, net)?;
    if q.is_some() {
        return Err("the statement is disputed: it is answered (statement answer) or lapses (statement lapse)".into());
    }
    let script = script_in(a, &l.lib, "KpfStmtVoid", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let obj = OLive { daa: l.f.known_daa()?, ..live(&l, st) };
    let b = tb::bilateral_void(&l.lib, &obj, &on, &script, fk, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let after = on.voided(&st, obj.daa);
    println!("ended as void: the position again, its stater's cooldown written; {}", crate::reserve_cmds::void_told(&st, obj.daa, &tb::bilateral_shown(&on)));
    // (No dispute takes a late statement: a void races only another void, and one that does not land costs nothing.
    // Review T35-1.)
    let sg = crate::fees::sign_floor(a, b, &keys, "a void")?;
    sent(a, "statement void", &sg, net, &mut node, &l.lib, &[Made2::Obj(0, BilateralObj::Position(after), None), Made2::Script(1, "KpfStmtVoid")])
}

/// `statement lapse` (`dismiss` false) and `statement dismiss`: a disputed point nobody answered within the dispute period
/// lapses, the position again (its stater's cooldown written) and both bonds back; a dispute that landed after the last
/// time to dispute is dismissed, the statement standing again.
pub fn lapse_cmd(a: &Args, dismiss: bool) -> R<()> {
    let net = opts(a, &["statement", "script"])?;
    let mut node = connect(a)?;
    let (l, on, st, said, q) = stated_at(a.need("statement")?, &mut node, net)?;
    let q = q.ok_or("the statement is not disputed: it is applied (statement apply)")?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let obj = OLive { daa: l.f.known_daa()?, ..live(&l, q) };
    // (`KpfStmtDisputePoint.lapse` takes a point no younger than its age, `Pointed::lapse_age`: the period, or P_PRICE where
    // that is longer. Refused before it where the present is known.)
    if !dismiss {
        let from = obj.daa as i64 + obj.s.lapse_age();
        if a.has("daa") || node.is_some() {
            let now = crate::ocmds::now(a, &mut node)? as i64;
            if now < from {
                return Err(format!("REFUSED: the point {} may lapse from DAA {from} ({} DAA after its dispute landed{}); now {now}", obj.s.point, obj.s.lapse_age(), if obj.s.lapse_age() > obj.s.st.dispute_period { ": P_PRICE, whatever the point" } else { "" }));
            }
        } else {
            println!("the point {} may lapse from DAA {from}", obj.s.point);
        }
    }
    let p = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
    // (A lapse races the stater's answer from the moment it may be sent. A late dispute is never lapsed: a dismiss races
    // an answer alone, and one that does not land costs nothing, so it is signed at the relay floor. Review T35-1.)
    let (b, made, title) = if dismiss {
        let script = script_in(a, &l.lib, "KpfStmtDisputeDismiss", &mut node, net)?;
        let b = tb::bilateral_dismiss(&l.lib, &obj, &script, fk, p).map_err(e)?;
        println!("dismissed: the dispute landed after the last time to dispute; the statement stands again");
        (b, BilateralObj::Statement { on, st: obj.s.dismissed(), said }, "statement dismiss")
    } else {
        let script = script_in(a, &l.lib, "KpfStmtDisputeLapse", &mut node, net)?;
        let b = tb::bilateral_lapse(&l.lib, &obj, &script, p).map_err(e)?;
        println!("lapsed: nobody answered; the position again, its stater's cooldown written, and both bonds back (the committee's limit: docs/DESIGN-BILATERAL-STEP2.md 8)");
        (b, BilateralObj::Position(on), "statement lapse")
    };
    let sg = if dismiss { crate::fees::sign_floor(a, b, &keys, "a dismiss")? } else { sign_bound(a, &mut node, b, &keys, Bound::Race)? };
    sent(a, title, &sg, net, &mut node, &l.lib, &[Made2::Obj(0, made, None), Made2::Script(1, "KpfStmtDisputePoint")])
}

/// `position hand-over`: the side `--side` of `--position` is handed to `--to` (docs/DESIGN-BILATERAL-STEP2.md 3): the key alone
/// changes. The newcomer funds and pays the leaver `--price` KAS in the same transaction; the side's key and the
/// newcomer's sign, each the whole; the side that stays is not asked. Both keys here (`--key`), or the newcomer
/// first (`--partial FILE`, the newcomer the funder) and the leaver last, who lands it (`key sign --tx FILE`).
pub fn hand_over_cmd(a: &Args) -> R<()> {
    let net = opts_with(a, &["position", "side", "to", "price", "mark", "feed-log", "committee", "dir", "judge-stake", "force", "script", "lib", "lib-unchecked", "registry", "registry-unchecked"], true)?;
    let mut node = connect(a)?;
    let (l, x) = position_at(a, &mut node, net)?;
    let landed = l.f.known_daa()?;
    let side = side_of(a.need("side")?)?;
    let to = crate::keys::party(a.need("to")?, net)?;
    let paid = if a.has("price") { price(a, "price")? } else { 0 };
    let script = script_in(a, &l.lib, "KpfBiHandOver", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    if !x.key_of(side).is_some_and(|k| keys.has(&k)) {
        // (The newcomer's own tool: the side is another's to sell.)
        crate::partial::origin_checked(a, &l.lib, l.f.covenant_id)?;
        newcomer_judged(a, &x, side, &mut node, net)?;
    }
    let pos = OLive { daa: landed, ..live(&l, x.clone()) };
    let r = rate(a)?;
    let (_, next) = tb::bilateral_hand_over(&l.lib, &pos, &script, side, to, paid, Payer { funds: &fu, change_to: fk, rate: r }).map_err(e)?;
    let mk = |f: thb::Swap| -> R<kpf_protocol::oracle_build::OBuilt> {
        let y = Bilateral { a_key: f(x.a_key), b_key: f(x.b_key), ..x.clone() };
        tb::bilateral_hand_over(&l.lib, &OLive { s: y, ..pos.clone() }, &script, side, f(to), paid, Payer { funds: &thb::swap_funds(&fu, f), change_to: f(fk), rate: r }).map(|t| t.0).map_err(e)
    };
    let w = kpf_protocol::bilateral::worth(x.legs[0].size, x.legs[0].entry, x.legs[0].scale).max(1);
    let (held_to, asked) = if side == SIDE_A { (x.b_counter_margin, x.a_counter_margin) } else { (x.a_counter_margin, x.b_counter_margin) };
    println!("side {} to {}: the newcomer is held to the counter margin of {} KAS ({} basis points of the notional at the entry), and holds the stayer to {} KAS ({} basis points); the margin, the leg and the prices are as they were", side_word(side), p2pk_address(&to, net), fmt_kas(held_to as i128), held_to as i128 * 10_000 / w as i128, fmt_kas(asked as i128), asked as i128 * 10_000 / w as i128);
    println!("the newcomer pays the leaver {} KAS in the same transaction; the side's cooldown is DAA {} after it (DAA {} before): its newcomer states, and hands it on again, from then (docs/DESIGN-BILATERAL-STEP2.md 13, T29-2)", fmt_kas(paid as i128), next.time_of(side).unwrap_or(0), x.time_of(side).unwrap_or(0));
    if x.legs.len() > 1 {
        println!("the side of all {} legs is handed on whole. {}", x.legs.len(), legs_limits(x.t.late_daa, x.dispute_period));
    }
    // (Review T38a-4: a holding fee goes with the side, and with it what is owed since its clock: B.3's table.)
    if x.has_fee() {
        let now_t = if node.is_some() { Some(now(a, &mut node)? as i64) } else { None };
        println!("the side is handed on with its holding fee: the newcomer pays or is paid what is owed since each fee leg's clock, and the fee from now on{}", if now_t.is_none() { " (with --node, what is owed to the present is said)" } else { "" });
        for line in fee_lines(&x, now_t) {
            println!("{line}");
        }
    }
    // (What the newcomer is told before it signs: docs/DESIGN-IR-CORRECTIONS.md, "As built, the tool's open items".)
    crate::entrance::watch_told(x.bond_bps, x.t.g_bps, x.t.late_daa, x.dispute_period, true).iter().for_each(|s| println!("{s}"));
    if let Some(w) = crate::entrance::epoch_told(x.t.late_daa, x.dispute_period, None) {
        println!("{w}");
    }
    let made = [Made2::Obj(0, BilateralObj::Position(next.clone()), None), Made2::Script(1, "KpfBiHandOver")];
    let Some(path) = a.get("partial") else {
        let sg = mk(&|k| k)?.sign(&keys).map_err(e)?;
        return sent(a, "position hand-over", &sg, net, &mut node, &l.lib, &made);
    };
    if a.has("submit") {
        return Err("--partial writes a transaction for the leaver to sign last: it is not submitted here (drop --submit)".into());
    }
    let (part, size) = thb::sign_apart(&|f| mk(f).map_err(kpf_protocol::Error::Invalid), &keys).map_err(e)?;
    println!("== position hand-over (partly signed)");
    println!("txid {}  bytes {size} when whole", part.tx.id());
    for (i, k) in part.open.iter().map(|(i, k)| (*i, *k)).chain(part.open_sigs.iter().map(|(i, _, k)| (*i, *k))) {
        println!("  in {i}: waits for the signature of {}", p2pk_address(&k, net));
    }
    let v = serde_json::json!({
        "format": BILATERAL_PARTIAL,
        "title": "position hand-over",
        "network": net.name(),
        "library": to_hex(&l.lib),
        "partial": serde_json::to_value(&part).map_err(e)?,
        "states": [to_hex(&BilateralObj::Position(x.clone()).encode()), to_hex(&BilateralObj::Position(next).encode())],
    });
    write_json(Path::new(path), &v)?;
    println!("written: {path}");
    println!("the leaver signs last and lands it: `kpf key sign --tx {path} --lib GENESIS-tx.json --key LEAVER --price {} --node URL --submit`. To take the newcomer's signature back, spend its coin before that", fmt_kas(paid as i128));
    Ok(())
}

/// `key sign`: whoever must still sign a partly signed bilateral transaction (`position hand-over --partial`) reads what it does,
/// signs, and with `--submit` lands it. Every input and output is a plain coin, a script of the library of 85, or an
/// bilateral object whose state the file gives; anything else is refused. The inputs are looked up at the node.
pub fn cosign_cmd(a: &Args) -> R<()> {
    a.only(&["tx", "key", "node", "network", "submit", "out-dir", "no-save", "lib", "lib-unchecked", "inputs-unchecked", "out", "daa", "price", "spend", "registry", "registry-unchecked", "least-margin", "agree-merge", "token", "cap", "haircut", "depth", "scale"])?;
    let net = opts_with(&a.with_only(&["network", "submit", "node"]), &[], false)?;
    let mut node = connect(a)?;
    let path = a.need("tx")?;
    let v = read_json(path)?;
    if v["format"].as_str() != Some(BILATERAL_PARTIAL) {
        return Err(format!("{path} is not a partly signed bilateral transaction ({BILATERAL_PARTIAL})"));
    }
    if v["network"].as_str() != Some(net.name()) {
        return Err(format!("{path} is for the network {}, not {}", v["network"], net.name()));
    }
    let lib = lib_of(a)?;
    if v["library"].as_str() != Some(to_hex(&lib).as_str()) {
        return Err(format!("REFUSED: {path} is of the library {}, not the one --lib names. Nothing was signed", v["library"]));
    }
    let part: kpf_protocol::oracle_build::OPartial = serde_json::from_value(v["partial"].clone()).map_err(|x| format!("{path}: {x}"))?;
    part.check_signed().map_err(|x| format!("REFUSED: {x}"))?;
    let keys = crate::keys::keyset(&a.all("key"))?;
    let pool: Vec<Seen> = crate::partial::states_of(&v, path)?;
    let script_at = |spk: &kaspa_consensus_core::tx::ScriptPublicKey| tb::bilateral_lib_names().into_iter().find(|n| tb::bilateral_script_spk(n).ok().as_ref() == Some(spk));
    let object_at = |spk: &kaspa_consensus_core::tx::ScriptPublicKey| pool.iter().find(|o| o.spk(&lib) == *spk);
    println!("== key sign (the writer calls it {:?}; what follows is read from the transaction)", v["title"].as_str().unwrap_or(""));
    if part.tx.inputs.len() != part.entries.len() {
        return Err("REFUSED: the file's inputs and their UTXO entries do not match".into());
    }
    let mut ids = vec![];
    let (mut spent, mut written): (Vec<(usize, Seen)>, Vec<(usize, Seen)>) = (vec![], vec![]);
    let mut scripts: Vec<(usize, &'static str)> = vec![];
    for (i, en) in part.entries.iter().enumerate() {
        let spk = &en.script_public_key;
        let (open, waits) = (part.open.iter().any(|(j, _)| *j == i), part.open_sigs.iter().any(|(j, _, _)| *j == i));
        if let Some(k) = kpf_protocol::tx::p2pk_key(spk) {
            if en.covenant_id.is_some() || waits {
                return Err(format!("REFUSED: input {i} is a plain coin the file puts under a covenant id, or lists among the signatures a script waits for. Nothing was signed"));
            }
            println!("  in  {i}: {} KAS of {}{}", fmt_kas(en.amount as i128), p2pk_address(&k, net), if open && keys.has(&k) { "   YOU SIGN THIS" } else { "" });
            continue;
        }
        if open {
            return Err(format!("REFUSED: input {i} is left to a key and is not a plain coin of it. Nothing was signed"));
        }
        if let Some(name) = script_at(spk) {
            if en.covenant_id.map(|c| c.as_bytes()) != Some(lib) {
                return Err(format!("REFUSED: input {i} has the script {name} and is not under the library's id. Nothing was signed"));
            }
            scripts.push((i, name));
            println!("  in  {i}: the script {name} of the library");
            for (_, _, k) in part.open_sigs.iter().filter(|(j, _, _)| *j == i) {
                println!("         it waits for the signature of {}{}", p2pk_address(k, net), if keys.has(k) { "   YOU SIGN THIS" } else { "" });
            }
            continue;
        }
        let Some(o) = object_at(spk) else {
            return Err(format!("REFUSED: input {i} is neither a plain coin, a script of the library, nor a bilateral object whose state the file gives. Nothing was signed"));
        };
        let Some(id) = en.covenant_id.filter(|_| !waits) else { return Err(format!("REFUSED: input {i} is an {} under no covenant id. Nothing was signed", o.kind())) };
        ids.push(id);
        spent.push((i, o.clone()));
        println!("  in  {i}: {} KAS in an {}: {}", fmt_kas(en.amount as i128), o.kind(), o.said());
    }
    match &mut node {
        Some(n) => {
            let mut addrs: Vec<String> = part.entries.iter().filter_map(|en| kpf_protocol::network::spk_address(&en.script_public_key, net)).collect();
            addrs.sort();
            addrs.dedup();
            let list = n.utxos(&addrs)?;
            for (i, en) in part.entries.iter().enumerate() {
                let op = part.tx.inputs[i].previous_outpoint;
                let Some(u) = list.iter().find(|u| u.op == op && u.spk.as_ref() == Some(&en.script_public_key)) else {
                    return Err(format!("REFUSED: input {i} ({}:{}) is not at the node with the script the file gives it. Nothing was signed", op.transaction_id, op.index));
                };
                if u.amount != en.amount || u.covenant_id != en.covenant_id {
                    return Err(format!("REFUSED: input {i} is not at the node what the file says it is. Nothing was signed"));
                }
            }
            println!("at the node: every input is there as the file says");
        }
        None if a.has("inputs-unchecked") => println!("WARNING: the inputs were NOT looked up (--inputs-unchecked)"),
        None => return Err("REFUSED: the inputs must be looked up at the node (--node URL): a signature holds for the outpoints, whatever they hold. Or --inputs-unchecked. Nothing was signed".into()),
    }
    let mut made = vec![];
    for (i, o) in part.tx.outputs.iter().enumerate() {
        let spk = &o.script_public_key;
        if let Some(k) = kpf_protocol::tx::p2pk_key(spk) {
            if o.covenant.is_some() {
                return Err(format!("REFUSED: output {i} is a plain output under a covenant id. Nothing was signed"));
            }
            println!("  out {i}: {} KAS to {}{}", fmt_kas(o.value as i128), p2pk_address(&k, net), if keys.has(&k) { "   (you)" } else { "" });
            continue;
        }
        if let Some(name) = script_at(spk) {
            if part.bound(i).map(|c| c.as_bytes()) != Some(lib) {
                return Err(format!("REFUSED: output {i} has the script {name} and does not go on under the library's id. Nothing was signed"));
            }
            println!("  out {i}: the script {name} goes on");
            made.push(Made2::Script(i, name));
            continue;
        }
        let Some(obj) = object_at(spk) else {
            return Err(format!("REFUSED: output {i} is neither a plain output, a script of the library, nor an object whose state the file gives. Nothing was signed"));
        };
        // (A vault is born here, under an id of its own: the script recomputes it and holds it to the token leg.)
        let born = matches!(obj, Seen::Tok(kpf_protocol::token::TokenObj::Vault(v)) if ids.iter().any(|c| c.as_bytes() == v.rid));
        if !born && !part.bound(i).is_some_and(|c| ids.contains(&c)) {
            return Err(format!("REFUSED: output {i} is an {} not under the id of an object spent. Nothing was signed", obj.kind()));
        }
        println!("  out {i}: {} KAS in an {}: {}", fmt_kas(o.value as i128), obj.kind(), obj.said());
        written.push((i, obj.clone()));
    }
    if !(part.open.iter().any(|(_, k)| keys.has(k)) || part.open_sigs.iter().any(|(_, _, k)| keys.has(k))) {
        return Err("nothing in this transaction waits for a key given with --key: nothing was signed".into());
    }
    // (Review T29-5, and docs/GOAL-COVERAGE.md, H2: what it does said to whoever signs here, and held to its terms: the one
    // that leaves a side to the price agreed, the others each to its own.)
    crate::partial::terms_held(a, &crate::partial::Read { lib, part: &part, spent, written: written.clone(), scripts }, &keys, net)?;
    let more = part.sign_more(&keys).map_err(e)?;
    if !more.open.is_empty() || !more.open_sigs.is_empty() {
        let out = a.get("out").ok_or("signatures are still missing: give --out FILE for the file to pass on")?;
        let mut w = v.clone();
        w["partial"] = serde_json::to_value(&more).map_err(e)?;
        write_json(Path::new(out), &w)?;
        println!("signed, and still to be signed: written to {out}");
        return Ok(());
    }
    let sg = more.finished().map_err(e)?;
    crate::partial::sent(a, "key sign", &sg, net, &mut node, &lib, &made, &written)
}

/// `executor run`: one pass over one position or one statement (docs/DESIGN-BILATERAL-STEP2.md 6.3): what stands on it,
/// judged at `--price` (or the feed's reading), and what the funder's tool sends of it (`--jobs dispute,answer,apply`):
/// a statement wrong at the price is disputed at its first wrong point; a point of the funder's own statement that
/// is disputed and right is answered (the end or a row; a price asks `statement answer --price-note`); a statement nobody
/// disputed is applied once it stood its dispute period. The present is `--daa NOW` or the node's.
pub fn run_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["position", "statement", "price", "t0", "jobs", "script", "force", "dir", "keys", "merge-script", "net-script", "net-fee-script", "withdraw-surplus", "withdraw-script", "watch-for", "bond-max", "coins", "margin-bps", "reoffer", "resume", "loop", "rounds", "begin-from", "scripts", "registry", "registry-unchecked", "anchor", "listen", "resync-daa", "sync-dir", "sync-registry", "lib", "lib-unchecked", "from-now", "signed-prices", "epoch-table", "take-budget", "committee", "exit", "exit-bonds", "pay-bps", "withdraw-first", "vol-log", "no-price-after", "judge-stake", "answer-max", "accept-token"])?;
    let mut node = connect(a)?;
    // (The watch's loop, docs/DESIGN-STEP3-OFFERED.md 3; the one pass of `--jobs merge,net` of step 2 as it was.)
    if a.has("dir") && crate::bwatch::is_loop(a) {
        return crate::bwatch::loop_cmd(a, net, &mut node);
    }
    if a.has("dir") {
        return watch_dir(a, net, &mut node);
    }
    let wants: Vec<&str> = a.get("jobs").map(|s| s.split(',').map(str::trim).flat_map(|j| match j {
        "keep" => vec!["apply"],
        "watch" => vec!["dispute", "answer"],
        j => vec![j],
    }).collect()).unwrap_or_default();
    if let Some(bad) = wants.iter().find(|w| !["dispute", "answer", "apply"].contains(w)) {
        return Err(format!("--jobs takes dispute, answer and apply (or keep: apply; watch: dispute and answer), not `{bad}`"));
    }
    // Review T29-4: a dispute is sent at the feed's reading alone, never at a price typed by hand.
    if wants.contains(&"dispute") && !a.has("feed-log") {
        return Err("REFUSED: --jobs dispute disputes at the feed's last reading alone: give --feed-log FILE. A dispute at a price typed wrong is answered right against you and loses its bond. Nothing is sent".into());
    }
    let now = now(a, &mut node)? as i64;
    let me = crate::cmds::funder_and_keys(a, false)?.map(|f| f.key).unwrap_or([0; 32]);
    let p = price_of(a)?;
    if let Some(path) = a.get("position") {
        let l = load(path, &mut node, net)?;
        let BilateralObj::Position(x) = l.obj else { return Err(format!("--position is an {}, not a bilateral position", l.obj.kind())) };
        // (A position's watch sends nothing: a typed price is held to the reading where there is one.)
        if a.has("feed-log") {
            one_market_log(a, &x)?;
            price_checked(a, p, x.t.g_bps, last_tick(a)?, None)?;
        }
        let c = vec![p; x.legs.len()];
        println!("a bilateral position at {} KAS (DAA {now}): A's margin {} KAS, B's {} KAS", fmt_kas(p as i128), fmt_kas(x.a_margin as i128), fmt_kas(x.b_margin as i128));
        for side in [SIDE_A, SIDE_B] {
            let t = x.time_of(side).unwrap_or(0);
            let free = if now >= t { "free to state".to_string() } else { format!("states nothing before DAA {t}") };
            let max = x.take_max_at(side, &c, now);
            // (Below its line a side is stepped where a cut restores it, else liquidated whole: docs/DESIGN-LAYOUT-W3.md 2.)
            let liq = match x.liq_or_step(side, &c, now, l.f.amount as i64) {
                Ok(Some((_, tk, None))) => format!("YES, a step of leg {} by {} units (position liquidate)", tk.cut_k(), fmt_units(tk.cut() as i128, x.legs[tk.cut_k() as usize - 1].scale as i128)),
                Ok(Some((_, _, Some(_)))) => "YES, the whole (position liquidate)".to_string(),
                _ => "no".to_string(),
            };
            let leave = x.leave(side, &c, now, l.f.amount as i64).is_ok();
            println!("  side {}: {free}; withdraws up to {} KAS; closes alone: {}; liquidated by the other side: {liq}", side_word(side), fmt_kas(max as i128), if leave { "yes" } else { "no" });
        }
        if !wants.is_empty() {
            println!("nothing stands on the position: there is nothing to dispute, answer or apply");
        }
        return Ok(());
    }
    let path = a.need("statement").map_err(|_| "give --position FILE or --statement FILE".to_string())?;
    let (l, on, st, said, q) = stated_at(path, &mut node, net)?;
    let tk = PosWithdraw::read(&said).ok_or("the statement's words are not a withdrawal's or an end's")?;
    one_market_log(a, &on)?;
    price_checked(a, p, on.t.g_bps, last_tick(a)?, tk.rows.last().map(|r| (r.a, "the statement's own price")))?;
    let landed = l.f.known_daa()?;
    show_stated(&on, &st, &tk, if q.is_none() { Some(landed) } else { None });
    let c = vec![p; on.legs.len()];
    let wrong = on.wrong_point_at(st.kind, &tk, &st.stater_key, &st.outs, st.held, &c, st.t0);
    let mut next = a.clone();
    next.unset("jobs");
    next.unset("price");
    next.unset("t0");
    next.unset("feed-log");
    next.unset("daa");
    next.unset("position");
    next.unset("force");
    match q {
        None if !st.in_time(landed) => println!("it landed outside the max delay of its time: anyone voids it (statement void), for half its bond"),
        None => match wrong {
            Some(pt) if st.stater_key != me => {
                println!("WRONG at {} KAS: its point {pt} (0 the end, 2i - 1 a row, 2i a price)", fmt_kas(p as i128));
                let by = st.dispute_by(landed as i64);
                let open = st.named(pt, tk.rows.len() as i64).filter(|_| (landed as i64) < by && now <= by);
                let pt = open.unwrap_or(pt);
                if open.is_none() {
                    println!("but it is disputed no more (its last time to dispute, DAA {by}, is past, or it stands again and each price is disputed once: decision 364 of docs/DESIGN-STAKE-CAP.md)");
                } else if wants.contains(&"dispute") {
                    next.set("point", &pt.to_string());
                    return dispute_cmd(&next);
                } else {
                    println!("dispute it: kpf statement dispute --statement {path} --point {pt}");
                }
            }
            Some(pt) => println!("your own statement is wrong at this price at its point {pt}: a dispute of it would be answered against you"),
            None if now >= st.applies_from(landed as i64) => {
                println!("the rule's at this price, and it stood its dispute period: anyone applies it");
                if wants.contains(&"apply") {
                    return apply_cmd(&next);
                }
                println!("apply it: kpf statement apply --statement {path}");
            }
            None => println!("the rule's at this price; applied by anyone from DAA {}", landed as i64 + st.dispute_period),
        },
        Some(q) => {
            println!("disputed at its point {} by {}", q.point, if q.disputer == me { "you" } else { "another key" });
            let answerable = |pt: i64| pt == 0 || pt % 2 == 1 || (pt as usize + 1) / 2 > tk.rows.len();
            if now >= landed as i64 + q.lapse_age() {
                println!("nobody answered within the dispute period, or P_PRICE where that is longer: it lapses (kpf statement lapse --statement {path}), the position again, both bonds back");
                return Ok(());
            }
            match wrong {
                None if answerable(q.point) => {
                    println!("the statement is the rule's at this price: its point {} is answered RIGHT, and the disputer's bond is lost", q.point);
                    if wants.contains(&"answer") {
                        return answer_cmd(&next);
                    }
                    println!("answer it: kpf statement answer --statement {path}");
                }
                None => println!("its price is answered with the committee's: kpf statement answer --statement {path} --price-note NOTE.json --node URL"),
                Some(w) if answerable(w) => {
                    println!("WRONG at its point {w}: anyone answers it so, the position again");
                    if wants.contains(&"answer") {
                        next.set("at", &w.to_string());
                        return answer_cmd(&next);
                    }
                    println!("answer it: kpf statement answer --statement {path} --at {w}");
                }
                Some(w) => println!("WRONG at its price, point {w}: answered with the committee's price note (kpf statement answer --statement {path} --price-note NOTE.json --node URL)"),
            }
        }
    }
    Ok(())
}

// ================================================================ several legs (docs/DESIGN-STEP2-LEGS.md 5.3; its last section holds)
//
// `position merge` (two positions of the same two keys made one), `leg net` (two legs of one market netted),
// each by nobody's signature where every side's cooldown is nothing or even, and with `--both` by both keys' for any
// times (partly signed with `--partial`, landed by `key sign`); `executor run --dir DIR --jobs merge,net`, one pass that
// merges and nets the funder's positions with each counterparty by itself.

/// What a user has after this step, to the letter (docs/DESIGN-STEP2-LEGS.md, the review's paragraph and T32's
/// corrections): every message that tells a user what it is about to sign or send of an order, a merge, a net, a withdrawal
/// or a hand-over of several legs says it, its times computed from the position's terms (the max delay `late` and the
/// dispute period `dispute`, in DAA; seconds at 10 blocks a second).
pub fn legs_limits(late: i64, dispute: i64) -> String {
    let grid = kpf_protocol::thin::GRID;
    let life = 2 * (2 * dispute + late) + 1;
    let kept = (life + grid - 1) / grid * grid;
    let respend = 2 * late;
    format!("WHAT YOU HAVE (docs/DESIGN-STEP2-LEGS.md): your fills with one counterparty in one market become one position of one leg by the tool's loop, with one margin a side; in different markets only where both orders were marked, and then one margin for all of them. A position a side has stated on (a withdrawal is a statement) is merged and netted by the OTHER side's key alone, or by both: after a withdrawal of your counterparty's your tool merges with your key alone once its time has passed, {life} DAA after the time its withdrawal is of (until then it may liquidate a position of yours in another position), and nets with your key alone. After a statement of your own (a withdrawal among them) you neither withdraw again nor liquidate for {kept} DAA (about {} s). A position that no merge, net or addition has touched merges with another at once (a hedge is one position with what it hedges with the first coin after it lands); after that anyone respends it by a merge or a net once in two max delays, {respend} DAA (about {} s): a statement or a hand-over of yours lands within that, or is signed again. After a netting that makes your position smaller, withdraw your surplus at once (--withdraw-surplus): until it is out a loser's false close stakes as little as the least bond against the whole pot. But a withdrawal is a statement of yours: after it this position is merged again by the other side's key or by both alone, so a later hedge of it stays a second position that can be liquidated by itself; where you mean to hedge this position later, close it alone and open anew in place of the withdrawal (review T32-8). One leg a market is reached but where a netting would take a side's margin below nothing (that side can be liquidated) or a combination would pass a leg's bound. No market's position leaves a merged position alone. A lie nobody disputes takes all that the two hold under that key in that position.", kept / 10, respend / 10)
}

/// Who signs a merge or a net from the command line: both keys (`--both`), one side's alone (`--alone`: the side
/// of `x` whose key is given, the funder's or a `--key`, that `refusal` takes, its own cooldown nothing or even), or
/// nobody.
fn by_of(a: &Args, x: &Bilateral, keys: &kpf_protocol::tx::KeySet, refusal: &dyn Fn(By) -> Option<String>) -> R<By> {
    if a.has("both") && a.has("alone") {
        return Err("--alone or --both: one of them".into());
    }
    if a.has("both") {
        return Ok(By::Both);
    }
    if !a.has("alone") {
        return Ok(By::Nobody);
    }
    let mut why = "--alone signs with a side's key, and neither A's nor B's is given (the funder, or --key)".to_string();
    for (k, by) in [(x.a_key, By::A), (x.b_key, By::B)] {
        if keys.has(&k) {
            match refusal(by) {
                None => return Ok(by),
                Some(w) => why = w,
            }
        }
    }
    Err(format!("REFUSED: {why}. Nothing is sent"))
}

/// What a merge or a net by one side alone says before it is signed (review T32-2).
fn alone_note(by: By) {
    if by == By::A || by == By::B {
        println!("NOTE: {}: the other side stated on a position here (its cooldown is odd). You merge or net it by your own will: whatever a statement of its that nobody disputed wrote is in it", by.word());
    }
}

/// Of a marked order (the review's L6): a position of two markets is stated at one grid time for every leg, each price
/// answered by its own committee.
pub const MARKED_NOTE: &str = "NOTE: a statement on a position of several markets is of one grid time for every leg, each price answered by its own market's committee: where one committee does not sign that time, a dispute of its price lapses, and the weakest committee holds liquidations on every leg (docs/DESIGN-STEP2-LEGS.md, L6)";

/// The two positions `--position` names twice, in their order.
fn two_positions(a: &Args, node: &mut N, net: Network) -> R<[(Loaded, Bilateral); 2]> {
    let (p1, p2) = (a.need("position")?, a.need("with")?);
    let mut out = vec![];
    for p in [p1, p2] {
        let l = load(p, node, net)?;
        let BilateralObj::Position(x) = l.obj.clone() else { return Err(format!("{p} is an {}, not a bilateral position", l.obj.kind())) };
        out.push((l, x));
    }
    let [x1, x2]: [(Loaded, Bilateral); 2] = out.try_into().map_err(|_| "two positions".to_string())?;
    if x1.0.lib != x2.0.lib {
        return Err("the two positions are of two libraries".into());
    }
    Ok([x1, x2])
}

/// A position's legs in a line; of a position of several markets, each leg's market by a short id (docs/LIVE-35.md, its
/// sixth note).
fn legs_line(x: &Bilateral) -> String {
    let several = x.legs.iter().any(|l| l.market != x.legs[0].market);
    x.legs.iter().map(|l| format!("{} {} at {} KAS{}", if l.dir == LONG { "A long" } else { "A short" }, fmt_kas(l.size as i128 * 100_000_000 / l.scale.max(1) as i128), fmt_kas(l.entry as i128), if several { format!(" (market {})", &to_hex(&l.market)[..16]) } else { String::new() })).collect::<Vec<_>>().join("; ")
}

/// The start of the refusals of `reserve_cmds::tick_pick` and `grid_tick_pick` where the feed's last reading is old.
const FEED_OLD: &str = "REFUSED: the feed's last reading";

/// A bilateral transaction, sent as it is (both keys here, or nobody's), or written partly signed for the other key
/// (`--partial FILE`: `key sign` lands it), as `position hand-over` does.
#[allow(clippy::too_many_arguments)]
fn sent_or_partial(a: &Args, title: &str, mk: &dyn Fn(thb::Swap) -> R<kpf_protocol::oracle_build::OBuilt>, keys: &kpf_protocol::tx::KeySet, net: Network, node: &mut N, lib: &[u8; 32], made: &[Made2], states: &[BilateralObj]) -> R<()> {
    let Some(path) = a.get("partial") else {
        let sg = mk(&|k| k)?.sign(keys).map_err(e)?;
        return sent(a, title, &sg, net, node, lib, made);
    };
    if a.has("submit") {
        return Err("--partial writes a transaction for the other key to sign last: it is not submitted here (drop --submit)".into());
    }
    let (part, size) = thb::sign_apart(&|f| mk(f).map_err(kpf_protocol::Error::Invalid), keys).map_err(e)?;
    println!("== {title} (partly signed)");
    println!("txid {}  bytes {size} when whole", part.tx.id());
    for (i, k) in part.open.iter().map(|(i, k)| (*i, *k)).chain(part.open_sigs.iter().map(|(i, _, k)| (*i, *k))) {
        println!("  in {i}: waits for the signature of {}", p2pk_address(&k, net));
    }
    let v = serde_json::json!({
        "format": BILATERAL_PARTIAL,
        "title": title,
        "network": net.name(),
        "library": to_hex(lib),
        "partial": serde_json::to_value(&part).map_err(e)?,
        "states": states.iter().map(|o| to_hex(&o.encode())).collect::<Vec<_>>(),
    });
    write_json(Path::new(path), &v)?;
    println!("written: {path}");
    println!("the other key signs last and lands it: `kpf key sign --tx {path} --lib GENESIS-tx.json --key KEY --node URL --submit`");
    Ok(())
}

/// `position merge`: the two positions `--position FILE --position FILE` (of the same two keys and terms) made one at the
/// first's slot (`KpfBiMerge`): by nobody's signature where every side's cooldown is nothing or even, by one side's key
/// alone with `--alone` where that side's own cooldown is nothing or even in both (review T32-2), by both keys' with
/// `--both` for any times. Unless both sign, the coin shown landed two max delays after each position (T32-3). The
/// funder pays the fees and the copy's 0.002 KAS.
pub fn merge_cmd(a: &Args) -> R<()> {
    let net = opts_with(a, &["position", "with", "both", "alone", "script"], true)?;
    let mut node = connect(a)?;
    let [(l1, x1), (l2, x2)] = two_positions(a, &mut node, net)?;
    if x1.flagged() || x2.flagged() {
        return merge_fee_cmd(a, net, &mut node, (l1, x1), (l2, x2));
    }
    let (d1, d2) = (l1.f.known_daa()?, l2.f.known_daa()?);
    let (s1, s2) = (OLive { daa: d1, ..live(&l1, x1.clone()) }, OLive { daa: d2, ..live(&l2, x2.clone()) });
    fn shown(x: &OLive<Bilateral>) -> kpf_protocol::bilateral::Shown<'_> {
        kpf_protocol::bilateral::Shown { x: &x.s, held: x.value as i64, landed: x.daa as i64 }
    }
    let refusal = |by: By| kpf_protocol::bilateral::merge_refusal(&shown(&s1), &shown(&s2), i64::MAX, by);
    if !a.has("alone") {
        if let Some(why) = refusal(if a.has("both") { By::Both } else { By::Nobody }) {
            let hint = if !a.has("both") && why.contains("odd") { " (--alone signs with your key where your own cooldown is nothing or even in both; --both with both keys)" } else { "" };
            return Err(format!("REFUSED: {why}{hint}. Nothing is sent"));
        }
    }
    let script = script_in(a, &l1.lib, "KpfBiMerge", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let by = by_of(a, &x1, &keys, &|by| refusal(by).map(String::from))?;
    if by == By::Both && !a.has("partial") && !(keys.has(&x1.a_key) && keys.has(&x1.b_key)) {
        return Err("REFUSED: --both asks A's and B's keys (--key twice, or the funder and --key); or --partial FILE for the other to sign last".into());
    }
    let r = rate(a)?;
    let lib = l1.lib;
    let (_, one) = tb::bilateral_merge(&lib, &s1, &s2, &script, by, Payer { funds: &fu, change_to: fk, rate: r }).map_err(e)?;
    let mk = |f: thb::Swap| -> R<kpf_protocol::oracle_build::OBuilt> {
        let sw = |x: &OLive<Bilateral>| OLive { s: Bilateral { a_key: f(x.s.a_key), b_key: f(x.s.b_key), ..x.s.clone() }, ..x.clone() };
        tb::bilateral_merge(&lib, &sw(&s1), &sw(&s2), &script, by, Payer { funds: &thb::swap_funds(&fu, f), change_to: f(fk), rate: r }).map(|t| t.0).map_err(e)
    };
    println!("one bilateral position of {} legs ({}): {}", one.legs_n(), if one.marked() { "marked: of any markets" } else { "of one market" }, legs_line(&one));
    println!("A's margin {} KAS, B's {} KAS; the counter margins {} (B keeps) and {} (A keeps); its births {} (each side's from the position where its time is later); the position cooldown is DAA {}; {}", fmt_kas(one.a_margin as i128), fmt_kas(one.b_margin as i128), fmt_kas(one.a_counter_margin as i128), fmt_kas(one.b_counter_margin as i128), kpf_protocol::bilateral::births_hex(&one.birth), one.cooldown, by.word());
    if by != By::Both {
        println!("unless both sign, nothing merges or nets it before two max delays ({} DAA) after it lands", 2 * one.t.late_daa);
    }
    alone_note(by);
    println!("{}", legs_limits(one.t.late_daa, one.dispute_period));
    if one.marked() && one.legs.iter().any(|l| l.market != one.legs[0].market) {
        println!("{MARKED_NOTE}");
    }
    let made = [Made2::Obj(0, BilateralObj::Position(one.clone()), None), Made2::Script(2, "KpfBiMerge")];
    sent_or_partial(a, "position merge", &mk, &keys, net, &mut node, &lib, &made, &[BilateralObj::Position(x1), BilateralObj::Position(x2), BilateralObj::Position(one)])
}

/// `position merge` where either position carries the flag of a holding fee (docs/DESIGN-SWITCHES.md, B.4 and B.10 row 5):
/// `KpfBiMergeHoldingFee`, both keys signing always (the flag says that a fee is there, not who pays it). Before they sign,
/// what the merge does to each payer (B.7, 9): the one position is liquidated as a whole, so the payer's margin of both
/// carries the fee, its liquidation comes later and costs the fee of the largest leg, and the position of no fee is
/// liquidated with it.
fn merge_fee_cmd(a: &Args, net: Network, node: &mut N, (l1, x1): (Loaded, Bilateral), (l2, x2): (Loaded, Bilateral)) -> R<()> {
    let (d1, d2) = (l1.f.known_daa()?, l2.f.known_daa()?);
    let (s1, s2) = (OLive { daa: d1, ..live(&l1, x1.clone()) }, OLive { daa: d2, ..live(&l2, x2.clone()) });
    fn shown(x: &OLive<Bilateral>) -> kpf_protocol::bilateral::Shown<'_> {
        kpf_protocol::bilateral::Shown { x: &x.s, held: x.value as i64, landed: x.daa as i64 }
    }
    if let Some(why) = kpf_protocol::bilateral::merge_fee_refusal(&shown(&s1), &shown(&s2), i64::MAX) {
        return Err(format!("REFUSED: {why}. Nothing is sent"));
    }
    if a.has("alone") || !a.has("both") {
        return Err("REFUSED: a bilateral position with a holding fee is merged by both keys alone (KpfBiMergeHoldingFee: the flag says that a fee is there, not who pays it): give --both and both keys (--key twice, or the funder and --key), or --both --partial FILE for the other to sign last".into());
    }
    let script = script_in(a, &l1.lib, "KpfBiMergeHoldingFee", node, net)?;
    let (fk, keys, fu) = funding(a, net, node)?;
    if !a.has("partial") && !(keys.has(&x1.a_key) && keys.has(&x1.b_key)) {
        return Err("REFUSED: --both asks A's and B's keys (--key twice, or the funder and --key); or --partial FILE for the other to sign last".into());
    }
    let (r, lib) = (rate(a)?, l1.lib);
    let (_, one) = tb::bilateral_merge_fee(&lib, &s1, &s2, &script, Payer { funds: &fu, change_to: fk, rate: r }).map_err(e)?;
    let mk = |f: thb::Swap| -> R<kpf_protocol::oracle_build::OBuilt> {
        let sw = |x: &OLive<Bilateral>| OLive { s: Bilateral { a_key: f(x.s.a_key), b_key: f(x.s.b_key), ..x.s.clone() }, ..x.clone() };
        tb::bilateral_merge_fee(&lib, &sw(&s1), &sw(&s2), &script, Payer { funds: &thb::swap_funds(&fu, f), change_to: f(fk), rate: r }).map(|t| t.0).map_err(e)
    };
    println!("one bilateral position of {} legs with a holding fee (KpfBiMergeHoldingFee, signed by both keys): {}", one.legs_n(), legs_line(&one));
    for line in fee_lines(&one, None) {
        println!("{line}");
    }
    println!("WHAT THE MERGE DOES TO A PAYER (docs/DESIGN-SWITCHES.md, B.7 row 9): the one position is liquidated as a whole: the payer's margin of both carries its fee, so its liquidation comes later and more fee is paid before it; its fee is the largest leg's; and a leg of no fee is liquidated with it. --apart keeps a fee position on a key of its own");
    println!("A's margin {} KAS, B's {} KAS; its births {} (each side's from the position where its time is later); the position cooldown is DAA {}", fmt_kas(one.a_margin as i128), fmt_kas(one.b_margin as i128), kpf_protocol::bilateral::births_hex(&one.birth), one.cooldown);
    let made = [Made2::Obj(0, BilateralObj::Position(one.clone()), None), Made2::Script(2, "KpfBiMergeHoldingFee")];
    sent_or_partial(a, "position merge", &mk, &keys, net, node, &lib, &made, &[BilateralObj::Position(x1), BilateralObj::Position(x2), BilateralObj::Position(one)])
}

/// `leg net`: two legs of one market of `--position` (`--legs I,J`, from 0, or the tool's pair: opposite ones first)
/// netted or combined (`KpfBiNet`), signed as `position merge` is (nobody, `--alone`, `--both`). After a netting the tool
/// offers each side's surplus (`--price KAS` or `--feed-log FILE`: what it may withdraw at that price), and with
/// `--withdraw-surplus` withdraws the funder's side's in the same pass (review T32-5: until it is out, a loser's false
/// close stakes as little as the least bond against the whole pot).
pub fn net_cmd(a: &Args) -> R<()> {
    let net = opts_with(a, &["position", "legs", "both", "alone", "price", "script", "withdraw-surplus", "withdraw-script", "t0", "force"], true)?;
    if a.has("withdraw-surplus") && a.has("partial") {
        return Err("--withdraw-surplus withdraws the surplus after a net sent here, not after one written partly signed".into());
    }
    let mut node = connect(a)?;
    let (l, x) = position_at(a, &mut node, net)?;
    if x.flagged() {
        return net_fee_cmd(a, net, &mut node, l, x);
    }
    let landed = l.f.known_daa()?;
    let (ia, ib) = match a.get("legs") {
        Some(s) => {
            let v: Vec<usize> = s.split(',').map(|t| t.trim().parse::<usize>().map_err(|_| format!("--legs I,J: `{s}`"))).collect::<R<Vec<_>>>()?;
            let [i, j] = v.as_slice() else { return Err("--legs I,J names two legs".into()) };
            (*i.min(j), *i.max(j))
        }
        None => x.net_pair().ok_or("REFUSED: the position has no two legs of one market to net or combine. Nothing is sent")?,
    };
    let ep = x.net_entry(ia, ib).ok_or("REFUSED: the two legs have no combined entry within their limit. Nothing is sent")?;
    if !a.has("alone") && !a.has("both") && !x.never_stated() {
        return Err("REFUSED: a side of this position has stated (its cooldown is odd): it is netted by the other side's key alone (--alone: your key, where your own cooldown is nothing or even) or by both keys (--both). Nothing is sent".into());
    }
    let script = script_in(a, &l.lib, "KpfBiNet", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let held = l.f.amount as i64;
    let by = by_of(a, &x, &keys, &|by| x.net(held, ia, ib, ep, landed as i64, i64::MAX, by).err().map(|m| m.to_string()))?;
    if by == By::Both && !a.has("partial") && !(keys.has(&x.a_key) && keys.has(&x.b_key)) {
        return Err("REFUSED: --both asks A's and B's keys (--key twice, or the funder and --key); or --partial FILE for the other to sign last".into());
    }
    let (la, lb) = (x.legs[ia], x.legs[ib]);
    // The withdrawal's time and price, held as `position withdraw` holds them, before anything is sent.
    // (A netting needs no price, and an old reading of the feed refuses only the withdrawal: docs/LIVE-35.md, its fifth
    // note.)
    let take_at = if a.has("withdraw-surplus") && la.dir != lb.dir {
        let mut at = || -> R<(i64, i64)> {
            let (t0, p) = tick_of(a, &mut node, x.t.late_daa)?;
            let feed = if !a.has("feed-log") {
                None
            } else if a.has("t0") {
                Some(crate::reserve_cmds::tick_pick(a)?.1)
            } else {
                Some(crate::reserve_cmds::grid_tick_pick(a, &mut node, x.t.late_daa)?.1)
            };
            price_checked(a, p, x.t.g_bps, feed, None)?;
            Ok((t0, p))
        };
        match at() {
            Ok(v) => Some(v),
            Err(m) if m.contains(FEED_OLD) => {
                println!("--withdraw-surplus: {m}. The netting needs no price and goes on; the surplus is not withdrawn in this pass (`position withdraw` once the feed reads again)");
                None
            }
            Err(m) => return Err(m),
        }
    } else {
        None
    };
    let pos = OLive { daa: landed, ..live(&l, x.clone()) };
    let r = rate(a)?;
    let lib = l.lib;
    let (_, result) = tb::bilateral_net(&lib, &pos, &script, ia, ib, ep, by, Payer { funds: &fu, change_to: fk, rate: r }).map_err(e)?;
    let mk = |f: thb::Swap| -> R<kpf_protocol::oracle_build::OBuilt> {
        let y = OLive { s: Bilateral { a_key: f(x.a_key), b_key: f(x.b_key), ..x.clone() }, ..pos.clone() };
        tb::bilateral_net(&lib, &y, &script, ia, ib, ep, by, Payer { funds: &thb::swap_funds(&fu, f), change_to: f(fk), rate: r }).map(|t| t.0).map_err(e)
    };
    println!("the legs {ia} and {ib}: {} ({}); {}", legs_line(&Bilateral { legs: vec![la, lb], ..x.clone() }), if la.dir == lb.dir { format!("one direction: combined at {} KAS", fmt_kas(ep as i128)) } else { "opposite directions: netted".into() }, by.word());
    alone_note(by);
    println!("{}", legs_limits(x.t.late_daa, x.dispute_period));
    let mut made = vec![Made2::Script(1, "KpfBiNet")];
    let mut states = vec![BilateralObj::Position(x.clone())];
    let mut take: Option<(Bilateral, i64, i64, Vec<i64>)> = None;
    match &result {
        kpf_protocol::bilateral::BilateralNet::Goes(y) => {
            println!("the position goes on with {} legs: {}; A's margin {} KAS, B's {} KAS; the counter margins {} and {} KAS (were {} and {}); its births {} (kept)", y.legs_n(), legs_line(y), fmt_kas(y.a_margin as i128), fmt_kas(y.b_margin as i128), fmt_kas(y.a_counter_margin as i128), fmt_kas(y.b_counter_margin as i128), fmt_kas(x.a_counter_margin as i128), fmt_kas(x.b_counter_margin as i128), kpf_protocol::bilateral::births_hex(&y.birth));
            made.insert(0, Made2::Obj(0, BilateralObj::Position(y.clone()), None));
            states.push(BilateralObj::Position(y.clone()));
            if la.dir != lb.dir {
                println!("NOTE: the netting scaled both counter margins down (R7): until a winner's surplus is out, a false close stakes as little as {} KAS (by A) or {} KAS (by B) against the whole pot of {} KAS (review T32-5). The tool offers each side's surplus{}", fmt_kas(y.bond_of(SIDE_A) as i128), fmt_kas(y.bond_of(SIDE_B) as i128), fmt_kas(y.pot() as i128), if a.has("withdraw-surplus") { ", and withdraws the funder's side's in this pass" } else { "; --withdraw-surplus withdraws the funder's side's in this pass" });
                let shown = match take_at {
                    Some((_, p)) => Some(p),
                    None if a.has("price") || a.has("feed-log") => match price_of(a) {
                        Ok(p) => Some(p),
                        Err(m) if m.contains(FEED_OLD) => {
                            println!("  ({m}: what each side may withdraw is not shown; the netting needs no price)");
                            None
                        }
                        Err(m) => return Err(m),
                    },
                    None => {
                        println!("  (give --price KAS or --feed-log FILE to see what each side may withdraw)");
                        None
                    }
                };
                if let Some(p) = shown {
                    let prices = market_prices(a, y, p)?;
                    for side in [SIDE_A, SIDE_B] {
                        let max = y.take_max(side, &prices);
                        if max >= kpf_protocol::bilateral::PAY_MIN {
                            let mine = y.key_of(side) == Some(fk);
                            println!("  side {} may withdraw {} KAS at {} KAS{}: kpf position withdraw --position <the position's file> --side {} --amount {} --feed-log FILE", side_word(side), fmt_kas(max as i128), fmt_kas(p as i128), if mine { " (the funder's side)" } else { "" }, if side == SIDE_A { "a" } else { "b" }, fmt_kas(max as i128));
                            if mine && take_at.is_some() {
                                take = Some((y.clone(), side, max, prices.clone()));
                            }
                        }
                    }
                    if take_at.is_some() && take.is_none() {
                        println!("  --withdraw-surplus: the funder's side has no surplus of 0.1 KAS or more at this price, or the funder is neither side: nothing is withdrawn");
                    }
                }
            }
        }
        kpf_protocol::bilateral::BilateralNet::Ends { pay_a, pay_b } => println!("the two legs were all the position had and cancel whole: the position ends; A is paid {} KAS, B {} KAS", fmt_kas(*pay_a as i128), fmt_kas(*pay_b as i128)),
    }
    let (Some((y, side, amount, prices)), Some((t0, _))) = (take, take_at) else {
        return sent_or_partial(a, "leg net", &mk, &keys, net, &mut node, &lib, &made, &states);
    };
    let sg = mk(&|k| k)?.sign(&keys).map_err(e)?;
    sent(a, "leg net", &sg, net, &mut node, &lib, &made)?;
    take_surplus(a, net, &mut node, &lib, &keys, fk, &sg, &y, side, amount, &prices, t0)
}

/// `leg net` of a position under the count's flag of a holding fee (`KpfBiNetHoldingFee`; docs/DESIGN-SWITCHES.md, its
/// section on the net's twin), signed as `leg net` is (nobody, `--alone`, `--both`). Where the pair's cancelled units owe
/// each other a fee on balance it is paid to the landing of the latest coin shown, and only the side it is paid to signs
/// for it (`--alone` with its key, or `--both`). Each sum is rounded against its payer unless its payee signs. Before it
/// is signed: what each fee moves and writes.
fn net_fee_cmd(a: &Args, net: Network, node: &mut N, l: Loaded, x: Bilateral) -> R<()> {
    if a.has("withdraw-surplus") {
        return Err("REFUSED: --withdraw-surplus is not built with a net of a position with a holding fee: withdraw after the net lands (`position withdraw`). Nothing is sent".into());
    }
    let landed = l.f.known_daa()?;
    let (ia, ib) = match a.get("legs") {
        Some(s) => {
            let v: Vec<usize> = s.split(',').map(|t| t.trim().parse::<usize>().map_err(|_| format!("--legs I,J: `{s}`"))).collect::<R<Vec<_>>>()?;
            let [i, j] = v.as_slice() else { return Err("--legs I,J names two legs".into()) };
            (*i.min(j), *i.max(j))
        }
        None => x.net_pair().ok_or("REFUSED: the position has no two legs of one market to net or combine. Nothing is sent")?,
    };
    let ep = x.net_entry(ia, ib).ok_or("REFUSED: the two legs have no combined entry within their limit. Nothing is sent")?;
    if !a.has("alone") && !a.has("both") && !x.never_stated() {
        return Err("REFUSED: a side of this position has stated (its cooldown is odd): it is netted by the other side's key alone (--alone: your key, where your own cooldown is nothing or even) or by both keys (--both). Nothing is sent".into());
    }
    let script = script_in(a, &l.lib, "KpfBiNetHoldingFee", node, net)?;
    let (fk, keys, fu) = funding(a, net, node)?;
    let held = l.f.amount as i64;
    // (The time the cancelled units are paid to: the latest coin's landing, where they owe a fee on balance.)
    let latest = fu.iter().map(|c| c.daa as i64).max().unwrap_or(0);
    let t = x.net_fee_time(ia, ib, latest);
    let by = by_of(a, &x, &keys, &|by| x.net_fee(held, ia, ib, ep, t, landed as i64, i64::MAX, by).err().map(|m| m.to_string()))?;
    if let Err(why) = x.net_fee(held, ia, ib, ep, t, landed as i64, i64::MAX, by) {
        let hint = if why.to_string().contains("the side it is paid to signs") { " (--alone with the key of the side it is paid to, or --both)" } else { "" };
        return Err(format!("REFUSED: {why}{hint}. Nothing is sent"));
    }
    if by == By::Both && !a.has("partial") && !(keys.has(&x.a_key) && keys.has(&x.b_key)) {
        return Err("REFUSED: --both asks A's and B's keys (--key twice, or the funder and --key); or --partial FILE for the other to sign last".into());
    }
    let pos = OLive { daa: landed, ..live(&l, x.clone()) };
    let r = rate(a)?;
    let lib = l.lib;
    let (_, result) = tb::bilateral_net_fee(&lib, &pos, &script, ia, ib, ep, t, by, Payer { funds: &fu, change_to: fk, rate: r }).map_err(e)?;
    let (_, fees) = x.net_fee_full(held, ia, ib, ep, t, landed as i64, i64::MAX, by).map_err(e)?;
    let mk = |f: thb::Swap| -> R<kpf_protocol::oracle_build::OBuilt> {
        let y = OLive { s: Bilateral { a_key: f(x.a_key), b_key: f(x.b_key), ..x.clone() }, ..pos.clone() };
        tb::bilateral_net_fee(&lib, &y, &script, ia, ib, ep, t, by, Payer { funds: &thb::swap_funds(&fu, f), change_to: f(fk), rate: r }).map(|t| t.0).map_err(e)
    };
    let (la, lb) = (x.legs[ia], x.legs[ib]);
    println!("the legs {ia} and {ib}: {} ({}); {} (KpfBiNetHoldingFee)", legs_line(&Bilateral { legs: vec![la, lb], fees: vec![], ..x.clone() }), if la.dir == lb.dir { format!("one direction: combined at {} KAS", fmt_kas(ep as i128)) } else { "opposite directions: netted".into() }, by.word());
    alone_note(by);
    let side = |a_pays: bool| if a_pays { ("A", "B") } else { ("B", "A") };
    if fees.early != 0 {
        let (p, q) = side(fees.early > 0);
        println!("HOLDING FEE: the leg of the earlier clock pays what its units owe to the later clock: {} KAS from {p} to {q}, rounded against {p}{}", fmt_kas(fees.early.abs() as i128), if (fees.early > 0 && by.b_signs()) || (fees.early < 0 && by.a_signs()) { " (down: its payee signs)" } else { " (up: its payee does not sign)" });
    }
    if la.dir == lb.dir {
        match fees.merged {
            Some(m) => {
                let lm = XLeg { size: la.size + lb.size, entry: ep, ..la };
                let (p, q) = side(m.a_pays(&lm));
                println!("HOLDING FEE: the combined leg's fee is the two days summed: {} sompi a unit a day, {} KAS a day, {p} pays {q}, counted from DAA {} (the later clock)", m.fee.abs(), fmt_kas(m.day(&lm) as i128), m.from);
            }
            None => println!("HOLDING FEE: the two legs' days cancel: the combined leg has no fee"),
        }
    } else if fees.cancelled.0 != 0 {
        let (p, q) = side(fees.cancelled.0 > 0);
        println!("HOLDING FEE: the cancelled units owed each other {} sompi a day on balance, {p} paying {q}: {} KAS paid to DAA {t} (signed by {q}: an earlier time would cost it), and nothing after", fees.cancelled.0.abs(), fmt_kas(fees.cancelled.1 as i128));
    } else if fa_or_fb(&x, ia, ib) {
        println!("HOLDING FEE: the cancelled units owe each other nothing on balance: what is left of the larger leg keeps its fee and its clock");
    }
    println!("{}", legs_limits(x.t.late_daa, x.dispute_period));
    let mut made = vec![Made2::Script(1, "KpfBiNetHoldingFee")];
    let mut states = vec![BilateralObj::Position(x.clone())];
    match &result {
        kpf_protocol::bilateral::BilateralNet::Goes(y) => {
            println!("the position goes on with {} legs: {}; A's margin {} KAS, B's {} KAS; the counter margins {} and {} KAS (were {} and {}); its births {} (kept)", y.legs_n(), legs_line(y), fmt_kas(y.a_margin as i128), fmt_kas(y.b_margin as i128), fmt_kas(y.a_counter_margin as i128), fmt_kas(y.b_counter_margin as i128), fmt_kas(x.a_counter_margin as i128), fmt_kas(x.b_counter_margin as i128), kpf_protocol::bilateral::births_hex(&y.birth));
            for line in fee_lines(y, None) {
                println!("{line}");
            }
            if !y.has_fee() {
                println!("NOTE: no leg carries a holding fee now, and the position keeps the count's flag: it is merged by both keys (KpfBiMergeHoldingFee) and netted by KpfBiNetHoldingFee, as a position with a fee is (docs/DESIGN-SWITCHES.md, its section on the net's twin)");
            }
            made.insert(0, Made2::Obj(0, BilateralObj::Position(y.clone()), None));
            states.push(BilateralObj::Position(y.clone()));
        }
        kpf_protocol::bilateral::BilateralNet::Ends { pay_a, pay_b } => println!("the two legs were all the position had and cancel whole: the position ends; A is paid {} KAS, B {} KAS", fmt_kas(*pay_a as i128), fmt_kas(*pay_b as i128)),
    }
    sent_or_partial(a, "leg net", &mk, &keys, net, node, &lib, &made, &states)
}

/// Whether either of the legs `ia`, `ib` carries a holding fee.
fn fa_or_fb(x: &Bilateral, ia: usize, ib: usize) -> bool {
    x.fee_of(ia).is_some() || x.fee_of(ib).is_some()
}

/// Review T32-5: the funder's side's surplus withdrawn from the position a netting left (`y`, output 0 of the net `sg`)
/// in the same pass: a withdrawal (`KpfBiState`, its copy `--withdraw-script` or found at the node) of `amount` at the prices
/// `prices` of `t0`, funded by the net's change to the funder. Until it is out a loser's false close stakes as little
/// as the least bond against the whole pot. A withdrawal the cooldown or the model refuses is said, and not sent.
#[allow(clippy::too_many_arguments)]
fn take_surplus(a: &Args, net: Network, node: &mut N, lib: &[u8; 32], keys: &kpf_protocol::tx::KeySet, fk: [u8; 32], sg: &OSigned, y: &Bilateral, side: i64, amount: i64, prices: &[i64], t0: i64) -> R<()> {
    if t0 < y.time_of(side).unwrap_or(0) {
        println!("--withdraw-surplus: side {}'s own cooldown is DAA {} (its last statement's): its surplus is withdrawn from then (position withdraw). Nothing more is sent", side_word(side), y.time_of(side).unwrap_or(0));
        return Ok(());
    }
    let mut s = a.with_only(&["node", "network"]);
    if let Some(p) = a.get("withdraw-script") {
        s.set("script", p);
    }
    let id = sg.tx.id();
    let o = &sg.tx.outputs[0];
    let pos = OLive { s: y.clone(), value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: id, index: 0 }, daa: 0 };
    let spk = kpf_protocol::tx::p2pk_spk(&fk);
    let change: Vec<KeyUtxo> = sg.tx.outputs.iter().enumerate().filter(|(_, o)| o.script_public_key == spk && o.covenant.is_none()).map(|(i, o)| KeyUtxo { outpoint: TransactionOutpoint { transaction_id: id, index: i as u32 }, amount: o.value, daa: 0, key: fk }).collect();
    if change.is_empty() {
        println!("--withdraw-surplus: the net left the funder no change to pay the withdrawal's bond and fee: position withdraw it. Nothing more is sent");
        return Ok(());
    }
    let script = script_in(&s, lib, "KpfBiStateWithdraw", node, net)?;
    let (b, st, tk) = match tb::bilateral_withdraw(lib, &pos, &script, side, amount, prices, t0, Payer { funds: &change, change_to: fk, rate: rate(a)? }) {
        Ok(t) => t,
        Err(m) => {
            println!("--withdraw-surplus: the withdrawal is refused ({m}). Nothing more is sent");
            return Ok(());
        }
    };
    println!("--withdraw-surplus: side {} withdraws {} KAS from the position the netting left, in this pass, funded by the net's change", side_word(side), fmt_kas(amount as i128));
    let on = y.bound(KIND_POSITION_WITHDRAW, side, t0);
    show_stated(&on, &st, &tk, None);
    let sg2 = sign_bound(a, node, b, keys, Bound::Land(t0 + y.t.late_daa))?;
    let landed_at = p2sh_address(&pinned::kit().object(lib, &st.hash()), net);
    sent(a, "position withdraw", &sg2, net, node, lib, &[Made2::Obj(0, BilateralObj::Statement { on, st, said: tk.said() }, None), Made2::Script(1, "KpfBiState")])?;
    // (Review T35-7: killed where it has not landed by its time and max delay.)
    // (The position it spends is the net's output, in no block yet: no wait ends by it.)
    crate::ocmds::landed_or_killed(a, node, &sg2, &landed_at, None, t0 + y.t.late_daa, keys, &change, net)
}

/// `executor run --dir DIR --jobs merge,net`: one pass over the positions of the folder `DIR` that are the funder's (or of
/// `--keys`): the oldest pair with one counterparty that nobody's signature merges, or else the key's alone (the
/// other side stated: review T32-2), is merged, else a pair of legs of one market is netted (opposite ones first),
/// the same way. One transaction a pass, and after a netting the withdrawal of `--withdraw-surplus`; the rest waits for the next
/// pass (two max delays after what it changed landed: the position cooldown). A position whose side a note of the keys
/// offers is left as it is: a merge or a net would end the note.
pub(crate) fn watch_dir(a: &Args, net: Network, node: &mut N) -> R<()> {
    let dir = a.need("dir")?;
    let me: Vec<[u8; 32]> = match a.get("keys") {
        Some(ks) => ks.split(',').map(|k| crate::keys::party(k.trim(), net)).collect::<R<Vec<_>>>()?,
        None => vec![crate::cmds::funder_and_keys(a, true)?.map(|f| f.key).unwrap_or([0; 32])],
    };
    let mut files: Vec<String> = std::fs::read_dir(dir).map_err(|x| format!("{dir}: {x}"))?.flatten().map(|en| en.path()).filter(|p| p.extension().and_then(|x| x.to_str()) == Some("json")).map(|p| p.display().to_string()).collect();
    files.sort();
    let mut found: Vec<(String, OLive<Bilateral>)> = vec![];
    let mut offers: Vec<BilateralOffer> = vec![];
    for f in files {
        let Ok(l) = load(&f, node, net) else { continue };
        match l.obj.clone() {
            // (A position with a holding fee is merged by both signatures alone: not by this loop. It is netted by the
            // net's twin, `tb::nets_fee_of`.)
            BilateralObj::Position(x) if me.contains(&x.a_key) || me.contains(&x.b_key) => found.push((f, live(&l, x))),
            BilateralObj::Offer(o) => offers.push(o),
            _ => {}
        }
    }
    println!("{} bilateral positions of your keys in {dir}", found.len());
    let done = merge_or_net(a, &me, found, &offers, None)?;
    if done.took.is_empty() {
        println!("nothing to merge or net now: one position a counterparty and one leg a market, or what is left waits for its time (two max delays after it landed, a side's cooldown, or a margin a netting would take below nothing)");
    }
    Ok(())
}

/// What the loop tells the pass of its round (docs/DESIGN-SORT-LIVE.md, "As built, the merge by default"): the pass is its
/// housekeeping there, and holds back what it should not take.
#[derive(Clone, Copy)]
pub(crate) struct Housekeeping<'a> {
    /// `--bond-max` where it is said: no merge lifts a position's bond above it, since the loop disputes no price point
    /// of a bond above it (review IR3-6).
    pub bond_max: Option<i64>,
    /// The job net is on by default, not named: only a net that moves no fee and leaves no surplus (`plain_net_of`).
    pub plain_net: bool,
    /// The tickets of the loop's keys that no merge of the loop's may end, of any markets (docs/DESIGN-LAYOUT-W3.md, "As
    /// built, a ticket a market"): its job `exits` would not place them again, so their legs would have no stop. A merge
    /// that ends one (a side keeps one input's birth and time, and raises its time where it signs) is not made. The loop
    /// merges positions of several markets since its job `exits` keeps one ticket a market (it kept one on leg 1, and
    /// merged one market alone: review IR22-1). Each with what the loop says of it where it holds a merge back.
    pub keep: &'a [(kpf_protocol::exit::ExitNote, String)],
    /// The positions on which a stop or a take closes the whole position (a ticket's level that keeps nothing, or a
    /// time; or the folder's levels that keep nothing for a market and direction a watched side holds there), each with
    /// what the loop says of it. A close is of the whole position and no statement closes one leg, so a merge that adds a
    /// market to such a position would have that stop close the added market's legs too, which it was never set for: the
    /// loop makes no such merge (it does not change what a stop does on its own). Within one market it merges as before.
    pub whole: &'a [(TransactionOutpoint, String)],
    /// The funder's coins of the loop's round that no send of the loop's own spends (`ocmds::Ledger`). The pass funds
    /// itself from one of them, the smallest that landed at or after the time its transaction shows (`coin_for`), which
    /// the round's record gives the command it runs (`ocmds::ledger_next`; review IR22-2).
    pub coins: &'a [KeyUtxo],
}

/// What a pass spent and what it says beside what it sent.
#[derive(Default)]
pub(crate) struct Passed {
    /// The positions the pass's transaction spends; none where it sent nothing.
    pub took: Vec<TransactionOutpoint>,
    /// What is for the alarms of a loop: a set-off that left a surplus (review T32-5).
    pub said: Vec<String>,
    /// The earliest DAA of a coin it waits for: a merge or a net that none of the funder's coins landed late enough to
    /// fund (a position that carries a position cooldown asks one that landed two max delays after it did).
    pub waits: Option<i64>,
    /// The merges not made for a ticket of `Housekeeping::keep` they would end or a stop of `Housekeeping::whole` they would
    /// widen to another market: the two positions' files and why.
    pub held: Vec<(String, String, String)>,
}

/// The least a coin holds that funds a pass (1 KAS): the fee, the copy's 0.002 KAS and a change worth keeping.
const COIN_LEAST: u64 = 100_000_000;

/// The coin the pass funds a transaction that shows an input landed at or after `time` from: where one of the positions it
/// takes (`landed`) landed then, as the builder shows it (`landed_from`: a position fresh from its match), any coin;
/// else the smallest of `coins` that landed then and holds `COIN_LEAST`, else the largest that landed then. None where
/// none did.
fn coin_for(coins: &[KeyUtxo], time: i64, landed: &[u64]) -> Option<KeyUtxo> {
    let by_position = landed.iter().any(|d| *d as i64 >= time);
    let late: Vec<&KeyUtxo> = coins.iter().filter(|c| by_position || c.daa as i64 >= time).collect();
    late.iter().filter(|c| c.amount >= COIN_LEAST).min_by_key(|c| c.amount).or_else(|| late.iter().max_by_key(|c| c.amount)).map(|c| (**c).clone())
}


/// The net a loop's job takes where `net` is not named (`Housekeeping::plain_net`) on `x` for the key `k`: one that moves
/// no fee and leaves no surplus. Two legs that are all the position has, set off (it ends, both sides paid), else two
/// of one direction combined; the pair, its entry and who signs, as `tb::nets_of`. None on a position with a holding
/// fee (its net settles what the earlier leg's units owe at once) and where a set-off would leave the position smaller:
/// its surplus is a margin only the key's own withdrawal takes out, and until it is out a false close stakes as little as
/// the least bond against the whole pot (review T32-5). That is the key's own to ask: `--jobs ...,net`.
fn plain_net_of(x: &OLive<Bilateral>, k: &[u8; 32]) -> Option<(usize, usize, i64, By)> {
    if x.s.flagged() {
        return None;
    }
    let n = x.s.legs.len();
    let bys: Vec<By> = if x.s.a_key == *k { vec![By::Nobody, By::A] } else if x.s.b_key == *k { vec![By::Nobody, By::B] } else { vec![By::Nobody] };
    let pairs: Vec<(usize, usize)> = (0..n).flat_map(|i| (i + 1..n).map(move |j| (i, j))).collect();
    let net_by = |ia: usize, ib: usize, ep: i64, by: By| x.s.net(x.value as i64, ia, ib, ep, x.daa as i64, tb::net_coin_time(x, by), by);
    for (ia, ib) in pairs.iter().copied().filter(|(i, j)| x.s.legs[*i].dir != x.s.legs[*j].dir) {
        if let Some(by) = bys.iter().copied().find(|by| matches!(net_by(ia, ib, 0, *by), Ok(kpf_protocol::bilateral::BilateralNet::Ends { .. }))) {
            return Some((ia, ib, 0, by));
        }
    }
    for (ia, ib) in pairs.iter().copied().filter(|(i, j)| x.s.legs[*i].dir == x.s.legs[*j].dir) {
        let Some(ep) = x.s.net_entry(ia, ib) else { continue };
        if let Some(by) = bys.iter().copied().find(|by| net_by(ia, ib, ep, *by).is_ok()) {
            return Some((ia, ib, ep, by));
        }
    }
    None
}

/// The pass over `found`, the keys' positions of a folder (each with its file), `me` the keys: the merge or the net
/// `watch_dir` describes, one transaction, by `merge_cmd` or `net_cmd`. `offers`: the notes of the folder; a position a
/// note of the keys offers (an exit's ticket is no offer) is left as it is. `hk`: the loop's, which also leaves out what
/// it should not take (`Housekeeping`) and says what the pass did to it.
pub(crate) fn merge_or_net(a: &Args, me: &[[u8; 32]], mut found: Vec<(String, OLive<Bilateral>)>, offers: &[BilateralOffer], hk: Option<&Housekeeping>) -> R<Passed> {
    let mut waits: Option<i64> = None;
    let mut wait_for = |t: i64| waits = Some(waits.map_or(t, |w| w.min(t)));
    let wants: Vec<&str> = a.get("jobs").map(|s| s.split(',').map(str::trim).collect()).unwrap_or_default();
    if let Some(bad) = wants.iter().find(|w| !["merge", "net"].contains(w)) {
        return Err(format!("--dir takes --jobs merge and net, not `{bad}` (a statement is watched by --statement FILE)"));
    }
    // (A note of a side offered is of the position as it stands: a merge or a net writes another, and the note is of no
    // position. The leaver left it so; it is left alone.)
    found.retain(|(_, l)| !offers.iter().any(|o| me.contains(&o.key) && crate::exit_cmds::note_of(o).is_none() && o.of_position(&l.s)));
    let lives: Vec<OLive<Bilateral>> = found.iter().map(|(_, x)| x.clone()).collect();
    let mut said = vec![];
    let mut held: Vec<(String, String, String)> = vec![];
    // (A delegate holds no key of the participant's: it merges and nets by nobody's signature alone, and never sets off
    // two legs of opposite directions, which leaves a surplus only the participant's key withdraws: docs/DESIGN-STEP3-
    // OFFERED.md 3.2, 7; review T33's Q16.)
    let delegate = a.has("watch-for");
    for k in me {
        if wants.contains(&"merge") {
            // (`merges_of` takes no position under the flag: `KpfBiMerge` refuses it, and its twin asks both keys. Where
            // `--bond-max` is said, no merge lifts a bond above it: a price point of such a bond is not disputed.)
            fn shown(x: &OLive<Bilateral>) -> kpf_protocol::bilateral::Shown<'_> {
                kpf_protocol::bilateral::Shown { x: &x.s, held: x.value as i64, landed: x.daa as i64 }
            }
            let bond_ok = |i: usize, j: usize, by: By| {
                let Some(cap) = hk.and_then(|h| h.bond_max) else { return true };
                Bilateral::merge(&shown(&lives[i]), &shown(&lives[j]), i64::MAX, by).map_or(true, |one| one.bond_of(SIDE_A).max(one.bond_of(SIDE_B)) <= cap)
            };
            // (The first ticket of `keep` live on either position and not on their merge: a ticket the loop would not place
            // again, whose leg the merge would leave with no stop. A side keeps the birth and time of the input whose time
            // is later, and raises its time where it signs: the other input's tickets end, or all of the side's.)
            let ends = |i: usize, j: usize, by: By| -> Option<String> {
                let keep = hk.map(|h| h.keep).unwrap_or_default();
                let on = |n: &kpf_protocol::exit::ExitNote, x: &Bilateral| n.on_183(x).is_some();
                let one = Bilateral::merge(&shown(&lives[i]), &shown(&lives[j]), i64::MAX, by).ok();
                keep.iter().find(|(n, _)| (on(n, &lives[i].s) || on(n, &lives[j].s)) && one.as_ref().is_none_or(|o| !on(n, o))).map(|(_, why)| why.clone())
            };
            // (A stop or take of `whole`, which closes the whole position, on an input the other adds a market to: the
            // merge would have it close that market's legs too. Within one market, or where the other input adds no
            // market, its meaning stays and the merge is made.)
            let widens = |i: usize, j: usize| -> Option<String> {
                let whole = hk.map(|h| h.whole).unwrap_or_default();
                let markets = |x: &Bilateral| x.legs.iter().map(|l| l.market).collect::<Vec<_>>();
                [(i, j), (j, i)].into_iter().find_map(|(p, q)| {
                    let (mine, other) = (markets(&lives[p].s), markets(&lives[q].s));
                    if other.iter().all(|m| mine.contains(m)) {
                        return None;
                    }
                    whole.iter().find(|(op, _)| *op == lives[p].op).map(|(_, why)| why.clone())
                })
            };
            let mut chosen = None;
            for (i, j, by) in tb::merges_of(&lives, k) {
                if (delegate && by != By::Nobody) || !bond_ok(i, j, by) {
                    continue;
                }
                if let Some(why) = widens(i, j).or_else(|| ends(i, j, by)) {
                    held.push((found[i].0.clone(), found[j].0.clone(), why));
                    continue;
                }
                let time = tb::merge_coin_time(&lives[i], &lives[j], by);
                match hk {
                    Some(h) => match coin_for(h.coins, time, &[lives[i].daa, lives[j].daa]) {
                        Some(c) => {
                            chosen = Some((i, j, by, Some(c)));
                            break;
                        }
                        None => wait_for(time),
                    },
                    None => {
                        chosen = Some((i, j, by, None));
                        break;
                    }
                }
            }
            if let Some((i, j, by, coin)) = chosen {
                println!("merge: {} and {} (one counterparty, {})", found[i].0, found[j].0, by.word());
                let mut next = a.with_only(&["funder", "funding", "node", "network", "submit", "out-dir", "no-save", "key"]);
                next.command = "position merge".into();
                if let (Some(_), Some(c)) = (hk, coin) {
                    println!("merge: on the funder's coin {}:{} ({} KAS)", c.outpoint.transaction_id, c.outpoint.index, fmt_kas(c.amount as i128));
                    crate::ocmds::ledger_next(c);
                }
                if let Some(s) = a.get("merge-script") {
                    next.set("script", s);
                }
                if by != By::Nobody {
                    next.set("alone", "");
                }
                next.set("position", &found[i].0);
                next.set("with", &found[j].0);
                merge_cmd(&next)?;
                return Ok(Passed { took: vec![lives[i].op, lives[j].op], said, waits: None, held });
            }
        }
        if wants.contains(&"net") {
            let plain = hk.is_some_and(|h| h.plain_net);
            let mut nets = |x: &OLive<Bilateral>| {
                let n = if plain { plain_net_of(x, k) } else if x.s.flagged() { tb::nets_fee_of(x, k) } else { tb::nets_of(x, k) };
                n.filter(|(ia, ib, _, by)| !delegate || (*by == By::Nobody && x.s.legs[*ia].dir == x.s.legs[*ib].dir)).and_then(|n| match hk {
                    // (The coin it shows landed at or after the net's time: one of the funder's, or the pass waits for one.)
                    Some(h) => match coin_for(h.coins, tb::net_coin_time(x, n.3), &[x.daa]) {
                        Some(c) => Some((n, Some(c))),
                        None => {
                            wait_for(tb::net_coin_time(x, n.3));
                            None
                        }
                    },
                    None => Some((n, None)),
                })
            };
            if let Some((idx, ((ia, ib, ep, by), coin))) = lives.iter().enumerate().find_map(|(i, x)| nets(x).map(|n| (i, n))) {
                println!("net: the legs {ia} and {ib} of {} ({})", found[idx].0, by.word());
                let mut next = a.with_only(&["funder", "funding", "node", "network", "submit", "out-dir", "no-save", "key", "price", "feed-log", "withdraw-surplus", "withdraw-script", "t0", "force"]);
                next.command = "leg net".into();
                if let (Some(_), Some(c)) = (hk, coin) {
                    println!("net: on the funder's coin {}:{} ({} KAS)", c.outpoint.transaction_id, c.outpoint.index, fmt_kas(c.amount as i128));
                    crate::ocmds::ledger_next(c);
                }
                let flag = if lives[idx].s.flagged() { "net-fee-script" } else { "net-script" };
                if let Some(s) = a.get(flag) {
                    next.set("script", s);
                }
                if by != By::Nobody {
                    next.set("alone", "");
                }
                if lives[idx].s.flagged() {
                    next.unset("withdraw-surplus");
                }
                next.set("position", &found[idx].0);
                next.set("legs", &format!("{ia},{ib}"));
                net_cmd(&next)?;
                // (A set-off the key asked by name that leaves the position smaller: its surplus is the key's to withdraw,
                // which no loop does for it, and until it is out a false close stakes the least bond against the whole
                // pot: review T32-5. Said where the loop sent it.)
                let x = &lives[idx];
                if hk.is_some() && !x.s.flagged() && x.s.legs[ia].dir != x.s.legs[ib].dir {
                    if let Ok(kpf_protocol::bilateral::BilateralNet::Goes(y)) = x.s.net(x.value as i64, ia, ib, ep, x.daa as i64, i64::MAX, by) {
                        said.push(format!("the net of the legs {ia} and {ib} of {} set off units and left the position smaller: its surplus stays in the position until you withdraw it (`position withdraw`; a withdrawal is a statement of yours, review T32-8), and until then a false close of it stakes as little as {} KAS (by A) or {} KAS (by B) against the whole pot of {} KAS (review T32-5)", found[idx].0, fmt_kas(y.bond_of(SIDE_A) as i128), fmt_kas(y.bond_of(SIDE_B) as i128), fmt_kas(y.pot() as i128)));
                    }
                }
                return Ok(Passed { took: vec![lives[idx].op], said, waits: None, held });
            }
        }
    }
    Ok(Passed { took: vec![], said, waits, held })
}

// ================================================================ step 3: the offered side (docs/DESIGN-STEP3-OFFERED.md 2, 4 and 6.3;
// its last section, review T33, holds)
//
// A side offered by a note (`offer place`), cancelled by its leaver (`offer cancel`) or refunded by anyone after its
// expiry (`offer refund`), taken by a newcomer that signs alone (`offer take`), and the book of a market's offered sides
// and orders (`book --form bilateral`). What a taker is shown and refused is section 4's: the committee line (review
// T33's Q10, no way to force it), the least max delay (Q14), the side's maintenance with what it adds (Q8).

/// The bilateral objects of the files of the folder `dir`, each with its file's path (a file of no bilateral object is
/// left out).
/// The positions of the folder `dir` as the committee's line counts their pots: of both margins in the position (183
/// bytes) and of a side behind a reserve (249 bytes: its 183 bytes' pot, the margin of a side in the position and the
/// least of a side behind; review IR10-9).
pub(crate) fn positions_in(dir: &str, node: &mut N, net: Network) -> R<Vec<Bilateral>> {
    Ok(loaded_in(dir, node, net)?.into_iter().filter_map(|(_, l)| match l.obj {
        BilateralObj::Position(y) => Some(y),
        BilateralObj::Either(kpf_protocol::either::EitherObj::Position(p)) => Some(p.x),
        _ => None,
    }).collect())
}

/// The gross of the reserves of the 249 form in the folder `dir`, each once, of its rows in `markets` at each market's
/// price (review IR10-9: the line read the 171-byte family's reserves, which no live command makes, and none of these).
pub(crate) fn reserves_gross_in(dir: &str, markets: &[([u8; 32], i64)], node: &mut N, net: Network) -> R<i128> {
    let (mut seen, mut all) = (vec![], 0i128);
    for (_, l) in loaded_in(dir, node, net)? {
        let BilateralObj::Either(kpf_protocol::either::EitherObj::Reserve { r, .. }) = &l.obj else { continue };
        if seen.contains(&r.sid) {
            continue;
        }
        seen.push(r.sid);
        for x in r.rows.iter().filter(|x| !x.no_market() && x.scale > 0) {
            if let Some((_, p)) = markets.iter().find(|(m, _)| *m == x.key.market) {
                all += x.gross as i128 * *p as i128 / x.scale as i128;
            }
        }
    }
    Ok(all)
}

pub(crate) fn loaded_in(dir: &str, node: &mut N, net: Network) -> R<Vec<(String, Loaded)>> {
    let mut files: Vec<String> = std::fs::read_dir(dir).map_err(|x| format!("{dir}: {x}"))?.flatten().map(|en| en.path()).filter(|p| p.extension().and_then(|x| x.to_str()) == Some("json")).map(|p| p.display().to_string()).collect();
    files.sort();
    Ok(files.into_iter().filter_map(|f| load(&f, node, net).ok().map(|l| (f, l))).collect())
}

/// The note of an offered side of the file at `path`.
fn offer_at(path: &str, node: &mut N, net: Network) -> R<(Loaded, BilateralOffer)> {
    let l = load(path, node, net)?;
    let BilateralObj::Offer(o) = l.obj else { return Err(format!("{path} is an {}, not the note of an offered side", l.obj.kind())) };
    Ok((l, o))
}

/// Whether the file at `path` holds a broken position (review T32-7): one whose count of legs is not its chain's, which
/// only a close by both loads.
pub(crate) fn broken_at(path: &str) -> bool {
    let Ok(v) = read_json(path) else { return false };
    let Some(b) = v.get("bilateral").and_then(Value::as_str).and_then(|h| from_hex(h).ok()) else { return false };
    BilateralObj::decode(&b).is_err() && BilateralObj::decode_to_close(&b).is_ok()
}

/// The side a key of `keys` holds of `x`: the funder's own first.
fn side_held(x: &Bilateral, funder: &[u8; 32], keys: &kpf_protocol::tx::KeySet) -> Option<i64> {
    [SIDE_A, SIDE_B].into_iter().find(|s| x.key_of(*s) == Some(*funder)).or_else(|| [SIDE_A, SIDE_B].into_iter().find(|s| x.key_of(*s).is_some_and(|k| keys.has(&k))))
}

/// The committees `--committee FILE` (repeated) name: each file's committee and its covenant id.
fn committees_given(a: &Args, node: &mut N, net: Network) -> R<Vec<([u8; 32], kpf_protocol::committee::Committee)>> {
    let mut v = vec![];
    for path in a.all("committee") {
        let mut one = Args::default();
        one.set("committee", path);
        let r = crate::ccmds::committee_of(&one, "committee", node, net)?;
        let id = r.id.map(|h| h.as_bytes()).ok_or_else(|| format!("{path}: the committee's file says no covenant id"))?;
        v.push((id, r.s));
    }
    Ok(v)
}

/// The committee line of a bilateral position `x` (4.1, review T33's Q10): for each committee its legs name, what stands
/// under it (the pots of `under`'s positions whose legs name it, `x`'s among them with `delta`, what a taker adds to it
/// in the taking: review T34-4; and the reserve-backed gross of the folder `--dir` in the legs' markets at 6.92 %,
/// valued at `prices`, one a leg) against half the least stake of a quorum (with weight equal to stake, the quorum's
/// weight: `quorum_of(total)`). `Err`: why the offer is not taken and not ranked, with no way to force it; `Ok`: what
/// was shown.
#[allow(clippy::too_many_arguments)]
pub(crate) fn committee_line(a: &Args, x: &Bilateral, under: &[Bilateral], prices: Option<&[i64]>, delta: i64, node: &mut N, net: Network) -> R<Result<Vec<String>, String>> {
    let given = committees_given(a, node, net)?;
    let mut ids: Vec<[u8; 32]> = vec![];
    for l in &x.legs {
        if !ids.contains(&l.committee) {
            ids.push(l.committee);
        }
    }
    let mut shown = vec![];
    for id in ids {
        let Some((_, c)) = given.iter().find(|(g, _)| *g == id) else {
            return Ok(Err(format!("the committee {} that a leg names is not given (--committee FILE, its object's file): the line between its stake and what stands under it is not checked, and no offer under it is taken or ranked", to_hex(&id))));
        };
        let mut pots: i128 = 0;
        let mut seen = vec![];
        for y in under.iter().chain(std::iter::once(x)) {
            if y.legs.iter().any(|l| l.committee == id) && !seen.contains(&y.hash()) {
                seen.push(y.hash());
                pots += y.pot() as i128;
            }
        }
        // (The taking lands with the taker's delta in the pot: review T34-4.)
        pots += delta.max(0) as i128;
        let markets: Vec<([u8; 32], i64)> = x.legs.iter().enumerate().filter(|(_, l)| l.committee == id).map(|(i, l)| (l.market, prices.and_then(|p| p.get(i).copied()).unwrap_or(l.price_max))).collect();
        match line_of(a, &id, c, pots, &markets, prices.is_some(), node, net)? {
            Ok(text) => shown.push(text),
            Err(why) => return Ok(Err(why)),
        }
    }
    Ok(Ok(shown))
}

/// The sentence of 4.1, said with every committee line.
const QUORUM_LIES: &str = "on a bilateral position a quorum that lies takes your margin wherever your counterparty is its accomplice, at any size; its stake is lost only after a charge is decided, thirteen hours at the least";

/// The line of one committee `c` (4.1): the fewest members that make a quorum and the least stake of one, its judge
/// block's aged stake held by keys that are not members (of the stakes `--judge-stake FILE` names: a free stake stands
/// at its owner's own address, and no list of them is kept), its measured answer time `C`, and what stands under it
/// (`pots` of the positions, of both forms, and the gross of the reserves of the 249 form in `--dir` in `markets` at
/// 6.92 %; review IR10-9) against half the least
/// stake of a quorum. `Err`: what stands under it passes the line.
#[allow(clippy::too_many_arguments)]
fn line_of(a: &Args, id: &[u8; 32], c: &kpf_protocol::committee::Committee, pots: i128, markets: &[([u8; 32], i64)], priced: bool, node: &mut N, net: Network) -> R<Result<String, String>> {
    let total = c.total();
    let least = c.p.quorum_of(total);
    let fewest = {
        let mut w: Vec<i64> = c.members.iter().filter(|m| m.taken()).map(|m| m.weight).collect();
        w.sort_by_key(|v| std::cmp::Reverse(*v));
        let mut sum = 0i64;
        w.iter().take_while(|v| {
            let before = sum;
            sum += **v;
            before < least
        }).count()
    };
    let gross = match a.get("dir") {
        Some(dir) => reserves_gross_in(dir, markets, node, net)?,
        None => 0,
    };
    let backed = gross * 692 / 10_000;
    let stands = pots + backed;
    let judge = &c.p.charge.judge;
    let judged = if a.has("judge-stake") {
        let now = if a.has("daa") || node.is_some() { Some(now(a, node)? as i64) } else { None };
        let mut sum = 0i64;
        for p in a.all("judge-stake") {
            let s = crate::ocmds::stake_at(p, node, net)?;
            let aged = now.is_some_and(|t| s.daa as i64 + judge.p.age <= t);
            if s.s.m.id == judge.id && aged && !c.members.iter().any(|m| m.taken() && m.key == s.s.owner) {
                sum += s.value as i64;
            }
        }
        format!("{} KAS of the stakes given (aged {} DAA, held by keys that are not members)", fmt_kas(sum as i128), judge.p.age)
    } else {
        "not read: give --judge-stake FILE, each a stake of that judge (a free stake stands at its owner's own address, and no list of them is kept)".into()
    };
    let (_, cm, measured) = loop_measure(a);
    let text = format!(
        "the committee {}: {} member(s) with {} KAS at stake; the fewest that make a quorum: {fewest}, with {} KAS at the least; its judge block {}: a charge decided by stakes aged {} DAA, {judged}; its answer time C {:.0} s{}; under it: {} KAS of the positions' pots and the reserves' line {} KAS (6.92 % of {} KAS of legs the reserves back{}){}. NOTE: {QUORUM_LIES}",
        &to_hex(id)[..16],
        c.members.iter().filter(|m| m.taken()).count(),
        fmt_kas(total as i128),
        fmt_kas(least as i128),
        &to_hex(&judge.id)[..16],
        judge.p.age,
        cm,
        if measured { " (measured by the loop of --dir)" } else { " (assumed: no answer of a price measured)" },
        fmt_kas(pots),
        fmt_kas(backed),
        fmt_kas(gross),
        if priced { "" } else { ", valued at the markets' limits" },
        if a.has("dir") { "" } else { "; no --dir: the folder of the registry is not counted" }
    );
    if stands * 2 > least as i128 {
        return Ok(Err(format!("{text}: what stands under it passes half the least stake of a quorum ({} KAS)", fmt_kas(least as i128 / 2))));
    }
    Ok(Ok(text))
}

/// The loop's latency (3.2) as the loop of the folder `--dir` measured it (`watch-state.json`): `D` (a statement's
/// landing to its dispute's), `C` (a dispute's to its citation's: 40 s where none is measured, 4.2) and whether `C`
/// was measured.
fn loop_measure(a: &Args) -> (Option<f64>, f64, bool) {
    let v = a.get("dir").and_then(|d| read_json(&Path::new(d).join("watch-state.json").display().to_string()).ok());
    let most = |k: &str| v.as_ref().and_then(|v| v.get(k)).and_then(Value::as_array).and_then(|l| l.iter().rev().take(20).filter_map(Value::as_f64).reduce(f64::max));
    let d = match (most("seen"), most("landed")) {
        (None, None) => None,
        (s, l) => Some(s.unwrap_or(0.0) + l.unwrap_or(0.0)),
    };
    match most("cited") {
        Some(c) => (d, c, true),
        None => (d, 40.0, false),
    }
}

/// The least dispute period the measured loop supports (4.2): 600 DAA, six max delays, and one and a half of the
/// larger of `D` and `C` (10 DAA a second).
pub(crate) fn period_least(late: i64, d: Option<f64>, c: f64) -> i64 {
    let by_loop = (1.5 * d.unwrap_or(0.0).max(c) * 10.0).ceil() as i64;
    kpf_protocol::thin::DISPUTE_MIN.max(6 * late).max(by_loop)
}

/// 4.2: a dispute period below what the measured loop supports, or a max delay below 50 DAA, refused unless
/// `--force`; the honest wait said.
fn period_held(a: &Args, late: i64, period: i64, what: &str) -> R<()> {
    let (d, c, measured) = loop_measure(a);
    let least = period_least(late, d, c);
    let life = 2 * (2 * period + late) + 1;
    let kept = (life + kpf_protocol::thin::GRID - 1) / kpf_protocol::thin::GRID * kpf_protocol::thin::GRID;
    println!("{what}: the dispute period {period} DAA, the max delay {late} DAA; the measured loop supports {least} DAA at the least (600; six max delays, {}; one and a half of the larger of D {} and C {:.0} s{}). The honest wait: a withdrawal lives about {} s (its max delay and its dispute period), then {kept} DAA (about {} s) before the side states again", 6 * late, d.map(|v| format!("{v:.0} s")).unwrap_or_else(|| "(not measured)".into()), c, if measured { "" } else { ", assumed" }, (late + period) / 10, kept / 10);
    if late < OFFER_MAX_DELAY_MIN && !a.has("force") {
        return Err(format!("REFUSED: the max delay is {late} DAA, below {OFFER_MAX_DELAY_MIN}: no statement lands in time (`KpfStmtVoid`), and additions respend the position every block. --force if you mean it"));
    }
    if period < least && !a.has("force") {
        return Err(format!("REFUSED: the dispute period of {period} DAA is below what the measured loop supports, {least} DAA: a lie stands before a dispute or a citation lands. --force if you mean it"));
    }
    Ok(())
}

/// The warnings of the legs step's reviews (4.3), numbered as there, of the terms `late` and `period` (DAA).
pub(crate) fn warnings_43(late: i64, period: i64, which: &[usize], next_end: Option<i64>) -> Vec<String> {
    let life = 2 * (2 * period + late) + 1;
    let kept = (life + kpf_protocol::thin::GRID - 1) / kpf_protocol::thin::GRID * kpf_protocol::thin::GRID;
    let all = [
        format!("after the counterparty's withdrawal your key alone merges that position only after the counterparty's cooldown ({life} DAA after its time); until then it may liquidate your hedge in another position (T32-2)"),
        "after your own withdrawal your key alone never merges that position again (T32-8): where you will hedge it later, close it and open anew instead of withdrawing".to_string(),
        format!("after your own statement you neither withdraw, liquidate nor hand over, by a note or by both, for {kept} DAA (about {} s; T32-6)", kept / 10),
        format!("anyone respends your position once in two max delays by a merge or a net ({} DAA) and every half max delay by an addition ({} DAA): a statement, a hand-over or a taking lands between, or the tool signs it again", 2 * late, late / 2),
        "after a set-off withdraw your surplus at once: until then a loser's false close stakes as little as 0.2 KAS against the whole pot (T32-5). A delegate cannot do it for you".to_string(),
        "a position of two markets asks both committees at one grid time: the weaker holds statements on every leg (L6)".to_string(),
        "a position whose count and chain disagree (T32-7) ends only by a close by both".to_string(),
        format!("your counterparty can end your offer once every {kept} DAA for about 0.02 KAS{}; with --reoffer your loop places it again (takable about 70 % of the time); offline, it stays ended", next_end.map(|t| format!(", next from DAA {t}")).unwrap_or_default()),
        format!("a side near its maintenance can be liquidated at a grid time up to a max delay ({late} DAA) before you take it: take it with --delta"),
    ];
    which.iter().filter_map(|n| all.get(n - 1).map(|w| format!("WARNING (4.3, {n}): {w}"))).collect()
}

/// What the newcomer of a hand-over of the 183 form is held to before it signs (decision 434, as 386 and 388 of the 249
/// form): the legs' committees and how the side stands at the market's price, `--mark` (or `--feed-log`), for `--price` is
/// what the leaver is paid. `--force` passes the price, not the committee.
fn newcomer_judged(a: &Args, x: &Bilateral, side: i64, node: &mut N, net: Network) -> R<()> {
    let j = crate::side_cmds::marked(a);
    let sets = maintenance_prices(&j, x)?;
    let under = match a.get("dir") {
        Some(d) => positions_in(d, node, net)?,
        None => vec![],
    };
    match committee_line(&j, x, &under, sets.first().map(|s| s.1.as_slice()), 0, node, net)? {
        Ok(said) => said.iter().for_each(|s| println!("{s}")),
        Err(why) => return Err(format!("REFUSED: {why}. No side under it is taken, and --force does not take it")),
    }
    if sets.is_empty() {
        if !a.has("force") {
            return Err("REFUSED: how the side stands is judged at the market's price before it is bought: give --mark KAS (--price is what the leaver is paid) or --feed-log FILE; or --force".into());
        }
        println!("WARNING: the side was judged at no price (--force)");
    }
    if x.has_fee() && node.is_none() && !a.has("force") {
        return Err("REFUSED: the position carries a holding fee, and what it owes is counted at the present: give --node URL, or --force. Nothing is sent".into());
    }
    let t = if node.is_some() { now(a, node)? as i64 } else { 0 };
    for (what, p) in &sets {
        if x.short_of_maintenance_at(side, 0, p, t).unwrap_or(true) {
            if !a.has("force") {
                return Err(format!("REFUSED: at {what} ({}) the side stands below its maintenance and the tolerance: the stayer may liquidate it at once. --force takes it", p.iter().map(|v| format!("{} KAS", fmt_kas(*v as i128))).collect::<Vec<_>>().join(", ")));
            }
            println!("WARNING: at {what} the side stands below its maintenance and the tolerance (--force)");
        }
    }
    if let Some((what, p)) = sets.first() {
        println!("the side's equity at {what}: {} KAS", fmt_kas(kpf_protocol::bilateral::due_at_t(x, side, p, t) as i128));
    }
    Ok(())
}

/// The prices of the legs of `x` to judge a side's maintenance by (4.3, review T33's Q8): `--price` (a price a market),
/// or with `--feed-log FILE` every reading of a time of the members' grid of the last max delay before the feed's
/// newest, and that newest (the feed's present), of a position whose legs are of one market. Each set one a leg.
pub(crate) fn maintenance_prices(a: &Args, x: &Bilateral) -> R<Vec<(String, Vec<i64>)>> {
    if a.has("price") {
        let p = price(a, "price")?;
        return Ok(vec![("the price given".into(), market_prices(a, x, p)?)]);
    }
    let Some(f) = a.get("feed-log") else { return Ok(vec![]) };
    if x.legs.iter().any(|l| l.market != x.legs[0].market) {
        return Err("the position's legs are of several markets and --feed-log is one market's: give --price once a market (the maintenance is judged at them)".into());
    }
    let text = std::fs::read_to_string(f).map_err(|m| format!("--feed-log {f}: {m}"))?;
    let ticks = crate::reserve_cmds::tick_readings(&text);
    let Some(&(newest, read_at, p)) = ticks.first() else { return Err(format!("--feed-log {f} has no reading that says a grid time (`tools/feed --tick`)")) };
    let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |x| x.as_millis() as i64);
    if now_ms - read_at > 8_000 && !a.has("force") {
        return Err(format!("REFUSED: the feed's newest reading ({newest}) was read {} s ago: the side's maintenance is judged at the feed's present. Run the feed, give --price KAS, or --force", (now_ms - read_at) / 1000));
    }
    let mut v = vec![(format!("the feed's present ({newest})"), vec![p; x.legs.len()])];
    for (tick, _, p) in ticks.iter().skip(1) {
        if tick.rem_euclid(crate::reserve_cmds::GRID_DAA) == 0 && *tick >= newest - x.t.late_daa {
            v.push((format!("the grid time {tick}"), vec![*p; x.legs.len()]));
        }
    }
    Ok(v)
}

/// What a newcomer is shown of an offered side before it signs (4.3).
fn show_offered(x: &Bilateral, o: &BilateralOffer, note_held: i64, net: Network) {
    let side = o.side;
    let other = 3 - side;
    let (m, om) = if side == SIDE_A { (x.a_margin, x.b_margin) } else { (x.b_margin, x.a_margin) };
    println!("an offered side: side {} ({}) of a bilateral position of {} leg(s){}", side_word(side), p2pk_address(&o.key, net), x.legs.len(), if x.marked() { " (MARKED: you inherit the leaver's consent; it is merged across markets with your other marked positions with the same counterparty)" } else { "" });
    for (i, l) in x.legs.iter().enumerate() {
        let way = if (l.dir == LONG) == (side == SIDE_A) { "long" } else { "short" };
        println!("  leg {}: you {way} {} at {} KAS (market {})", i + 1, crate::args::fmt_units(l.size as i128, l.scale as i128), fmt_kas(l.entry as i128), &to_hex(&l.market)[..16]);
    }
    println!("  the side's margin {} KAS (the note read {} KAS), the stayer's {} KAS; the counter margin asked of the side {} KAS (your withdrawal floor), of the stayer {} KAS", fmt_kas(m as i128), fmt_kas(o.base as i128), fmt_kas(om as i128), fmt_kas(x.counter_margin_of(side) as i128), fmt_kas(x.counter_margin_of(other) as i128));
    println!("  its births: {} (docs/DESIGN-LAYOUT-W3.md, \"As built, build BIRTH\")", kpf_protocol::bilateral::births_hex(&x.birth));
    let t = x.time_of(side).unwrap_or(0);
    println!("  the side's cooldown DAA {t}{}; the stayer's DAA {}", if t % 2 != 0 { " (ODD: its holder stated; your key alone never merges or nets this position: warning 2 is inherited)" } else { "" }, x.time_of(other).unwrap_or(0));
    println!("  the dispute period {} DAA, the max delay {} DAA, the bond rate {} basis points; the note holds {} KAS, of which the gift {} KAS is yours", x.dispute_period, x.t.late_daa, x.bond_bps, fmt_kas(note_held as i128), fmt_kas(o.gift as i128));
}

/// `offer place` of a bilateral position (2.2, 6.3): the funder (the side's key) offers its side of `--position` for
/// `--price` KAS, to anyone or to `--to KEY`, keeping `--gift` KAS of the note's coins for the taker, until `--expiry`
/// (one hour where none is said). The note is placed through an anchor of the position's registry and does not spend
/// the position.
pub fn offer_place_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["position", "price", "to", "gift", "expiry", "days", "offer-coins", "anchor", "registry", "registry-unchecked", "script", "dir", "small", "force", "committee", "judge-stake"])?;
    let mut node = connect(a)?;
    let path = a.need("position")?;
    if broken_at(path) {
        return Err("REFUSED: the position's count of legs is not its chain's (review T32-7): a statement nobody disputed lied of its legs, and only a close by both ends it. No offer of it is placed".into());
    }
    let (l, x) = position_at(a, &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    let side = side_held(&x, &fk, &keys).ok_or("REFUSED: neither key of the position is given (--funder, or --key): a side is offered by its own key")?;
    if x.t.late_daa < OFFER_MAX_DELAY_MIN && !a.has("force") {
        return Err(format!("REFUSED: the position's max delay is {} DAA, below {OFFER_MAX_DELAY_MIN}: no statement lands in time and additions respend it every block, and `offer take` refuses it. --force places the note all the same", x.t.late_daa));
    }
    if !a.has("daa") && node.is_none() {
        return Err("an offer's expiry and its side's cooldown are checked against the present: give --daa NOW, or --node URL".into());
    }
    let now = now(a, &mut node)? as i64;
    let t = x.time_of(side).unwrap_or(0);
    if now < t {
        return Err(format!("REFUSED: side {} is taken no earlier than its cooldown, DAA {t} ({} DAA from now, about {} s): offer it from then", side_word(side), t - now, (t - now) / 10 + 1));
    }
    let expiry = if a.has("expiry") {
        int_or(a, "expiry", 0)?
    } else if a.has("days") {
        now + int_or(a, "days", 0)? * 864_000
    } else {
        now + OFFER_EXPIRY_DEFAULT
    };
    if expiry <= now {
        return Err(format!("REFUSED: the expiry {expiry} is not after the present {now}"));
    }
    let to = if a.has("to") { crate::keys::party(a.need("to")?, net)? } else { [0; 32] };
    if kpf_protocol::exit::is_exit_to(&to) {
        return Err(crate::either_cmds::EXIT_TO_REFUSED.into());
    }
    let gift = if a.has("gift") { price(a, "gift")? } else { 0 };
    let o = x.offered(side, price(a, "price")?, gift, to, expiry).map_err(e)?;
    let value = if a.has("offer-coins") { price(a, "offer-coins")? } else { TOOL_MIN.max(o.least()) };
    if value < TOOL_MIN && !a.has("small") {
        return Err("REFUSED: the tool writes no note holding less than 5 KAS (docs 15.21: a note of 0.2 KAS is two fifths of a block's storage mass); --small writes it".into());
    }
    // (R10: a key that offers keeps no resting order, and merges and nets first. Of the folder --dir, where it is given.)
    if let Some(dir) = a.get("dir") {
        let objs = loaded_in(dir, &mut node, net)?;
        let resting = objs.iter().filter(|(_, l)| matches!(&l.obj, BilateralObj::Order(r) if r.owner == o.key)).count();
        if resting > 0 && !a.has("force") {
            return Err(format!("REFUSED: {dir} holds {resting} resting order(s) of this key: a fill of one makes a position the stayer may merge with this one alone, and ends this note. Cancel them first (`order cancel`), or --force"));
        }
        let lives: Vec<OLive<Bilateral>> = objs.iter().filter_map(|(_, l)| if let BilateralObj::Position(y) = &l.obj { Some(OLive { daa: l.f.daa.unwrap_or(0), ..live(l, y.clone()) }) } else { None }).collect();
        if !tb::merges_of(&lives, &o.key).is_empty() && !a.has("force") {
            return Err(format!("REFUSED: {dir} holds positions of this key that merge now: merge and net first (`executor run --dir {dir} --jobs merge,net`), so that the side offered is all you hold with that counterparty; or --force"));
        }
    }
    let anchor = anchor_bilateral_of(a, &l.lib, &mut node, net)?;
    if anchor.id != Some(l.f.covenant_id) {
        return Err("REFUSED: the anchor is not of the position's registry: the note would stand under another id, and no taking reads it".into());
    }
    // (Review T34-2: a note of this side that stands in --dir is cancelled first, the placement chained on what the
    // cancel leaves: a re-strike sets a note aside and a later withdrawal at the entries brings it back, at its price.)
    let mut copies = Copies::default();
    let fu = match a.get("dir") {
        Some(dir) => cancel_standing(a, net, &mut node, &l, &x, side, dir, &keys, fu, &mut copies)?,
        None => {
            println!("NOTE: no --dir: a note of this side placed before is not looked for. It stands (or stands aside, to be taken again at its price where the position comes back to the root it was of) until `offer cancel` or a refund ends it");
            fu
        }
    };
    let script = copies.copy(a, &l.lib, "KpfOfferPlaceOne", &mut node, net)?;
    let b = tb::bilateral_offer_place(&l.lib, &anchor, &script, &o, value as u64, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let other = 3 - side;
    println!("offered: side {} of the position for {} KAS, to {}; the taker keeps {} KAS of the note's {} KAS", side_word(side), fmt_kas(o.price as i128), if o.anyone() { "anyone".to_string() } else { p2pk_address(&o.to, net) }, fmt_kas(gift as i128), fmt_kas(value as i128));
    println!("at the taking you are paid the price, the margin added to your side after this offer, and the note's coins less the gift: {} KAS now, at the least", fmt_kas((o.price as i128) + value as i128 - gift as i128));
    println!("expiry: DAA {expiry} (soft): from then anyone refunds the note, and until somebody does it is taken. `offer cancel` ends it now");
    println!("the note outlives additions to either side and the other side's statements. Your own statement, a merge, a net, a hand-over or a taking ends it. A withdrawal applied at a price off an entry SETS IT ASIDE, it does not end it: a later withdrawal at every entry's price brings the position back to the root the note is of, and the note is taken again at its price (review T34-2). A note set aside ends by `offer cancel` or a refund alone; placing another with --dir cancels it first");
    println!("WARNING: your counterparty can end this offer once every 2,700 DAA for about 0.02 KAS (an addition and a withdrawal of its own), next from DAA {}: place it again when it does; while your tool is offline it stays ended", x.time_of(other).unwrap_or(0).max(now));
    if t % 2 != 0 {
        println!("WARNING: your side's cooldown is odd (you stated on this position): its taker's key alone never merges or nets it, and it is shown so");
    }
    for w in warnings_43(x.t.late_daa, x.dispute_period, &[1, 2, 3, 4, 5], None) {
        println!("{w}");
    }
    if a.has("committee") {
        match committee_line(a, &x, &[], None, 0, &mut node, net)? {
            Ok(shown) => shown.iter().for_each(|s| println!("{s}")),
            Err(why) => println!("WARNING: {why}: `offer take` refuses it, and `book` does not rank it"),
        }
    }
    let sg = b.sign(&keys).map_err(e)?;
    sent(a, "offer place", &sg, net, &mut node, &l.lib, &[Made2::Obj(0, BilateralObj::Offer(o), None), Made2::Script(1, "KpfOfferPlaceBilateral"), Made2::Obj(2, BilateralObj::Anchor, None)])
}

/// Review T34-2: the notes of `side` of `x`, of the key that holds it, that stand in the folder `dir` (of `x` as it
/// stands, or of no position the folder holds: set aside by a re-strike, or of a position gone) are cancelled, one
/// transaction each, each chained on what the one before left: the funder's coins it paid back and the copy of
/// `KpfOfferPlaceBilateral` it wrote. Returns the coins and the copy the next transaction goes on with. A cancel the
/// script refuses (the note's key is not given) is said and left.
#[allow(clippy::too_many_arguments)]
pub(crate) fn cancel_standing(a: &Args, net: Network, node: &mut N, l: &Loaded, x: &Bilateral, side: i64, dir: &str, keys: &kpf_protocol::tx::KeySet, fu: Vec<KeyUtxo>, copies: &mut Copies) -> R<Vec<KeyUtxo>> {
    let objs = loaded_in(dir, node, net)?;
    let key = x.key_of(side).ok_or("a side is a or b")?;
    let positions: Vec<&Bilateral> = objs.iter().filter_map(|(_, o)| if let BilateralObj::Position(y) = &o.obj { Some(y) } else { None }).collect();
    let standing: Vec<(&String, &Loaded, BilateralOffer)> = objs
        .iter()
        .filter_map(|(p, o)| if let BilateralObj::Offer(n) = &o.obj { Some((p, o, *n)) } else { None })
        // (A ticket of the exit is spent by `position exit` and the loop's job exits, not here.)
        .filter(|(_, _, n)| crate::exit_cmds::note_of(n).is_none())
        .filter(|(_, o, n)| n.key == key && n.side == side && o.lib == l.lib && o.f.covenant_id == l.f.covenant_id && (n.of_position(x) || !positions.iter().any(|y| n.of_position(y))))
        .collect();
    let fk = fu.first().map(|c| c.key).ok_or("no coin of the funder")?;
    let mut fu = fu;
    for (path, o, n) in standing {
        if !keys.has(&n.key) {
            println!("a note of this side stands ({path}), and its key is not given: it is not cancelled");
            continue;
        }
        println!("a note of this side stands ({path}, for {} KAS{}): it is cancelled before another is placed (review T34-2)", fmt_kas(n.price as i128), if n.of_position(x) { "" } else { ", set aside: of no position of the folder" });
        let script = copies.copy(a, &l.lib, "KpfOfferCancelNote", node, net)?;
        let b = tb::bilateral_offer_cancel(&l.lib, &live(o, n), &script, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
        let sg = b.sign(keys).map_err(e)?;
        sent(a, "offer cancel", &sg, net, node, &l.lib, &[Made2::Script(1, "KpfOfferPlaceBilateral")])?;
        let id = sg.tx.id();
        let spk = kpf_protocol::tx::p2pk_spk(&fk);
        fu = sg.tx.outputs.iter().enumerate().filter(|(_, o)| o.script_public_key == spk && o.covenant.is_none()).map(|(i, o)| KeyUtxo { outpoint: TransactionOutpoint { transaction_id: id, index: i as u32 }, amount: o.value, daa: 0, key: fk }).collect();
        copies.sent(&sg.tx);
        if fu.is_empty() {
            return Err("the cancel left the funder no coin to place the note with: place it again".into());
        }
    }
    Ok(fu)
}

/// `offer take` of a bilateral position (2.3, 4.3, 6.3): the funder, the newcomer, takes the side `--offer` offers of
/// `--position`, adding `--delta` KAS to its margin, and pays the leaver; it signs alone. Refused, with no way to force
/// it: a broken position, a note not of the position, a max delay below 50 DAA, a committee below the line (or not
/// given). Refused unless `--force`: a side that with its delta stands below its maintenance and the tolerance at the
/// price given, or at any grid time of the feed's last max delay and its present.
pub fn offer_take_cmd(a: &Args) -> R<()> {
    let net = opts(a, &["offer", "position", "delta", "committee", "dir", "price", "script", "force", "judge-stake", "lib", "lib-unchecked", "registry", "registry-unchecked"])?;
    let mut node = connect(a)?;
    let path = a.need("position")?;
    if broken_at(path) {
        return Err("REFUSED: the position's count of legs is not its chain's (review T32-7): a statement nobody disputed lied of its legs; every statement on it is answered wrong and only a close by both ends it. No offer of it is taken, and --force does not take it".into());
    }
    let (ol, o) = offer_at(a.need("offer")?, &mut node, net)?;
    let (l, x) = position_at(a, &mut node, net)?;
    if ol.lib != l.lib || ol.f.covenant_id != l.f.covenant_id {
        return Err("REFUSED: the note does not stand under the position's id in its library: no taking reads it".into());
    }
    if !o.of_position(&x) {
        return Err("REFUSED: the note is not of this position: its hash leaves out the two margins, the position cooldown and the other side's cooldown, and nothing else (the position changed since it was offered: a statement of the leaver's, a withdrawal applied at a price off an entry, a merge, a net or a hand-over)".into());
    }
    crate::partial::origin_checked(a, &l.lib, l.f.covenant_id)?;
    if x.t.late_daa < OFFER_MAX_DELAY_MIN {
        return Err(format!("REFUSED: the position's max delay is {} DAA, below {OFFER_MAX_DELAY_MIN}: no statement lands in time, and additions respend the position every block. No such side is taken, and --force does not take it", x.t.late_daa));
    }
    let delta = if a.has("delta") { price(a, "delta")? } else { 0 };
    let sets = maintenance_prices(a, &x)?;
    let under: Vec<Bilateral> = match a.get("dir") {
        Some(dir) => positions_in(dir, &mut node, net)?,
        None => vec![],
    };
    match committee_line(a, &x, &under, sets.first().map(|s| s.1.as_slice()), delta, &mut node, net)? {
        Ok(shown) => shown.iter().for_each(|s| println!("{s}")),
        Err(why) => return Err(format!("REFUSED: {why}. No offer under it is taken, and --force does not take it")),
    }
    if sets.is_empty() && !a.has("force") {
        return Err("REFUSED: the side's maintenance is judged at the price before it is taken (the stayer may liquidate it at a grid time up to a max delay before): give --feed-log FILE or --price KAS, or --force".into());
    }
    // (Review T38a-4: of a position with a holding fee what is owed is counted at the present, so it is known.)
    if x.has_fee() && !a.has("daa") && node.is_none() {
        return Err("REFUSED: the position carries a holding fee, and what it owes is counted at the present: give --daa N or --node URL. Nothing is sent".into());
    }
    let now_t = if a.has("daa") || node.is_some() { now(a, &mut node)? as i64 } else { 0 };
    for (i, l) in x.legs.iter().enumerate() {
        if let Some(f) = x.fee_of(i) {
            let taker_pays = (o.side == SIDE_A) == f.a_pays(l);
            println!("you take over a holding fee of leg {}: you {} {} sompi a unit a day ({} KAS a day); {} KAS owed to DAA {now_t} is yours{} (docs/DESIGN-SWITCHES.md, B.7 row 8)", i + 1, if taker_pays { "pay" } else { "are paid" }, f.fee.abs(), fmt_kas(f.day(l) as i128), fmt_kas(f.paid_to(l, now_t).0 as i128), if taker_pays { " to pay" } else { " to be paid" });
        }
    }
    for (what, p) in &sets {
        if x.short_of_maintenance_at(o.side, delta, p, now_t).unwrap_or(true) {
            if !a.has("force") {
                return Err(format!("REFUSED: at {what} ({}) the side with your {} KAS stands below its maintenance and the tolerance: the stayer may liquidate it at a grid time up to a max delay before the taking. Take it with more --delta, or --force", p.iter().map(|v| format!("{} KAS", fmt_kas(*v as i128))).collect::<Vec<_>>().join(", "), fmt_kas(delta as i128)));
            }
            println!("WARNING: at {what} the side with your delta stands below its maintenance and the tolerance (--force)");
        }
    }
    let landed = l.f.known_daa()?;
    let script = script_in(a, &l.lib, "KpfOfferTakeBilateral", &mut node, net)?;
    let (fk, keys, fu) = funding(a, net, &mut node)?;
    show_offered(&x, &o, ol.f.amount as i64, net);
    if let Some((what, p)) = sets.first() {
        let equity = kpf_protocol::bilateral::due_at_t(&x, o.side, p, now_t);
        println!("  its equity at {what}{}: {} KAS, against the price asked {} KAS (and the margin added since the offer, repaid coin for coin)", if x.has_fee() { format!(" with the holding fee owed to DAA {now_t}") } else { String::new() }, fmt_kas(equity as i128), fmt_kas(o.price as i128));
    }
    println!("your watch starts before you sign: a false close right after the taking takes your margin unless it is disputed within the dispute period ({} DAA)", x.dispute_period);
    period_held(a, x.t.late_daa, x.dispute_period, "the position's terms")?;
    for w in warnings_43(x.t.late_daa, x.dispute_period, &[1, 2, 3, 4, 5, 6, 7, 9], None) {
        println!("{w}");
    }
    crate::entrance::watch_told(x.bond_bps, x.t.g_bps, x.t.late_daa, x.dispute_period, true).iter().for_each(|s| println!("{s}"));
    if let Some(w) = crate::entrance::epoch_told(x.t.late_daa, x.dispute_period, None) {
        println!("{w}");
    }
    let pos = OLive { daa: landed, ..live(&l, x.clone()) };
    let (b, next) = tb::bilateral_offer_take(&l.lib, &pos, &live(&ol, o), &script, fk, delta, Payer { funds: &fu, change_to: fk, rate: rate(a)? }).map_err(e)?;
    let paid = kpf_protocol::bilateral::offer_paid_least(&x, &o, ol.f.amount as i64).unwrap_or(0);
    let m = if o.side == SIDE_A { x.a_margin } else { x.b_margin };
    println!("taken: side {} is yours ({}), its margin {} KAS (you add {} KAS); its cooldown DAA {}", side_word(o.side), p2pk_address(&fk, net), fmt_kas((m + delta) as i128), fmt_kas(delta as i128), next.time_of(o.side).unwrap_or(0));
    println!("the leaver is paid {} KAS: the price {} KAS, the margin added since the offer {} KAS, the note's {} KAS less the gift {} KAS (the gift is in your change)", fmt_kas(paid as i128), fmt_kas(o.price as i128), fmt_kas((m - o.base) as i128), fmt_kas(ol.f.amount as i128), fmt_kas(o.gift as i128));
    let sg = b.sign(&keys).map_err(e)?;
    sent(a, "offer take", &sg, net, &mut node, &l.lib, &[Made2::Obj(0, BilateralObj::Position(next), None), Made2::Script(1, "KpfOfferTakeBilateral")])
}

/// `offer cancel` (its leaver, `by_leaver`) and `offer refund` (anyone, after its expiry) of the note `--offer`. A refund
/// shows an input that landed at or after the expiry: where the funder has none, with `--submit` and a node it sends
/// itself one first (`fresh_coin_at`).
pub fn offer_end_cmd(a: &Args, by_leaver: bool) -> R<()> {
    let net = opts(a, &["offer", "script"])?;
    let mut node = connect(a)?;
    let (l, o) = offer_at(a.need("offer")?, &mut node, net)?;
    let step = |node: &mut N| -> R<()> {
        let (fk, keys, fu) = funding(a, net, node)?;
        let p = Payer { funds: &fu, change_to: fk, rate: rate(a)? };
        let b = if by_leaver {
            if !keys.has(&o.key) {
                return Err(format!("REFUSED: a note is cancelled by its leaver's key ({}), which is not given (--funder, or --key)", p2pk_address(&o.key, net)));
            }
            let script = script_in(a, &l.lib, "KpfOfferCancelNote", node, net)?;
            let b = tb::bilateral_offer_cancel(&l.lib, &live(&l, o), &script, p).map_err(e)?;
            println!("all it holds, {} KAS, back to its leaver {}: nobody takes the side by it", fmt_kas(l.f.amount as i128), p2pk_address(&o.key, net));
            b
        } else {
            let script = script_in(a, &l.lib, "KpfOfferRefundNote", node, net)?;
            let (b, to_key, k) = tb::bilateral_offer_refund(&l.lib, &live(&l, o), &script, p).map_err(e)?;
            println!("its leaver is paid {} KAS; the sender keeps {} KAS", fmt_kas(to_key as i128), fmt_kas(k as i128));
            b
        };
        let sg = b.sign(&keys).map_err(e)?;
        sent(a, if by_leaver { "offer cancel" } else { "offer refund" }, &sg, net, node, &l.lib, &[Made2::Script(1, "KpfOfferPlaceBilateral")])
    };
    match step(&mut node) {
        Err(x) if !by_leaver && x.contains(LATE_COIN) && a.has("submit") && node.is_some() => {
            println!("the note's expiry asks a coin that landed at or after it, and the funder has none: it sends itself one");
            fresh_coin_at(a, o.expiry)?;
            step(&mut node)
        }
        r => r,
    }
}

/// The bilateral lines of the one book (`entrance::book_cmd`; 6.3): the offered sides and the orders of the market
/// `--market` in the files of the folder `--dir`, each expiry marked "soft". An offered side of one leg is listed at its
/// effective entry, `e + (price - gift - base) / units` a whole unit where it is long (review T33's Q11; mirrored for a
/// short): an offered long is an ask and an offered short a bid. A long order is a bid at its limit and a short one an
/// ask. Not ranked, with no way to force it, and listed beside the book with why: an offered side whose max delay is
/// below 50 DAA, of a committee below the line or not given (`--committee FILE`), of no position in the folder, or of
/// several legs (its equity against its price, at `--price`). Every line is isolated; an order with a fee number and
/// an offered side of a fee position say the fee as its taker pays it (one book a market: docs/DESIGN-ONE-BOOK.md).
pub(crate) fn book_rows(a: &Args, rows: &mut Vec<crate::entrance::BookRow>, aside: &mut Vec<String>) -> R<()> {
    let net = match Network::parse(a.get("network").unwrap_or("testnet-10")) {
        Ok(n) => n,
        Err(_) if a.has("node") => return Err("REFUSED: bilateral positions are read on testnet-10 alone (docs/DESIGN-BILATERAL-STEP1.md 11)".into()),
        Err(x) => return Err(x.to_string()),
    };
    let mut node = connect(a)?;
    let (_, market, _, _, _) = crate::ccmds::market_parts(a.need("market")?)?;
    let dir = a.need("dir")?;
    let objs = loaded_in(dir, &mut node, net)?;
    let positions: Vec<(&Loaded, &Bilateral)> = objs.iter().filter_map(|(_, l)| if let BilateralObj::Position(x) = &l.obj { Some((l, x)) } else { None }).collect();
    let under: Vec<Bilateral> = positions.iter().map(|(_, x)| (*x).clone()).collect();
    let given = if a.has("price") { Some(price(a, "price")?) } else { None };
    // (The terms an order read from the chain is held to: the market's, at the dispute periods and bond rates known.)
    let tried = terms_tried(&[a.need("market")?], &pairs_in(&objs, Path::new(dir)))?;
    let mut row = |ask: bool, unit: i128, units: i64, fee: Option<String>, what: String, landed: Option<u64>, number: Option<i64>, taker_fee: Option<i64>| rows.push(crate::entrance::BookRow { ask, unit, units, reserve: None, fee, what, landed, number, taker_fee, passed: None });
    for (path, l) in &objs {
        match &l.obj {
            // (A ticket of the exit, docs/DESIGN-EXIT-ONE.md: no side offered, nobody takes it.)
            BilateralObj::Offer(o) if crate::exit_cmds::note_of(o).is_some() => continue,
            BilateralObj::Offer(o) => {
                let Some((_, x)) = positions.iter().find(|(pl, x)| o.of_position(x) && pl.f.covenant_id == l.f.covenant_id && pl.lib == l.lib) else {
                    aside.push(format!("an offered side for {} KAS: of no position in the folder (taken, ended, or the position changed)", fmt_kas(o.price as i128)));
                    continue;
                };
                if !x.legs.iter().any(|g| g.market == market) {
                    continue;
                }
                if x.t.late_daa < OFFER_MAX_DELAY_MIN {
                    aside.push(format!("an offered side for {} KAS: not listed, its max delay is {} DAA, below {OFFER_MAX_DELAY_MIN}", fmt_kas(o.price as i128), x.t.late_daa));
                    continue;
                }
                let (d, c, _) = loop_measure(a);
                if x.dispute_period < period_least(x.t.late_daa, d, c) {
                    aside.push(format!("an offered side for {} KAS: not ranked, its dispute period of {} DAA is below what the measured loop supports ({} DAA: 4.2)", fmt_kas(o.price as i128), x.dispute_period, period_least(x.t.late_daa, d, c)));
                    continue;
                }
                let prices = given.map(|p| vec![p; x.legs.len()]);
                if let Err(why) = committee_line(a, x, &under, prices.as_deref(), 0, &mut node, net)? {
                    aside.push(format!("an offered side for {} KAS: NOT RANKED: {why}", fmt_kas(o.price as i128)));
                    continue;
                }
                let soft = if o.expiry > 0 { format!("expiry DAA {} (soft)", o.expiry) } else { "no expiry (soft: 90 days unchanged)".to_string() };
                let to = if o.anyone() { String::new() } else { format!(", to {} alone", p2pk_address(&o.to, net)) };
                // (Of a side with a holding fee, the effective entry counts what is owed to --daa where it is given.)
                let at_t = match a.get("now").or_else(|| a.get("daa")) {
                    Some(d) => Some(d.parse::<i64>().map_err(|_| "--now is the chain's DAA score".to_string())?),
                    None => None,
                };
                match (o.effective_entry_at(x, at_t.unwrap_or(0)), o.side_long(x)) {
                    (Some(e), Some(long)) => {
                        let g = &x.legs[0];
                        let m = if o.side == SIDE_A { x.a_margin } else { x.b_margin };
                        let owed = match at_t {
                            Some(t) => format!(", with what is owed to DAA {t}"),
                            None => ", not counting what is owed since its clock (give --daa)".into(),
                        };
                        let side_fee = x.fee_of(0).map(|f| (if (f.fee > 0) == long { 1 } else { -1 }) * (f.fee.unsigned_abs() as i128 * 1_000_000 / g.entry.max(1) as i128) as i64);
                        let fee = side_fee.map(|h| format!("{}{owed}", crate::entrance::fee_words(h)));
                        row(long, e as i128, g.size, fee, format!("an offered side ({} at {} KAS): take it for {} KAS, the gift {} KAS, its margin {} KAS{}; {soft}{to}", if long { "long" } else { "short" }, fmt_kas(g.entry as i128), fmt_kas(o.price as i128), fmt_kas(o.gift as i128), fmt_kas(m as i128), if m > o.base { format!(" ({} KAS added since the offer, repaid to the leaver)", fmt_kas((m - o.base) as i128)) } else { String::new() }), l.f.daa, None, side_fee);
                    }
                    _ => {
                        let equity = given.map(|p| format!("its equity at {} KAS: {} KAS", fmt_kas(p as i128), fmt_kas(kpf_protocol::bilateral::due_at(x, o.side, &vec![p; x.legs.len()]) as i128))).unwrap_or_else(|| "its equity: give --price KAS".into());
                        aside.push(format!("an offered side of {} legs for {} KAS (the gift {} KAS): {equity}; {soft}{to}", x.legs.len(), fmt_kas(o.price as i128), fmt_kas(o.gift as i128)));
                    }
                }
            }
            BilateralObj::Order(r) => {
                let Some(t) = order_terms(l, path, &tried) else {
                    aside.push(unknown_terms_said(r));
                    continue;
                };
                if t.terms.market != market {
                    continue;
                }
                let soft = if r.expiry > 0 { format!("expiry DAA {} (soft)", r.expiry) } else { "no expiry (soft: 90 days unchanged)".to_string() };
                let long = r.side_way() == LONG;
                let asked = if r.counter_margin > 0 { format!("{} basis points", r.counter_margin) } else { "the maintenance".into() };
                // (Its fee as its taker pays it: its number turned. docs/DESIGN-ONE-BOOK.md, 6.)
                let fee = (r.fee != 0).then(|| crate::entrance::fee_words(taker_pays(r.fee)));
                row(!long, r.price as i128, r.left, fee, format!("an order of a side in the position, {}: margin {} KAS for what is left; counter margin asked {asked}; dispute period {} DAA; its fee number {} bp a day (resting, the fee it asks; crossing, the most it pays); {}{soft}", if long { "long" } else { "short" }, fmt_kas(r.margin as i128), t.terms.dispute_period, crate::entrance::bp2(r.fee), if r.takes_behind() { "it may face a side behind; " } else { "it faces a side in the position alone; " }), l.f.daa, Some(r.fee), Some(taker_pays(r.fee)));
            }
            _ => {}
        }
    }
    Ok(())
}

/// `show` of a bilateral object's file (docs/DESIGN-SWITCHES.md, A.4): of a position its legs, both margins and
/// counter margins, both side cooldowns and their parity and its birth; of an order, an offered side, an
/// anchor and a statement what it says; of a statement with `--prices P[,P...]` (one a leg), its first wrong point.
pub fn show_cmd(a: &Args) -> R<()> {
    a.only(&["object", "node", "network", "prices", "daa", "position"])?;
    let net = Network::parse(a.get("network").unwrap_or("testnet-10")).map_err(|x| x.to_string())?;
    let mut node = connect(a)?;
    let path = a.need("object")?;
    let l = load(path, &mut node, net)?;
    let at_now = if a.has("daa") || node.is_some() { Some(now(a, &mut node)? as i64) } else { None };
    let with_fee = matches!(&l.obj, BilateralObj::Position(x) | BilateralObj::Statement { on: x, .. } | BilateralObj::Pointed { on: x, .. } if x.has_fee());
    println!("{}: state hash {} (a bilateral object: both sides isolated, no reserve, {})", l.obj.kind(), to_hex(&l.obj.hash()), if with_fee { "a holding fee" } else { "no fee" });
    // (Decision 185: the committee's answers of statements of no price read at the node, of the first leg's committee.)
    let first = match &l.obj {
        BilateralObj::Position(x) | BilateralObj::Statement { on: x, .. } | BilateralObj::Pointed { on: x, .. } => x.legs.first().copied(),
        _ => None,
    };
    let answered = first.and_then(|g| crate::nprice_cmds::answers_read(a, &mut node, net, Some(&l.lib), &g.committee, &g.market));
    let position = |x: &Bilateral| {
        println!("  A {} margin {} KAS; the counter margin A keeps (asked by B) {} KAS", p2pk_address(&x.a_key, net), fmt_kas(x.a_margin as i128), fmt_kas(x.counter_margin_of(SIDE_A) as i128));
        println!("  B {} margin {} KAS; the counter margin B keeps (asked by A) {} KAS", p2pk_address(&x.b_key, net), fmt_kas(x.b_margin as i128), fmt_kas(x.counter_margin_of(SIDE_B) as i128));
        for (i, g) in x.legs.iter().enumerate() {
            println!("  leg {}: A is {} {} unit(s) of market {} from {} KAS; {}", i + 1, if g.dir == LONG { "long" } else { "short" }, crate::args::fmt_units(g.size as i128, g.scale as i128), &to_hex(&g.market)[..8], fmt_kas(g.entry as i128), if x.fee_of(i).is_some() { "a holding fee (below)" } else { "no fee" });
        }
        for line in fee_lines(x, at_now) {
            println!("{line}");
        }
        println!("  {}", crate::nprice_cmds::order_words(x.t.quiet_daa, answered.as_ref()));
        if x.flagged() {
            println!("  the count carries the flag of a holding fee: {}", crate::entrance::FEE_NO_NET);
        }
        for side in [SIDE_A, SIDE_B] {
            let t = x.time_of(side).unwrap_or(0);
            println!("  side {}'s cooldown DAA {t}{}", side_word(side), if t % 2 != 0 { " (odd: it stated; its key alone never merges or nets this position)" } else { " (even)" });
        }
        // (Review IR12-1, point 3: a side's time past what a statement of the present writes is a lock.)
        for (_, l) in crate::exit_cmds::locks_of(x, at_now) {
            println!("  {l}");
        }
        if at_now.is_none() {
            println!("  (a side's time is read as a lock against the present: give --daa NOW or --node URL)");
        }
        println!("  its births: {} (each of its side's order at the match, or of the position a merge took it from: a side's ticket fits one position; docs/DESIGN-LAYOUT-W3.md, \"As built, build BIRTH\")", kpf_protocol::bilateral::births_hex(&x.birth));
        println!("  {}; the dispute period {} DAA, the max delay {} DAA, the bond rate {} basis points; the pot {} KAS", if x.marked() { "MARKED (merged across markets)" } else { "of its market alone" }, x.dispute_period, x.t.late_daa, x.bond_bps, fmt_kas(x.pot() as i128));
    };
    match &l.obj {
        BilateralObj::Position(x) => position(x),
        BilateralObj::NoPrice(o) => {
            let asked = i64::from_le_bytes(o.said[16..24].try_into().expect("8 bytes"));
            println!("  side {}'s statement of no price at t0 {}, naming leg {}{}; Q {} DAA: applied from its landing and Q; the bond {} KAS (docs/DESIGN-SILENCE.md)", side_word(i64::from_le_bytes(o.said[..8].try_into().expect("8 bytes"))), o.st.t0, i64::from_le_bytes(o.said[8..16].try_into().expect("8 bytes")), if asked > 0 { format!(", no day note of D {asked}") } else { String::new() }, o.st.dispute_period, fmt_kas(o.st.bond as i128));
        }
        BilateralObj::Order(o) => {
            let t = l.v.get("template").and_then(Value::as_str).and_then(|h| from_hex(h).ok()).and_then(|b| Book::read(&b).ok());
            let scale = t.map_or(1, |t| t.terms.scale);
            println!("  {} {} unit(s) left at {} KAS a unit {}, by {}{}", if o.side_way() == LONG { "long" } else { "short" }, crate::args::fmt_units(o.left as i128, scale as i128), fmt_kas(o.price as i128), if o.side_way() == LONG { "at the most" } else { "at the least" }, p2pk_address(&o.owner, net), if o.marked() { "; MARKED" } else { "" });
            println!("  margin {} KAS and tip {} KAS for what is left; counter margin asked {} basis points (0: the maintenance); margin cap {}; least fill {} unit(s); {}", fmt_kas(o.margin as i128), fmt_kas(o.tip as i128), o.counter_margin, o.margin_cap, crate::args::fmt_units(o.least_fill() as i128, scale as i128), if o.expiry > 0 { format!("expiry DAA {} (soft)", o.expiry) } else { "no expiry".into() });
            if let Some(t) = t {
                println!("  its terms: market {}, the dispute period {} DAA, the max delay {} DAA, the bond rate {} basis points (the market's one book)", &to_hex(&t.terms.market)[..8], t.terms.dispute_period, t.terms.t.late_daa, t.terms.bond_bps);
            }
            println!("  its fee number: {} (resting, the fee it asks and the fee written; crossing, the most it pays: docs/DESIGN-ONE-BOOK.md); {}", crate::entrance::fee_words(o.fee), if o.takes_behind() { "it may face a side behind a reserve" } else { "it faces a side in the position alone" });
        }
        BilateralObj::Offer(o) if crate::exit_cmds::note_of(o).is_some() => crate::exit_cmds::show_ticket(a, o, l.f.amount as i64, net)?,
        BilateralObj::Offer(o) => println!("  side {} ({}) offered for {} KAS, the gift {} KAS, its margin read {} KAS, to {}; {}", side_word(o.side), p2pk_address(&o.key, net), fmt_kas(o.price as i128), fmt_kas(o.gift as i128), fmt_kas(o.base as i128), if o.anyone() { "anyone".to_string() } else { p2pk_address(&o.to, net) }, if o.expiry > 0 { format!("expiry DAA {} (soft)", o.expiry) } else { "no expiry".into() }),
        BilateralObj::Anchor => println!("  an anchor of a bilateral registry: orders and offered sides enter through it"),
        BilateralObj::Either(o) => println!("  an object of a reserve on either side ({}): `show --object` of its file says it", o.word()),
        BilateralObj::Frozen { of, back, f } => {
            let st = of.stated().ok_or("a frozen statement holds no statement")?;
            println!("  a statement that stands again, FROZEN (docs/DESIGN-STAKE-CAP.md 5.2): F {} KAS, back to {} at a void; {} of DAA {} by {}; a record of a refuted price of its leg's committee and market whose window holds its time voids it (`statement void-struck`), else anyone thaws it {} DAA after the freeze (`statement thaw`)", fmt_kas(*f as i128), p2pk_address(back, net), kind_word(st.kind), st.t0, p2pk_address(&st.stater_key, net), kpf_protocol::hold::W_MAX);
            if let Some(d) = l.f.daa {
                println!("  frozen at DAA {d}: it thaws from DAA {}", d as i64 + kpf_protocol::hold::W_MAX);
            }
        }
        BilateralObj::Statement { .. } | BilateralObj::Pointed { .. } => {
            let (_, on, st, said, q) = stated_at(path, &mut node, net)?;
            let tk = PosWithdraw::read(&said).ok_or("the statement's words are not a withdrawal's or an end's")?;
            show_stated(&on, &st, &tk, if q.is_none() { l.f.daa } else { None });
            if let Some(q) = q {
                println!("  DISPUTED at the point {} by {}", q.point, p2pk_address(&q.disputer, net));
            }
            println!("  on the position as it binds it:");
            position(&on);
            if a.has("prices") {
                let c = a.need("prices")?.split(',').map(|s| crate::args::kas(s.trim())).collect::<R<Vec<i64>>>()?;
                if c.len() != on.legs.len() {
                    return Err(format!("--prices gives {} prices and the position has {} legs: one each, separated by commas", c.len(), on.legs.len()));
                }
                match on.wrong_point_at(st.kind, &tk, &st.stater_key, &st.outs, st.held, &c, st.t0) {
                    None => println!("at these prices the statement is the rule's"),
                    Some(p) => println!("at these prices the statement is WRONG at the point {p} (0 its end, 2i - 1 the row i, 2i the price of the row i): `kpf statement dispute --statement FILE --point {p}`"),
                }
            }
        }
    }
    println!("holds {} KAS, of library {}", fmt_kas(l.f.amount as i128), to_hex(&l.lib));
    Ok(())
}
