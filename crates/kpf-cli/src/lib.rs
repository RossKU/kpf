//! The `kpf` command line (testnet-10 research prototype). See `docs/TESTNET.md`; the words: `docs/GLOSSARY.md`.
//!
//! A command is `kpf <object> <verb> [--flag value]...` (as KOB's `kob order place`); a few stand alone (`buy`,
//! `sell`, `book`, `show`, `shell`, `help`). One verb serves every kind of position: the kind is read from the file. The
//! 171-byte family answers one REFUSED line (`entrance::legacy_171`).
//! The earlier families answer under `kpf legacy <their command>`. No old name of a command is kept.

pub mod args;
pub mod ccmds;
pub mod cmds;
pub mod entrance;
pub mod evcmds;
pub mod fees;
pub mod ocmds;
pub mod files;
pub mod follow;
pub mod keys;
pub mod listen;
pub mod node;
pub mod report;
pub mod tcmds;
pub mod bilateral_cmds;
pub(crate) mod sort_cmds;
mod either_cmds;
mod exit_cmds;
pub mod token_cmds;
pub mod bwatch;
mod bsync;
// (The commands of the 171-byte family, moved to contracts/legacy/ on 7 December 2026: none of them is reached, each
// answers `entrance::legacy_171`. Kept as they were beside the helpers the live commands still take from them.)
#[allow(dead_code)]
mod reserve_cmds;
mod ncmds;
mod next_grid;
mod posts;
mod reading;
pub mod sending;
pub mod series_cmds;
pub mod option_cmds;
mod option_exit;
mod partial;
mod side_cmds;
mod token_exit;
pub mod nprice_cmds;
mod cfollow;
mod hold_cmds;
mod risk_cmds;
pub mod xcmds;

use args::Args;
use std::cell::Cell;

pub const HELP: &str = "\
kpf - Kaspa Perpetual Futures command line (TESTNET-10 RESEARCH PROTOTYPE; mainnet is refused)

Usage: kpf <object> <verb> [--flag value]...   (kpf buy, sell, book, show, shell and help stand alone)
Objects: position leg statement order offer bid reserve executor market library registry fees committee member vault
token series price charge key node legacy. The words are in docs/GLOSSARY.md.

Offline first: every command works on files. A node is used only with --node <ws://host:port> (no default node).
Nothing is submitted without --submit. Every transaction is verified locally in the script engine first.

A position is one output between two participants, side A and side B, holding up to six legs. Three kinds of
position stand, and no more (the founder's decision of 7 December 2026): both margins in the position (183 bytes);
one side in the position and one behind its own reserve; both sides behind their own reserves (these two of 249
bytes). Where a side keeps its margin is that side's choice: an order with --reserve MY-RESERVE.json is my side
behind my own reserve, whatever the other side chose; one without is my side in the position. The kind of a
position, an order or a note is read from its file, and one verb serves every kind.

Two switches (docs/DESIGN-SWITCHES.md, Part A): with a reserve or without (each side its own: --reserve
MY-RESERVE.json), with a holding fee or without (--fee-bps N: this side pays its counterparty N basis points of the
entry's notional a day, two decimals; below nothing, this side is paid that). What is not built is refused in one
shape, REFUSED: ... is not built. Before it signs, each command that enters says what its cell faces, what backs its
gain and what it pays by the day. The commands of both margins in the position are below, under \"Bilateral
positions\"; those of a side behind its own reserve under \"A reserve on either side\".

THE 171-BYTE FAMILY IS LEGACY. A position of 171 bytes (side A always in the position, side B always behind a
reserve), its reserve, notes, bids, offers, calls, options, token legs, marks and parts, its library and its registry
moved to contracts/legacy/ on 7 December 2026, ahead of porting its features to the form of 249 bytes; nothing of it
is built on the live forms until then. Every command and flag of it answers one line, REFUSED: ... is of the 171-byte
family: position open, position mark, position split, position pay-owed, leg open, leg cancel, leg close, leg expire,
leg token-in, leg token-out, leg token-sold, leg vault-pay, statement end-by-note, offer sweep, bid place, bid hit,
bid match, bid cancel, reserve call, reserve call-close, reserve call-end, reserve row, reserve expiry,
registry create, registry read, fees sweep, fees pay, price write-expiry; library create with no --form; library
copy, check or status of the default library; buy, sell or book with a --reserve that is not of the 249 form; book
--form reserve-backed; executor run --reserve; registry sync of the default library; and every command given a file
of that family. (`position mark` of a position of 249 bytes is the live form's mark: docs/DESIGN-MARK-LIVE.md.)

The book
  Every command that sends a transaction takes --funder KEY (who signs and pays the network's fee), --node URL or
    --funding FILE, [--submit] and [--out-dir DIR]. A copy of the command's script is found at the node; --script
    FILE names one. The tool writes no output under an id that holds less than 5 KAS (docs 15.21); --small writes it.
  book             --dir DIR --market M.json [--committee FILE] [--judge-stake FILE] [--price KAS | --price-file FILE]
                   [--feed FEED.txt] [--now DAA] [--form any|bilateral] [--fee-bps 0]   the market's one book
                   (docs/DESIGN-ONE-BOOK.md), one price axis ranked by price alone (at one price the line that landed
                   first), best first: the orders and offered sides of the folder, of both margins in the position and
                   of a side behind its own reserve; each line says its two switches (isolated or the reserve that
                   backs it; no fee or the fee its taker pays a day) and how deep its object is (settled at 100 DAA,
                   at --now or the node's present). --fee-bps N (basis points a day, as an order's number: the most
                   you pay, below zero the least you are paid; 0 by default, a default order's bound): only the lines
                   whose fee their taker would pay is N or less, and how many lines are not shown is said. Prices may invert between fee levels. Two
                   orders that cross in price and not in fee are said. An order read
                   from the chain (`registry sync`) shows its terms' hash alone: it is held to the market's terms, at
                   the dispute periods and bond rates the folder knows (600 and 1,000 too), and one of terms not known
                   here is said beside the book
  show             --object FILE [--prices FILE] [--position FILE] [--daa NOW]   what a position, a reserve, an order,
                   an offered side, a note, a ticket of the exit or a statement says, of every kind (read from the
                   file); of a ticket with --position, whether it is live on that position; of a position with --daa,
                   a side's time later than a statement of the present writes said as a LOCK
  statement kill   --statement FILE [--tx FILE] [--daa DAA] [--force]   a statement sent that has not landed by its
                   time and max delay: a coin of its funding spent back to the funder, so that nobody lands it late
                   (void against its stater); refused before that time unless --force
  statement freeze --statement FILE [--back KEY|HEX|ADDR] [--f KAS]   anyone holds a statement that stands again
                   (a price of it answered right, or a late dispute of it dismissed), once, until the committee's judge can speak, with F
                   (its bond by default, at least that) back to --back (the funder) at a void: no apply until a record
                   of a refuted price voids it or thirty days pass (docs/DESIGN-STAKE-CAP.md 5.2); a statement on a
                   position of futures, of an option or of a token, either live form (decision 265)
  statement void-struck --statement FILE --record FILE   anyone voids a frozen statement beside a record of a refuted
                   price of a leg's committee and market whose window holds its time (`charge settle` writes it): the
                   position back, the stater's bond to the stater, the bond the answer kept to the side the statement
                   was against, F back
  statement thaw   --statement FILE   anyone, thirty days after the freeze: the statement stands again, F
                   burned; applied a dispute period after, and never frozen again

Reserves (a reserve is one output that holds its owner's margin for each side it keeps behind it; the flags below,
under \"A reserve on either side\")
  reserve open     --form bilateral --market M.json --held KAS --lib GENESIS-tx.json --anchor FILE --registry R-tx.json
                   [--bond-bps N]   a reserve of my own in a bilateral registry
  reserve deposit  --reserve FILE --amount KAS   its owner adds to it
  reserve withdraw --reserve FILE [--amount KAS]   its owner takes, at once, what it holds beyond what it keeps
  reserve apply-note --note FILE --reserve FILE [--counter FILE] [--end]   a note an end wrote, applied to its reserve
  reserve back     --reserve FILE   a called reserve that holds what its claims ask, not called again (anyone)

Markets
  market create    --committee COMMITTEE.json --feed FEED.txt [--out M.json] [--term-daa N] [--idle-daa N]
                   [--grace-daa N] [--max-delay N] [--fallback-daa N] [--mmr-bps N] [--tolerance-bps N]
                   [--liquidation-fee-bps N] [--keeper-fee-min KAS] [--carrier KAS] [--force]   a market of a
                   committee's prices; --fallback-daa is Q of a statement of no price, 864,000 (a day) by default,
                   above thirty days refused unless --force (docs/DESIGN-SILENCE.md, decision 150)
  market create    --from OLD.json --committee NEW.json [--feed FEED.txt] [--out M.json]   the old market's book moved
                   to a committee that writes day tables (docs/DESIGN-OPTIONS.md 10): its terms, feed and index on NEW,
                   a new book; OLD is marked, and `order place`, `buy` and `sell` on it are refused from then (`book`
                   lists the new book). No position is moved; members serve both committees until OLD's have ended
  market check    --market M.json [--feed FEED.txt]   the wallet's check: the id, the feed text, the bounds, that the
                   market's committee began empty and that its spread leaves the tolerance a margin
  market risk      --market M.json --committee R.json [--dir DIR] [--judge-stake FILE...] [--feed-log FILE]
                   [--daa N | --node URL]   what a lie of the market's committee reaches and what holds it
                   (docs/DESIGN-STAKE-CAP.md 7): the quorum (the members, the fewest that make it and their least
                   stake), the judge (its block, the aged free stake of the files given, a contest's receipt said
                   apart, and for each count of liars the members to empty and the stake that takes), the gross under
                   the committee in --dir (pots and the reserves' legs), the band (the folder's notes of the last day
                   against the feed log), the hold and the records that stand, the exit time
  market candles   --dir DIR --market M.json [--out DIR] [--now-daa N]   the trades of a folder as candles; each
                   trade of trades.jsonl says whether it is settled (100 DAA deep at --now-daa); the market's options
                   of a registry's folder (options.jsonl and the day notes of listing.json) in options.json

Options (docs/DESIGN-OPTIONS.md: a series' file and its market's days, step O0; of O1, the committee that writes day
tables, below, and a series' orders, positions and statements, under Options at the end)
  series create    --market M.json --kind call|put --strike KAS (--day DAA | --next-day DAA) [--dispute-period 600]
                   [--bond-bps 1000] [--out S.json]   a series: the market's 201 bytes of terms, a call or a put, a strike
                   and a day at the market's hour of the day (228 bytes, their hash the template of its book; an order
                   of it carries them in its payload, `kpf-series-1`); the file says them
  series show      --series S.json   what a series says
  series check     --series S.json [--market M.json]   its bytes and its file, its bounds, its day at its market's hour;
                   with --market, that its terms are the market's
  series days      --market M.json [--from DAA | --node URL] [--count 5] [--day-daa 864000]   the market's hour and its
                   next days (D mod 864,000 = 36,000 h, h its id's first eight bytes as a number modulo 24); --day-daa N,
                   a multiple of 2,400, a shorter day of a measurement on testnet-10 alone (`member run --post-days`)

The registry (the library of the live forms and its registry: `library create --form bilateral`, below)
  registry sync    --dir DIR --lib GENESIS-tx.json --registry REGISTRY-tx.json --node URL [--from-now]
                   [--begin-from DIR] [--market M.json ...] [--epoch-table T.json ... | --committee C.json ...]
                   the folder DIR of a bilateral registry brought to the present: the copies of the library's
                   scripts that stand in DIR/scripts, its anchors, and the
                   objects rebuilt from the chain (orders, positions of a match, a taking or a hand-over, statements,
                   disputes, offered sides, reserves and their notes), each held to its output's script; a match a
                   trade (DIR/trades.jsonl); a match at its orders' landings as its transaction shows them (which
                   rests, its fee and clock: one book a market); an order's file gets its terms where a match taught
                   them or a market given, at a dispute period and bond rate known, hashes to them, else it is
                   said as of terms not known here. Read through the node's covenant index (a node of rusty-kaspa
                   v2.3.0 that keeps its UTXO index and its covenant index): the outputs under the library's id and the
                   registry's listed, and where a copy or an anchor moved since the last reading (DIR/place.json)
                   the transactions that moved it walked back, each asked by its landing; nothing of the chain's
                   other traffic is read, so a folder away for a day reads what its registry did, not the chain.
                   A transaction read whose input stands again (a reorganization) is undone first (what it wrote to
                   DIR/undone, what it spent back from DIR/spent, its trade's line out) and read again where the new
                   chain accepts it. What is ahead of the reading (a transaction no chain block of its
                   landing gives yet) and an object spent whose spender is not read yet are owed (OWED lines; read
                   on), never put aside; an object goes to DIR/gone only where its spender is older than the folder's
                   place (an ALARM line). --from-now begins the reading again at the present. The count says how many
                   objects are settled (100 DAA deep) and what is owed. Each ticket of the exit is told from an offered
                   side (a TICKET line: its levels, time, fee and coins, live, live under a statement or dead by its
                   side's bytes), a side's time later than a statement of the present writes is said as a LOCK, and
                   both are kept in DIR/listing.json. Options: a series' order (its series from its payload, each
                   series kept in DIR/series), the option position its match writes and every option object after it,
                   as the loop reads them; a match and a close at the day lines of DIR/options.jsonl (the series,
                   units, premium or the day's price, DAA); the day note an answer read written to DIR, and with
                   --epoch-table or --committee the notes of the days passed found on chain as the loop finds them;
                   the series and the day notes kept in DIR/listing.json
  registry read-tx --dir DIR (--tx TX.json --daa DAA | --txid ID (--daa DAA | --block HASH)) [--node URL]
                   one transaction read into a folder (a loop's or a registry's) as the loop reads a spender from
                   the chain: what it spent of DIR and of DIR/gone moved to DIR/spent, what it made rebuilt from what
                   it shows and written, landed at the DAA score of the chain block that accepted it (--txid: asked
                   of that block, named by its DAA score or its hash). With no transaction named: the records of
                   sends a process stopped between their submit and their files (DIR/sending) resolved at the node,
                   their files written where they wait or landed

The committee (signs a price only where a statement is disputed; a quorum of 67 % of the stake makes a price)
  committee create [--epoch-daa N] [--unbonding-daa N] [--min-member-stake KAS] [--quorum-bps N] [--min-total KAS]
                   [--epoch-tables N] [--epoch-table-value KAS] [--from DAA] [--out COMMITTEE.json] [--days | --struck]   a new,
                   empty committee; COMMITTEE.json holds its id and the facts the id is recomputed from; an epoch of
                   2,500 DAA at the least (a time's last answer within one epoch: RESEARCH-COMMITTEE-ONCHAIN.md 10.5).
                   --days: the committee that writes day tables (docs/DESIGN-OPTIONS.md 2.8; options stand only on its
                   markets): its rolls write a day table for each hour of their window, its epochs an hour at the
                   most, its stakes released thirty days and two epochs after their last epoch (the default with it).
                   --struck: such a committee whose every refuted charge writes the committee's record of the price
                   (docs/DESIGN-PQ.md 3.7), which voids every frozen statement of that market and span, and ends the
                   membership; its exit a day at the least. Below, a struck committee
  committee check  --committee COMMITTEE.json [--object R.json]   the id is that of one empty committee
  committee show   --committee R.json [--daa N | --node URL] [--seen DIR...]   the members, their shares, what it takes
                   to outbid each; with --seen (a member's or a loop's folder), the disputed prices of the last day each
                   member posted for and those it did not, as that folder read them from the chain
  committee roll   --committee R.json [--steps M] [--wait]   anyone: start the epoch that holds the present and write
                   its epoch tables (until someone rolls, no price can be signed); a committee that writes day tables
                   writes them too, one an hour of its window, each 1 KAS back to the roller thirty days after its day
  committee retire-table --epoch-table T.json   an epoch table a whole epoch after its end; its carrier to the funder
  day write        --market M.json --day DAA (--day-table T.json | --epoch-table T.json) (--signed-price F... |
                   --from-chain [--dir DIR])   anyone: the day note of a market at its day, written by spending the
                   day table of that time with the members' signatures of it (given, or posted on chain); 1 KAS under
                   the committee's id for good, read by an option's price answer (docs/DESIGN-OPTIONS.md 2.8, 3)
  day retire       --day-table T.json   anyone, thirty days after its day: the table's 1 KAS to its roller
  day show         --day-note FILE [--node URL]   a day note's price and band, held to the hash its script carries
  member join      --committee R.json --genesis COMMITTEE.json --member I --amount KAS [--owner KEY|HEX|ADDR]   an
                   empty place, or that of the least-staked member of a full table for a twentieth more than its
                   stake; the member signs from the next roll (--unchecked: without the genesis facts)
  member top-up    --committee R.json --genesis COMMITTEE.json --member I --amount KAS   at least 1 KAS (of a struck
                   committee, to twice what the member joined with at the most)
  member leave     --committee R.json --member I   the stake becomes an unbonding stake, released after the epoch
  member withdraw  --exit E.json   anyone: a released unbonding stake to its key
  member run       --market M.json --key MEMBER (--price-file F | --price-cmd CMD | --price P) --node URL [--dir DIR]
                   [--grid DAA] [--count N | --once] [--sync-secs S] [--keep N]   a member signs unattended: every
                   grid time (default 100 DAA) the feed's price; members on one grid sign the same times. With --answer
                   --lib GENESIS-tx.json... [--post-max KAS] [--epoch-table T.json] [--committee R.json] [--submit]: it
                   reads the disputes of those libraries at the node (waiting, and in the chain) and posts its kept
                   signature of a disputed price of its market (read from the position's legs, held to the statement's
                   own transaction; a hint alone only where those are not read), once a time (several in one post),
                   at most --post-max KAS a day a market (30, a bound and not a cost): three quarters of it for the
                   disputes, half a KAS of the 30 for its options' days, the rest for the statements of no price, each
                   posted for once while it stands, with an alarm where a tenth of one is left; what a round could not
                   read is kept in --dir and read on, the oldest first, with an alarm while it is behind; never a price it did not sign at the time; where no epoch table
                   covers the present it rolls the committee, and retires the tables its rolls wrote, and every
                   day table of the committee it knows, whoever rolled it, thirty days after its day. With
                   [--judge-stake FILE...] [--judge-key KEY...] --feed-log FILE [--answer-max KAS] a contested charge on
                   this member's key and market is answered on YES while the feed's log agrees with the price the key
                   signed: with aged judge stake (of this key's, or of a --judge-key's) that takes the lead, or none; at
                   most --answer-max KAS (500) of it that has not come back in thirty days, an alarm where that or the
                   stake stops it; the verdict delivered where YES leads, the charge settled, the stake paid back
                   (docs/DESIGN-STAKE-CAP.md, decision 349). With
                   --token-market HEX: the market it signs and answers is a token's (named by its token, of the
                   committee of --market; `position deposit-token` says it), its feed the token's log
                   (--price-file DIR/price.txt of `tools/feed/kob_token.py`): a disputed token price is posted as any.
                   With --answer --post-days [--day-daa N] (docs/DESIGN-OPTIONS.md 2.8, step O0): at each grid time
                   that is a day of its market (D mod 864,000 = 36,000 h; N, a multiple of 2,400, a shorter day of a
                   measurement on testnet-10), its kept signature of that time is posted unasked, once, within
                   --post-max; a day's signature is kept until its post is read in the chain (a mark in --dir), and a
                   day missed (a round that failed, a process stopped) is posted by the next round within the day
                   table's thirty days, again where its post was lost; the answers run on a connection of their own,
                   a fresh one where one fails; with --day-notes too, once the posts of its market's day reach the quorum, it writes the
                   day note by spending that day's table (a committee that writes day tables; 1 KAS a note for good),
                   its file written to --dir as well as to the out dir
  member forfeit   --committee R.json [--member I] --signed-price A.json --signed-price B.json   anyone: a member
                   that signed two prices for one time is slashed; a tenth to the sender (of a struck committee, less
                   1 KAS that stays in the member's exit, where it can still be charged)
  member forfeit   --exit E.json --signed-price A.json --signed-price B.json   the same, of an unbonding stake
  price sign       --market M.json --price P (--t0 DAA | --node URL) --key MEMBER [--out FILE]   one signed price; a
                   second price for one time is refused (it is proof against the member)
  price check      --market M.json --epoch-table T.json --signed-price FILE... [--t0 DAA]   the price a set attests
  price write      (--position FILE | --change FILE) [--leg N] --epoch-table1 T.json --signed-price1 F... [--t0 DAA]
                   a price note: the committee's price at a time, written once under the library's id, of a
                   position of the thin position family (`statement answer --price-note` cites a note); the loop of
                   the live forms writes its own (from the members' posts, or `executor run --signed-prices`).
                   --statement FILE, a statement of the 171-byte family: refused. --from-chain (--market M.json --lib
                   GENESIS-tx.json | --position FILE [--leg N]) --t0 DAA --epoch-table T.json [--dir DIR]: the
                   signatures from the members' posts on chain. A note carries its band, the least and the most price
                   it includes (review IR13-11); --right-for KAS or --wrong-for KAS with --favour up|down|neither
                   writes the quorum window whose band proves that verdict of the price
  price post       --signed-price FILE... --key MEMBER (--node URL | --funding FILE) [--dir DIR]   a member posts its
                   signed prices by hand: one transaction of its own key, the records in its payload (`kpf-post-1`);
                   a time it posted is refused
  price posts      --market M.json --t0 DAA --epoch-table T.json --node URL [--dir DIR]   the posts of a market and a
                   time, waiting and on chain, each checked against the epoch table of that time; the price they attest
                   and its band; [--price KAS --favour up|down|neither] the verdict a note of them proves and
                   its window
  price reclaim    --price-note FILE   what the price note holds returns to its writer's key
  charge create    (--committee R.json [--member I] | --exit E.json) --signed-price T.json [--pay-to KEY|HEX|ADDR]
                   anyone, with the committee's bond: the key signed a FALSE price (the judge decides). Of a struck
                   committee, of a time the member's signature counts at, with 1 KAS more for the charge's seal, which
                   becomes the committee's record where the price is refuted
  charge stake     --committee COMMITTEE.json --value KAS [--owner KEY|HEX|ADDR]   a stake of the committee's judge
  charge contest   --charge C.json --stake ST.json [--base KAS]   judge stake on NO (the signed price is false); of a
                   struck committee, at least what the member joined with
  charge answer    --dispute D.json --charge C.json --side yes|no --stake ST.json... (--committee R.json [--member I]
                   | --exit E.json) [--before HEX --later ID,ID | --seal FILE]   judge stake joins the trailing side
  charge decide    --charge C.json --dispute D.json   after the round: the verdict reaches the charge
  charge settle    --charge C.json (--committee R.json [--member I] | --exit E.json) [--before HEX --later ID,ID |
                   --seal FILE] [--replace --fee-rate N]   a charge of a struck committee is shown by its seal
                   (found at the node, or its file), whatever other charges are open; a refuted one ends the
                   membership and writes the committee's record. --replace: sent as the replacement of the transaction waiting at the
                   node that spends what it spends (one that no block takes), at a higher rate a gram
  charge settle-pool --pool P.json [--receipt R.json]...   after the verdict the pool pays its receipts: a winner's a
                   free stake again (its age begun again), a loser's forfeited; no receipt: the paid pool closed
  charge hold-witness --ids ID,ID,... --of ID   `--before` and `--later` of one of a held stake's charges (of a
                   committee that is not a struck one)

Keys and the node
  key create       [--name N | --out FILE] [--show-secret]   a new key file (default ~/.kpf/keys/N.json, never in a git repo)
  key address      --key FILE | --pubkey HEX|ADDR|FILE | --object FILE | --redeem HEX
  key sign         --tx PARTIAL.json --key YOURS [--lib GENESIS-tx.json] [--node URL] (--submit | --out NEXT-FILE)
                   signing on two machines: what the transaction does is read from the transaction, its inputs are
                   looked up at the node, the key signs, and it is sent when nothing is left open (the form, and
                   the family, are read from the file)
  key coins        --count 4 --each KAS --funder KEY   the funder's coins as so many coins
  key send         --to ADDR|KEY --amount KAS --funder KEY [--text NOTE]   plain KAS; the text is the transaction's
                   payload, which anyone reads
  node utxos       --key FILE | --address A [--out FILE]   list UTXOs (a funding file)
  node status      --object FILE... [--update]   is the object live; fill in its DAA
  node daa         --node URL [--follow MS | --listen [--every N]]   the node's network and current DAA score;
                   --listen: the score as the node notifies it on one connection (nothing asked after the
                   subscription), a line `score S` where it passes a multiple of N; the first heard is `now S`
  node verify      --tx TX.json   re-verify a built transaction offline
  node submit      --tx TX.json --node URL   send a built transaction (verified locally first)
  node call        --node URL --method NAME [--params JSON] [--cut N]   one call of the node's wRPC, as it answers
  node probe-seq-commit --node URL [--spend FILE] [--back N]   a probe of the chain's sequence commitment
  node probe-cite  --node URL --tx FILE [--from HASH] [--wait N]   a probe of a citation at the node
  shell            [WORDS...]   this tool's commands, a line each from the standard input, in one process: the
                   node's connection is kept between them (docs 15.22). WORDS are given to every line that does not say
                   them; `with WORDS...` changes them; `exit` ends it

The earlier families (frozen: the thin position family and the three before it)
  legacy           COMMAND [--flag value]...   `kpf legacy help` lists them; their words are of their day

Units: prices, rates and KAS amounts are decimal KAS (or <n>s for exact sompi); sizes are decimal whole tokens of the
market's scale (or <n>s for base units). Object files are written by every builder (--out-dir, default ./kpf-out; the
loop's, `executor run --dir DIR` with jobs, default DIR).
";

/// The earlier families, under `kpf legacy`: their commands, flags and words as they were (fixed only where the
/// help named a flag the parser refuses, or where the replace of 22 November broke a sentence: the naming audit,
/// docs/NAMING-AUDIT.md 3.6).
pub const LEGACY_HELP: &str = include_str!("legacy_help.txt");

/// Every command of the main help (`kpf <object> <verb>`, or alone). Nothing else is dispatched but the refused
/// commands of the 171-byte family (`REFUSED_171`): the help's test holds the help and this list to each other, and each
/// name here to a command that takes the flags its line names.
pub const COMMANDS: &[&str] = &[
    "buy", "sell", "book", "show", "help",
    "position deposit", "position withdraw", "position close", "position liquidate", "position hand-over", "position merge", "position drop",
    "position exit", "position out", "position deposit-token", "vault pay", "token create", "token send", "position no-price",
    "leg net",
    "statement apply", "statement dispute", "statement answer", "statement lapse", "statement void", "statement dismiss",
    "statement kill", "statement freeze", "statement void-struck", "statement thaw",
    "offer place", "offer take", "offer cancel",
    "reserve open", "reserve deposit", "reserve withdraw", "reserve apply-note", "reserve back",
    "executor run",
    "market create", "market check", "market risk", "market candles",
    "series create", "series show", "series check", "series days",
    "library create", "library copy", "library check", "library status", "registry sync", "registry read-tx",
    "committee create", "committee check", "committee show", "committee roll", "committee retire-table",
    "day write", "day retire", "day show",
    "member join", "member top-up", "member leave", "member withdraw", "member run", "member forfeit",
    "price sign", "price check", "price write", "price post", "price posts", "price reclaim",
    "charge create", "charge stake", "charge contest", "charge answer", "charge decide", "charge settle",
    "charge settle-pool", "charge hold-witness",
    "key create", "key address", "key sign", "key coins", "key send",
    "node utxos", "node status", "node daa", "node verify", "node submit", "node call", "node probe-seq-commit",
    "node probe-cite",
    "order place", "order match", "order cancel", "order refund", "offer refund",
];

/// The commands of the 171-byte family alone (a position with side A always in the position and side B always behind a
/// reserve, its reserve, notes, bids, offers, calls, options, token legs, marks and parts, its library and its
/// registry), moved to `contracts/legacy/` by the founder's decision of 7 December 2026: each answers one REFUSED line
/// (`entrance::legacy_171`), as every other command does where it is given a file or a flag of that family. A reserve
/// of the 249 form given to `reserve call`, `call-close` or `call-end` is answered by its own refusal.
pub const REFUSED_171: &[&str] = &[
    "position open", "position mark", "position split", "position pay-owed",
    "leg open", "leg cancel", "leg close", "leg expire", "leg token-in", "leg token-out", "leg token-sold", "leg vault-pay",
    "statement end-by-note", "offer sweep", "bid place", "bid hit", "bid match", "bid cancel",
    "reserve call", "reserve call-close", "reserve call-end", "reserve row", "reserve expiry",
    "registry create", "registry read", "fees sweep",
    "fees pay", "price write-expiry",
];

/// The earlier families' commands, each under `kpf legacy`.
pub const LEGACY_COMMANDS: &[&str] = &[
    "create-order", "cancel", "refund", "open", "open-taker", "amend", "add-margin", "transfer", "close-vs-close",
    "mutual-close", "coop-close", "idle-settle", "propose-close", "propose-liquidate", "challenge", "cure", "finalize",
    "watch", "guarantee", "dispute", "release", "evidence", "kob-file", "inspect", "quote", "market",
    "oracle-market", "oracle-check", "bond", "unbond", "withdraw-bond", "stake", "oracle-order", "oracle-open", "vouch",
    "oracle-close", "contest", "deposit", "resolve", "oracle-cure", "oracle-finalize", "renew", "lapse-settle",
    "settle-pool", "stake-unbond", "stake-withdraw", "oracle-amend", "oracle-transfer", "oracle-mutual-close",
    "oracle-coop-close", "oracle-watch",
    "c-order", "c-open", "c-open-taker", "c-cancel", "c-refund", "c-close", "c-liquidate", "c-trim", "c-position",
    "c-margin-run", "c-finalize", "c-cure", "c-keep-alive", "c-lapse-settle", "c-amend", "c-add-margin", "c-assign",
    "c-transfer", "c-take", "c-mutual-close", "c-coop-close", "c-watch", "c-quote",
    "x-open", "x-swap", "x-show", "x-close", "x-liquidate", "x-finalize", "x-cure", "x-add-margin", "x-keep-alive",
    "x-lapse-settle", "x-coop-close",
    "pos-open", "pos-show", "pos-add-margin", "pos-close", "pos-settle", "pos-late", "pos-dispute", "pos-lapse",
    "pos-liquidate", "pos-cure", "pos-prove", "pos-exit", "pos-merge", "pos-novate", "pos-join", "pos-turn", "pos-fold",
    "pos-leave", "pos-refute", "pos-take", "order-place", "order-match", "order-cancel", "order-expire", "exec-run",
    "change-settle", "change-dispute", "change-lapse", "change-late", "take-answer",
];

/// The two forms a file is read as: of the live kinds (a bilateral object's file: both margins in the position, or a
/// side behind its own reserve, its file saying `either` too), or of the 171-byte family, which is refused (a file of an
/// object of that family or of the thin family, its state under `backed` or `thin`). A file that is neither, a
/// market's or a key's, is read as of the live kinds, whose command then says what it is not (review IR10-9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Bilateral,
    ReserveBacked,
}

thread_local! {
    /// The help's test: the form a command of both forms is taken to be of, in place of reading its file.
    pub static FORM_HINT: Cell<Option<Form>> = const { Cell::new(None) };
}

/// The form of the object the file of `--flag` holds: a bilateral object's file has its state under the key `bilateral`
/// (docs/NAMING-AUDIT.md 10.4), an object of the 171-byte family's under `backed` and of the thin family's under
/// `thin`.
fn form_of(a: &Args, flag: &str) -> Result<Form, String> {
    if let Some(f) = FORM_HINT.with(|c| c.get()) {
        return Ok(f);
    }
    let path = a.need(flag)?;
    let v = files::read_json(path)?;
    Ok(if v.get("bilateral").is_none() && (v.get("backed").is_some() || v.get("thin").is_some()) { Form::ReserveBacked } else { Form::Bilateral })
}

/// The commands of the book and of a position at will, each one transaction: sent again where the node refused the
/// transaction for an output another transaction spent (docs 15.20).
const AGAIN: [&str; 8] = ["buy", "sell", "offer place", "offer take", "offer cancel", "position hand-over", "leg net", "position deposit"];

/// Runs one invocation (without the program name); prints to stdout.
pub fn run(argv: &[String]) -> Result<(), String> {
    if argv.first().is_some_and(|c| c == "shell") {
        return shell(&argv[1..]);
    }
    let a = Args::parse(argv)?;
    // (A copy of a script is one output, spent once a block, and two commands that look at one moment may take
    // the same one. A command that found its copy at the node finds another: three times at the most. One given
    // its copy as a file is not sent again: its files are what it was told.)
    let again = a.has("submit") && a.has("node") && !a.has("script") && AGAIN.contains(&a.command.as_str());
    // (The commands of bilateral positions that send one transaction, the same way.)
    let again = again || (a.has("submit") && a.has("node") && !a.has("script") && bilateral_cmds::AGAIN.contains(&a.command.as_str()));
    let (mut tried, mut fresh) = (0, false);
    loop {
        // (Run again only where this try sent nothing: review T26, A.)
        let before = node::SENT.load(std::sync::atomic::Ordering::Relaxed);
        let sent_nothing = || node::SENT.load(std::sync::atomic::Ordering::Relaxed) == before;
        // (Each command, each try, picks the feed's readings anew: review T33's Q2.)
        reserve_cmds::picks_anew();
        match run_one(&a) {
            // (What is done on a position at will shows a coin that landed at or after the position's cooldown, and
            // a funder whose coins are all older has none: it sends itself one, once, and the command again. Found
            // after live run 32: an offer refused forty minutes after the position's last change.)
            Err(x) if !fresh && sent_nothing() && a.has("submit") && a.has("node") && x.contains(reserve_cmds::LATE_COIN) => {
                fresh = true;
                eprintln!("the position's cooldown asks a coin that landed at or after it, and the funder has none: it sends itself one, and the command again");
                // (The time the refusal names, where it names one: a bilateral position's file is not read as a
                // reserve-backed one, and a merge asks a time of two positions. Found with docs/LIVE-35.md's fourth note.)
                match late_coin_time(&x) {
                    Some(t) => reserve_cmds::fresh_coin_at(&a, t)?,
                    None => reserve_cmds::fresh_coin(&a)?,
                }
            }
            Err(x) if again && sent_nothing() && tried < 3 && (x.contains("already spent by transaction") || x.contains("is an orphan where orphan is disallowed")) => {
                tried += 1;
                // (Docs/LIVE-35.md, its second note: on a busy node a copy is taken for as long as the transaction that
                // spent it waits, and three tries at once found it taken each time. The spender the node names is
                // waited for in a block, asked every two seconds, a minute at the most; then the command again, with
                // what is at the node now.)
                match (node::spender_named(&x), cmds::connect(&a)) {
                    (Some(id), Ok(Some(mut n))) => {
                        eprintln!("the node refused the transaction for an output another transaction spent ({}, waiting at the node): it is waited for in a block, asked every {} s, {} s at the most ({tried} of 3)", &id[..16], node::SPENT_ASK.as_secs(), node::SPENT_WAIT.as_secs());
                        match n.wait_out(&id, node::SPENT_ASK, node::SPENT_WAIT, &std::thread::sleep)? {
                            Some(w) => eprintln!("it left the node's waiting transactions after {} s: the command again, with what is at the node now", w.as_secs()),
                            None => return Err(format!("{x}\nthe transaction that spent it ({id}) still waits at the node after {} s: the command again later", node::SPENT_WAIT.as_secs())),
                        }
                    }
                    _ => {
                        eprintln!("the node refused the transaction for an output another transaction spent: the command again in {} s, with what is at the node then ({tried} of 3)", node::SPENT_ASK.as_secs());
                        std::thread::sleep(node::SPENT_ASK);
                    }
                }
            }
            r => return r,
        }
    }
}

/// The DAA a refusal for a late coin names ("no input landed at or after DAA T").
fn late_coin_time(refusal: &str) -> Option<i64> {
    let rest = refusal.split("at or after DAA ").nth(1)?;
    rest.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().ok()
}

/// `shell [WORDS...]` (docs 15.22 (a)): this tool's commands, a line each from the standard input, in one process.
/// What a command alone spends before the node has its transaction is mostly the process's start and its
/// connection; here the process stays and the connection is kept from one line to the next. WORDS are given to
/// every line that does not say them (`--node URL --network testnet-10 --submit`); a line `with WORDS...` changes
/// them, a line `exit` ends it, a line that begins with `#` is not read. After each line: `== ok` or `== error:`
/// with its seconds. A line that fails ends nothing.
fn shell(first: &[String]) -> Result<(), String> {
    use std::io::{BufRead, Write};
    let mut with: Vec<String> = first.to_vec();
    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(|x| format!("the standard input: {x}"))?;
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let said = match args::words(t) {
            Ok(w) if !w.is_empty() => w,
            Ok(_) => continue,
            Err(x) => {
                println!("== error: {x}");
                continue;
            }
        };
        let began = std::time::Instant::now();
        let r = match said[0].as_str() {
            "exit" | "quit" => break,
            "shell" => Err("a shell runs no shell".to_string()),
            "with" => {
                with = said[1..].to_vec();
                Ok(())
            }
            _ => run(&args::given(&said, &with)),
        };
        match r {
            Ok(()) => println!("== ok ({:.2} s)", began.elapsed().as_secs_f64()),
            Err(x) => println!("== error ({:.2} s): {x}", began.elapsed().as_secs_f64()),
        }
        let _ = std::io::stdout().flush();
    }
    Ok(())
}

pub(crate) fn run_one(a: &Args) -> Result<(), String> {
    if a.has("help") || a.command.is_empty() || a.command == "help" {
        print!("{HELP}");
        print!("{}", bilateral_cmds::HELP);
        print!("{}", either_cmds::HELP);
        print!("{}", token_cmds::HELP);
        print!("{}", option_cmds::HELP);
        print!("{}", nprice_cmds::HELP);
        return Ok(());
    }
    let cmd = a.command.as_str();
    if let Some(name) = cmd.strip_prefix("legacy ") {
        return legacy(a, name);
    }
    if cmd == "legacy" {
        return Err("kpf legacy COMMAND: `kpf legacy help` lists the earlier families' commands".into());
    }
    let refused = REFUSED_171.contains(&cmd);
    if !COMMANDS.contains(&cmd) && !refused {
        return Err(if args::OBJECTS.contains(&cmd) {
            format!("`kpf {cmd}` needs a verb (try `kpf help`)")
        } else {
            format!("unknown command `{cmd}` (try `kpf help`)")
        });
    }
    // (`--next-grid FEED-LOG[,...]`: a statement of the next reading of the price grid, what it reads at the node read
    // before that reading and sent over the connection already open; docs/LIVE-38.md, "What the run found" 3 and 5.)
    if a.has("next-grid") {
        return next_grid::run(a);
    }
    // (A file of a position with a side behind a reserve, and its orders, reserves and notes: the first piece of
    // docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9.)
    // (Token collateral on the form of both margins in the position: docs/DESIGN-TOKEN-LIVE.md, "As built, T1". Its two
    // commands, the two that make the tokens a run takes, and every command given a token object's file.)
    // (The committee's silence: docs/DESIGN-SILENCE.md, "As built". `position no-price` of a position of any live
    // family, and the statement commands of a statement of no price.)
    if let Some(r) = nprice_cmds::route(cmd, a) {
        return r;
    }
    if let Some(r) = token_cmds::route(cmd, a) {
        return r;
    }
    // (Options on the form of both margins, step O1: docs/DESIGN-OPTIONS.md, "As built, O1". A series' flag, or an
    // option object's file.)
    if let Some(r) = option_cmds::route(cmd, a) {
        return r;
    }
    if let Some(r) = either_cmds::route(cmd, a) {
        return r;
    }
    // (The 171-byte family, moved to contracts/legacy/ on 7 December 2026: its own commands, and every command given a
    // file or a flag of it, answer one REFUSED line.)
    if refused {
        return Err(entrance::legacy_171(&format!("`{cmd}`")));
    }
    let of_171 = |flag: &str| -> Result<bool, String> { Ok(form_of(a, flag)? == Form::ReserveBacked) };
    match cmd {
        // The one entrance (docs/DESIGN-SWITCHES.md, Part A): `--reserve MY-RESERVE.json` my side behind my own reserve
        // of the 249 form (`either_cmds::route`); without it my side in the position.
        "buy" | "sell" if a.has("reserve") => refuse_171(|| either_cmds::trade_flags(a), "`buy` or `sell` with this --reserve (not a reserve of the 249 form)"),
        "buy" | "sell" => bilateral_cmds::trade_cmd(a, cmd == "buy"),
        // (One book of every kind; `--form` narrows.)
        "book" => entrance::book_cmd(a),
        "show" if of_171("object")? => Err(entrance::legacy_171("`show` of this file")),
        "show" => bilateral_cmds::show_cmd(a),

        // Positions: the kind is read from the file.
        "position deposit" | "position withdraw" | "position close" | "position liquidate" | "position hand-over" | "position merge" | "position exit" | "leg net" if of_171("position")? => Err(entrance::legacy_171(&format!("`{cmd}` of this position"))),
        "position deposit" => bilateral_cmds::deposit_cmd(a),
        "position withdraw" => bilateral_cmds::state_cmd(a, kpf_protocol::bilateral::KIND_POSITION_WITHDRAW),
        // (`--both`: both sides sign an end with no price.)
        "position close" if a.has("both") => bilateral_cmds::close_cmd(&without(a, "both")),
        "position close" => bilateral_cmds::state_cmd(a, kpf_protocol::bilateral::KIND_POSITION_CLOSE),
        "position liquidate" => bilateral_cmds::state_cmd(a, kpf_protocol::bilateral::KIND_POSITION_LIQUIDATE),
        "position hand-over" => bilateral_cmds::hand_over_cmd(a),
        // (One exit, docs/DESIGN-EXIT-ONE.md: every way out of a position of any of the three kinds; the form is read
        // from the file.)
        "position exit" => exit_cmds::exit_cmd(a),
        "position merge" => bilateral_cmds::merge_cmd(a),
        // (The sort's out, docs/DESIGN-SORT-LIVE.md, "As built, S1": a middle of two positions of both margins in the
        // position leaves, signed by its key at sending.)
        "position out" => sort_cmds::out_cmd(a),
        "leg net" => bilateral_cmds::net_cmd(a),

        // Statements: the kind is read from the file.
        "statement apply" | "statement dispute" | "statement answer" | "statement lapse" | "statement void" | "statement dismiss" => match form_of(a, "statement")? {
            Form::ReserveBacked => Err(entrance::legacy_171(&format!("`{cmd}` of this statement"))),
            Form::Bilateral => match cmd {
                "statement apply" => bilateral_cmds::apply_cmd(a),
                "statement dispute" => bilateral_cmds::dispute_cmd(a),
                "statement answer" => bilateral_cmds::answer_cmd(a),
                "statement lapse" => bilateral_cmds::lapse_cmd(a, false),
                "statement void" => bilateral_cmds::void_cmd(a),
                _ => bilateral_cmds::lapse_cmd(a, true),
            },
        },
        // (The hold of a statement that stands again, docs/DESIGN-STAKE-CAP.md 5.2 to 5.5: of either live form.)
        "statement freeze" => hold_cmds::freeze_cmd(a),
        "statement void-struck" => hold_cmds::void_struck_cmd(a),
        "statement thaw" => hold_cmds::thaw_cmd(a),
        "statement kill" => {
            // (The flags first: the help's test stops here, before a file is read.)
            ocmds::only(a, &["statement", "tx", "force", "daa"])?;
            let net = cmds::network(a)?;
            let deadline = match form_of(a, "statement")? {
                Form::ReserveBacked => return Err(entrance::legacy_171("`statement kill` of this statement")),
                Form::Bilateral => bilateral_cmds::statement_deadline(a.need("statement")?, net)?,
            };
            ocmds::kill_cmd(a, deadline)
        }

        "order place" => bilateral_cmds::place_cmd(a),
        "order match" => bilateral_cmds::match_cmd(a),
        "order cancel" => bilateral_cmds::cancel_cmd(a, true),
        "order refund" => bilateral_cmds::cancel_cmd(a, false),

        // Offers: the kind is read from the file (`--position` of a placement, `--offer` of the rest).
        "offer place" if of_171("position")? => Err(entrance::legacy_171("`offer place` of this position")),
        "offer place" => bilateral_cmds::offer_place_cmd(a),
        "offer take" | "offer cancel" if of_171("offer")? => Err(entrance::legacy_171(&format!("`{cmd}` of this offer"))),
        "offer take" => bilateral_cmds::offer_take_cmd(a),
        "offer cancel" => bilateral_cmds::offer_end_cmd(a, true),
        "offer refund" => bilateral_cmds::offer_end_cmd(a, false),

        // (A reserve of the 249 form is served by `either_cmds::route`; any other file is refused: a reserve of the
        // 171-byte family.)
        "reserve open" => refuse_171(|| either_cmds::reserve_flags(cmd, a), "`reserve open` with no --form bilateral"),
        "reserve deposit" | "reserve withdraw" | "reserve apply-note" | "reserve back" => {
            // (Live run 54, its second finding: a file not read, a path of a file moved or never written, is said so and
            // not taken for a file of the 171-byte family.)
            if !args::FLAG_CHECK.with(|c| c.get()) {
                for flag in ["reserve", "note"] {
                    if let Some(Err(x)) = a.get(flag).map(files::read_json) {
                        return Err(format!("REFUSED: `{cmd}`: --{flag} is not read ({x}): give the newest file of the reserve or the note (each transaction that spends one writes its file again)"));
                    }
                }
            }
            refuse_171(|| either_cmds::reserve_flags(cmd, a), &format!("`{cmd}` of this file (not a reserve or a note of the 249 form)"))
        }

        "executor run" => executor_run(a),

        "market create" => ccmds::market_cmd(a),
        "market check" => ccmds::check_cmd(a),
        "market risk" => risk_cmds::risk_cmd(a),
        "market candles" => reserve_cmds::candles_cmd(a),

        // (Options, step O0: docs/DESIGN-OPTIONS.md, "As built, O0".)
        "series create" => series_cmds::create_cmd(a),
        "series show" => series_cmds::show_cmd(a),
        "series check" => series_cmds::check_cmd(a),
        "series days" => series_cmds::days_cmd(a),

        "library create" if a.get("form") == Some("bilateral") => bilateral_cmds::lib_cmd(&without(a, "form")),
        "library copy" => bilateral_cmds::lib_copy_cmd(a),
        "library check" => bilateral_cmds::lib_check_cmd(a),
        "library status" => bilateral_cmds::lib_status_cmd(a),
        "library create" if a.has("form") => Err("--form is bilateral".into()),
        "library create" => Err(entrance::legacy_171("`library create` with no --form (the default library)")),
        "registry sync" => xcmds::registry_sync_cmd(a),
        "registry read-tx" => bwatch::read_tx_cmd(a),

        "committee create" => ccmds::committee_create_cmd(a),
        "committee check" => ccmds::committee_check_cmd(a),
        "committee show" => ccmds::committee_show_cmd(a),
        "committee roll" => ccmds::committee_roll_cmd(a),
        "committee retire-table" => ccmds::epoch_table_retire_cmd(a),
        "day write" => ccmds::day_write_cmd(a),
        "day retire" => ccmds::day_retire_cmd(a),
        "day show" => ccmds::day_show_cmd(a),
        "member join" => ccmds::committee_join_cmd(a),
        "member top-up" => ccmds::committee_topup_cmd(a),
        "member leave" => ccmds::committee_leave_cmd(a),
        "member withdraw" => ccmds::exit_withdraw_cmd(a),
        "member run" => ccmds::member_run_cmd(a),
        // (`--exit`: the same proof against a stake on its way out.)
        "member forfeit" if a.has("exit") => ccmds::exit_forfeit_cmd(a),
        "member forfeit" => ccmds::member_forfeit_cmd(a),
        "price sign" => ccmds::price_sign_cmd(a),
        "price check" => ccmds::price_check_cmd(a),
        "price write" => ncmds::note_write_cmd(a),
        "price post" => posts::price_post_cmd(a),
        "price posts" => posts::price_posts_cmd(a),
        "price reclaim" => ncmds::note_reclaim_cmd(a),
        "charge create" => ccmds::charge_cmd(a),
        "charge stake" => ccmds::judge_stake_cmd(a),
        "charge contest" => ccmds::charge_contest_cmd(a),
        "charge answer" => ccmds::charge_answer_cmd(a),
        "charge decide" => ccmds::charge_decide_cmd(a),
        "charge settle" => ccmds::charge_settle_cmd(a),
        "charge settle-pool" => ccmds::settle_pool_cmd(a),
        "charge hold-witness" => ccmds::hold_witness_cmd(a),

        "key create" => cmds::keygen(a),
        "key address" => cmds::address(a),
        "key sign" => sign(a),
        "key coins" => xcmds::coins_cmd(a),
        "key send" => xcmds::send_cmd(a),
        "node utxos" => cmds::utxos_cmd(a),
        "node status" => cmds::status_cmd(a),
        "node daa" => cmds::daa_cmd(a),
        "node verify" => cmds::verify_cmd(a),
        "node submit" => cmds::submit_cmd(a),
        "node call" => xcmds::node_call_cmd(a),
        "node probe-seq-commit" => xcmds::probe_seq_cmd(a),
        "node probe-cite" => xcmds::probe_cite_cmd(a),
        other => Err(format!("unknown command `{other}` (try `kpf help`)")),
    }
}

/// The one line of the 171-byte family (`entrance::legacy_171`), where the same command of a live kind takes the
/// arguments: whatever flags are given, the refusal; under the help's flag check alone the live kind's flags are held
/// first (`check`), so that its line of the help is held to its parser.
fn refuse_171(check: impl FnOnce() -> Result<(), String>, what: &str) -> Result<(), String> {
    if args::FLAG_CHECK.with(|c| c.get()) {
        check()?;
    }
    Err(entrance::legacy_171(what))
}

/// `executor run` (docs/DESIGN-SWITCHES.md, A.4): a reserve's folder (`--reserve FILE`) is the reserve-backed loop; the
/// keys' positions (`--keys`, `--watch-for`) or one file (`--position`, `--statement`, whose form is read from it) the
/// bilateral. Both forms in one process are not built: two are run.
fn executor_run(a: &Args) -> Result<(), String> {
    let hint = FORM_HINT.with(|c| c.get());
    // (The loop of a reserve's folder was the 171-byte family's, moved to contracts/legacy/ on 7 December 2026. The
    // loop of the live kinds is the one below: it watches a side behind a reserve with no --reserve.)
    if a.has("reserve") || hint == Some(Form::ReserveBacked) {
        return Err(entrance::legacy_171("`executor run --reserve` (the loop of a reserve's folder)"));
    }
    if hint.is_none() {
        for flag in ["position", "statement"] {
            if a.has(flag) && form_of(a, flag)? == Form::ReserveBacked {
                return Err(entrance::legacy_171(&format!("`executor run --{flag}` of this file")));
            }
        }
    }
    bilateral_cmds::run_cmd(a)
}

/// These arguments without the switch `name`, which chose the command and is none of its own options.
fn without(a: &Args, name: &str) -> Args {
    let mut b = a.clone();
    b.unset(name);
    b
}

/// `key sign`: a partly signed transaction is read by the signer of its own form and family.
fn sign(a: &Args) -> Result<(), String> {
    match FORM_HINT.with(|c| c.get()) {
        Some(Form::Bilateral) => return bilateral_cmds::cosign_cmd(a),
        Some(_) => return Err(entrance::legacy_171("`key sign` of this transaction")),
        None => {}
    }
    match a.get("tx").map(files::read_json) {
        Some(Ok(v)) if v["format"].as_str() == Some(tcmds::THIN_PARTIAL) => tcmds::cosign_cmd(a, &v),
        Some(Ok(v)) if v["format"].as_str() == Some(reserve_cmds::POSITION_PARTIAL) => Err(entrance::legacy_171("`key sign` of this transaction")),
        Some(Ok(v)) if v["format"].as_str() == Some(bilateral_cmds::BILATERAL_PARTIAL) => bilateral_cmds::cosign_cmd(a),
        _ => ocmds::cosign_cmd(a),
    }
}

/// `kpf legacy COMMAND`: the earlier families (frozen), by their own names.
fn legacy(a: &Args, name: &str) -> Result<(), String> {
    if name == "help" {
        print!("{LEGACY_HELP}");
        return Ok(());
    }
    if !LEGACY_COMMANDS.contains(&name) {
        return Err(format!("unknown command `legacy {name}` (try `kpf legacy help`)"));
    }
    match name {
        "inspect" => cmds::inspect(a),
        "quote" => cmds::quote(a),
        "market" => cmds::market(a),
        "create-order" => cmds::create_order_cmd(a),
        "cancel" => cmds::cancel_cmd(a),
        "refund" => cmds::refund_cmd(a),
        "open" => cmds::open_cmd(a),
        "open-taker" => cmds::open_taker_cmd(a),
        "amend" => cmds::amend_cmd(a),
        "add-margin" => cmds::add_margin_cmd(a),
        "transfer" => cmds::transfer_cmd(a),
        "close-vs-close" => cmds::close_vs_close_cmd(a),
        "mutual-close" => cmds::mutual_close_cmd(a),
        "coop-close" => cmds::coop_close_cmd(a),
        "idle-settle" => cmds::idle_settle_cmd(a),
        "propose-close" => evcmds::propose_close_cmd(a),
        "propose-liquidate" => evcmds::propose_liquidate_cmd(a),
        "challenge" => evcmds::challenge_cmd(a),
        "cure" => evcmds::cure_cmd(a),
        "finalize" => evcmds::finalize_cmd(a),
        "watch" => evcmds::watch_cmd(a),
        "guarantee" => evcmds::guarantee_cmd(a),
        "dispute" => evcmds::dispute_cmd(a),
        "release" => evcmds::release_cmd(a),
        "evidence" => evcmds::evidence_cmd(a),
        "kob-file" => evcmds::kob_file_cmd(a),

        "oracle-market" => ocmds::market_cmd(a),
        "oracle-check" => ocmds::check_cmd(a),
        "bond" => ocmds::bond_cmd(a),
        "unbond" => ocmds::unbond_cmd(a),
        "withdraw-bond" => ocmds::withdraw_bond_cmd(a),
        "stake" => ocmds::stake_cmd(a),
        "oracle-order" => ocmds::order_cmd(a),
        "oracle-open" => ocmds::open_cmd(a),
        "vouch" => ocmds::vouch_cmd(a),
        "oracle-close" => ocmds::oracle_close_cmd(a),
        "contest" => ocmds::contest_cmd(a),
        "deposit" => ocmds::deposit_cmd(a),
        "resolve" => ocmds::resolve_cmd(a),
        "oracle-cure" => ocmds::cure_cmd(a),
        "oracle-finalize" => ocmds::finalize_cmd(a),
        "renew" => ocmds::renew_cmd(a),
        "lapse-settle" => ocmds::lapse_cmd(a),
        "settle-pool" => ocmds::settle_pool_cmd(a),
        "stake-unbond" => ocmds::stake_unbond_cmd(a),
        "stake-withdraw" => ocmds::stake_withdraw_cmd(a),
        "oracle-amend" => ocmds::oracle_amend_cmd(a),
        "oracle-transfer" => ocmds::oracle_transfer_cmd(a),
        "oracle-mutual-close" => ocmds::oracle_mutual_close_cmd(a),
        "oracle-coop-close" => ocmds::oracle_coop_close_cmd(a),
        "oracle-watch" => ocmds::watch_cmd(a),

        "c-order" => ccmds::order_cmd(a),
        "c-open" => ccmds::open_cmd(a),
        "c-open-taker" => ccmds::open_taker_cmd(a),
        "c-cancel" => ccmds::cancel_cmd(a),
        "c-refund" => ccmds::refund_cmd(a),
        "c-close" => ccmds::close_cmd(a),
        "c-liquidate" => ccmds::liquidate_cmd(a),
        "c-trim" => ccmds::trim_cmd(a),
        "c-position" => ccmds::account_cmd(a),
        "c-margin-run" => ccmds::cross_run_cmd(a),
        "c-finalize" => ccmds::finalize_cmd(a),
        "c-cure" => ccmds::cure_cmd(a),
        "c-keep-alive" => ccmds::keep_alive_cmd(a),
        "c-lapse-settle" => ccmds::lapse_cmd(a),
        "c-amend" => ccmds::amend_cmd(a),
        "c-add-margin" => ccmds::add_margin_cmd(a),
        "c-assign" => ccmds::assign_cmd(a),
        "c-transfer" => ccmds::transfer_cmd(a),
        "c-take" => ccmds::take_cmd(a),
        "c-mutual-close" => ccmds::mutual_close_cmd(a),
        "c-coop-close" => ccmds::coop_close_cmd(a),
        "c-watch" => ccmds::watch_cmd(a),
        "c-quote" => ccmds::quote_cmd(a),
        "x-open" => ccmds::x_open_cmd(a),
        "x-swap" => ccmds::x_swap_cmd(a),
        "x-show" => ccmds::x_show_cmd(a),
        "x-close" => ccmds::x_close_cmd(a),
        "x-liquidate" => ccmds::x_liquidate_cmd(a),
        "x-finalize" => ccmds::x_finalize_cmd(a),
        "x-cure" => ccmds::x_cure_cmd(a),
        "x-add-margin" => ccmds::x_add_margin_cmd(a),
        "x-keep-alive" => ccmds::x_keep_alive_cmd(a),
        "x-lapse-settle" => ccmds::x_lapse_cmd(a),
        "x-coop-close" => ccmds::x_coop_close_cmd(a),

        "pos-open" => tcmds::open_cmd(a),
        "pos-show" => tcmds::show_cmd(a),
        "pos-add-margin" => tcmds::add_cmd(a),
        // (`--mutual`: closed by both parties' signatures, with no price shown.)
        "pos-close" if a.has("mutual") => tcmds::close_both_cmd(a),
        "pos-close" => tcmds::close_cmd(a),
        "pos-settle" => tcmds::settle_cmd(a),
        "pos-late" => tcmds::late_cmd(a),
        "pos-dispute" => tcmds::dispute_cmd(a),
        "pos-lapse" => tcmds::lapse_cmd(a),
        "pos-liquidate" => tcmds::liquidate_cmd(a),
        "pos-cure" => tcmds::cure_cmd(a),
        "pos-prove" => tcmds::prove_cmd(a),
        "pos-exit" => tcmds::exit_cmd(a),
        "pos-merge" => tcmds::merge_cmd(a),
        "pos-novate" => tcmds::novate_cmd(a),
        "pos-join" => tcmds::join_cmd(a),
        "pos-turn" => tcmds::turn_cmd(a),
        "pos-fold" => tcmds::fold_cmd(a),
        "pos-leave" => tcmds::leave_cmd(a),
        "pos-refute" => tcmds::refute_cmd(a),
        "pos-take" => ncmds::take_cmd(a),
        "order-place" => tcmds::order_place_cmd(a),
        "order-match" => tcmds::order_match_cmd(a),
        "order-cancel" => tcmds::order_cancel_cmd(a),
        "order-expire" => tcmds::order_expire_cmd(a),
        "exec-run" => xcmds::exec_run_cmd(a),
        "change-settle" => ncmds::change_settle_cmd(a),
        "change-dispute" => ncmds::change_dispute_cmd(a),
        "change-lapse" => ncmds::change_lapse_cmd(a),
        "change-late" => ncmds::change_late_cmd(a),
        "take-answer" => ncmds::take_answer_cmd(a),
        other => Err(format!("unknown command `legacy {other}` (try `kpf legacy help`)")),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_time_a_late_coin_refusal_names_is_read() {
        assert_eq!(super::late_coin_time("REFUSED: no input landed at or after DAA 30800: fund with a coin that landed at or after it"), Some(30_800));
        assert_eq!(super::late_coin_time("fund with a coin that landed at or after it"), None);
    }
}
