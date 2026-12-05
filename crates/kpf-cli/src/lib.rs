//! The `kpf` command line (testnet-10 research prototype). See `docs/TESTNET.md`; the words: `docs/GLOSSARY.md`.
//!
//! A command is `kpf <object> <verb> [--flag value]...` (as KOB's `kob order place`); a few stand alone (`buy`,
//! `sell`, `book`, `show`, `shell`, `help`). One verb serves both forms of a position: the form is read from the file.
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
mod either_cmds;
pub mod bwatch;
mod bsync;
mod reserve_cmds;
mod ncmds;
pub mod xcmds;

use args::Args;
use std::cell::Cell;

pub const HELP: &str = "\
kpf - Kaspa Perpetual Futures command line (TESTNET-10 RESEARCH PROTOTYPE; mainnet is refused)

Usage: kpf <object> <verb> [--flag value]...   (kpf buy, sell, book, show, shell and help stand alone)
Objects: position leg statement order offer bid reserve executor market library registry fees committee member
price charge key node legacy. The words are in docs/GLOSSARY.md.

Offline first: every command works on files. A node is used only with --node <ws://host:port> (no default node).
Nothing is submitted without --submit. Every transaction is verified locally in the script engine first.

A position is one output between two sides, each with its margin, holding up to six legs. Its form is read from
its file, and one verb serves both forms: a bilateral position (both sides' margins in it: isolated) and a
reserve-backed position (the user's side isolated, the other side cross: its margin is the reserve of that side's
holder, and the user is paid as far as that reserve holds).

Two switches (docs/DESIGN-SWITCHES.md, Part A): with a reserve or without (--reserve FILE), with a holding fee or
without (--fee-bps N: this side pays its counterparty N basis points of the entry's notional a day, two decimals;
below nothing, this side is paid that). No --reserve: a bilateral position; no --fee-bps: no fee. The four cells are
built: no reserve and no fee, no reserve and a fee (a fee book: docs/DESIGN-SWITCHES.md, B.9), a reserve and no fee,
a reserve and a fee (B.5). What is not built is refused in one shape, REFUSED: ... is not built: a net of two fee
legs of two ends on a reserve-backed position. Before
it signs, each command that enters says what its cell faces, what backs its gain and what it pays by the day.

Trading and the book (docs/ARCHITECTURE.md 15: what a user does)
  Every command below that sends a transaction takes --funder KEY (who signs and pays the network's fee), --node
    URL or --funding FILE, [--submit] and [--out-dir DIR]. A copy of the command's script is found at the node;
    --script FILE names one. The tool writes no output under an id that holds less than 5 KAS (docs 15.21); --small
    writes it.
  buy | sell       --dir DIR --reserve FILE --market M.json --units N --price KAS | --at-market [--slippage 3]
                   [--fee-bps N] [--pay-max KAS] [--position FILE] [--into FILE] [--registry R-tx.json] [--scripts DIR]
                   a reserve-backed position under that reserve. buy: the best offers taken; sell: the position
                   handed to the best bids. Every row that crosses, the best first, a transaction each until the units
                   are taken; --at-market: from the best row to --slippage percent beyond it. --fee-bps N: the most a
                   leg taken pays the other side a day, N basis points of the price a unit it is taken at (below 0, the
                   least it is paid);
                   without it no row whose leg charges a fee is taken, and those rows are shown. --into FILE: what was
                   taken is then merged into the user's own position FILE (`position merge --net`; docs 15.25).
                   Without --reserve: a bilateral position (below, under \"Bilateral positions\")
  book             --dir DIR --market M.json [--reserve FILE ...] [--committee FILE] [--judge-stake FILE]
                   [--price KAS | --price-file FILE] [--feed FEED.txt] [--now DAA] [--form any|bilateral|reserve-backed]
                   the book of one market, one price axis, best first: the bilateral orders and offered sides of the
                   folder, and for each --reserve FILE that reserve's offers and bids; each line says its two switches
                   (isolated or the reserve that backs it; no fee or the fee its taker pays a day) and how deep its
                   object is (settled at 100 DAA, at --now or the node's present). --form narrows. An order read from
                   the chain (`registry sync`) shows its terms' hash alone: it is held to the market's terms, in each
                   book the market names (no fee, and its fee books), at the dispute periods and bond rates the folder
                   knows (600 and 1,000 too), and one of terms not known here is said beside the book
  show             --object FILE [--prices FILE]   what a position, a reserve, a bid, an offer, an order, a ledger note
                   or a statement says, of either form (read from the file); of a statement, with --prices (one a leg,
                   or a row), the first point of it that is wrong

Positions (reserve-backed here; the bilateral form's flags are below, under \"Bilateral positions\")
  position open    --reserve FILE --a KEY --b HOLDER-KEY --a-margin KAS --seed FILE --market1 M.json --registry R-tx.json
                   [--anchor FILE] [--dispute-period N] [--bond-bps N]   a position with no leg, holding the user's
                   coins (5 KAS at the least), against the reserve's holder; both keys sign (--key twice)
  position deposit --position FILE --amount KAS [--side a]   coins in
  position withdraw --position FILE --side a|b [--amount KAS | --leave KAS] --prices FILE --t0 DAA
                   a side states that it withdraws what it holds above its withdrawal floor (applied after the
                   dispute period); of a position no reserve backs
  position close   --position FILE --side a|b   the user's side ends a position that has no leg: the user has its
                   coins
  position liquidate --position FILE --side a|b --leg N --prices FILE [--t0 DAA]   the side stands below its
                   maintenance margin at these prices: the leg N leaves it (a partial liquidation), for the
                   liquidation fee of the leg's notional
  position mark    --position FILE --leg N [--entry KAS] --prices FILE [--t0 DAA]   the leg's entry moves to a price
                   and its gain becomes margin (mark-to-market); the reserve is told by a ledger note
  position split   --position FILE --leg N --amount KAS --prices FILE [--t0 DAA]   one position becomes two
  position hand-over --position FILE --to KEY [--price KAS]   the user's side goes to another key at once, both
                   signing; the newcomer pays --price
  position merge   --position FILE --with FILE --reserve FILE [--net] [--with FILE ...] [--wait-for 60]
                   two positions of one user under one reserve become one (legs side by side, coins summed). --net:
                   one after another, and after each merge the legs of one market and direction netted, a
                   transaction each, by the user's own key (docs 15.25)
  position pay-owed --position FILE --amount KAS   anyone pays what the position owes its reserve (an IOU)
  Every statement is of a time of the members' price grid, a multiple of 100 DAA (a --t0 off it is refused);
    with --feed-log FILE and no --t0 and no --prices it is of the feed's last reading on the grid (as `tools/feed
    --tick` writes them; docs 15.23; one older than the max delay less 60 DAA is passed over for the next; with a
    node, a newest reading more than 80 DAA old is waited past, two of the feed's intervals at the most, then refused;
    --no-wait refuses it at once). A reserve-backed position's own kinds are stated by its side A; a liquidation and a
    hand-over by side A or side B, the reserve's owner; a withdrawal from the reserve by its owner; a call by anyone.

Legs
  leg open         --position FILE --reserve FILE --seed FILE --market M.json --direction long|short --units N
                   --price KAS --prices FILE [--t0 DAA] [--more KAS] [--fee-bps N | --fee-a-unit KAS]
                   [--fee-until DAA | --fee-days N] [--reserve-prices P1,P2,P3,P4]
                   [--kind call|put --side held|written --expiry DAA --strike KAS --premium KAS]
                   a leg is opened (stated, signed by the reserve's holder too, then the reserve applies it); the fee is
                   a holding fee a day the side in the position pays the side behind the reserve, below 0 paid to it
                   (docs/DESIGN-SWITCHES.md, B.5): --fee-bps N turned to a unit's at the entry, rounded toward 0 (-50 to
                   50), --fee-a-unit KAS exactly; it ends at --fee-until DAA or --fee-days N after the entry (30, the
                   most). Where the reserve pays it, the reserve's equity less every bound is held to its requirement
                   at --reserve-prices (one a row; the leg's market at its entry where not given)
  leg cancel       --position FILE   anyone undoes a leg opening that ended (answered wrong, or lapsed)
  leg close        --position FILE --side a|b --leg N --prices FILE [--t0 DAA]   a leg closes at a price (stated;
                   anyone may dispute it within the dispute period); of a position no reserve backs
  leg net          --position FILE --legs I,J   two legs of one market and direction made one, by the user's key
  leg expire       --position FILE --reserve FILE --leg N   anyone ends an option leg whose expiry's price is in
                   the reserve's ledger
  leg token-in     --position FILE --tokens FILE --amount N --disc BPS --scale N --price-max KAS   tokens as margin
  leg token-out    --position FILE --leg N --prices FILE [--t0 DAA]   the token leg leaves: its vault note is the user's
  leg token-sold   --position FILE --leg N [--amount KAS] --prices FILE [--t0 DAA]   the token leg is sold in a
                   liquidation: the funder pays and has the vault note
  leg vault-pay    --vault FILE --vault-note FILE --tokens FILE [--position FILE --leg N]   anyone pays a vault note
                   out of its vault

Statements (a change one side makes alone, with a bond; applied unless disputed within the dispute period)
  statement apply  --statement FILE [--reserve FILE]   anyone, once it stood its dispute period undisputed
  statement dispute --statement FILE (--point N | --prices FILE)   a bond as large as the stater's
  statement answer --statement FILE [--at N] [--price-note FILE --seed SEED --node URL]   the row itself, or a price
                   with the citation of a price note
  statement lapse  --statement FILE   a disputed point nobody answered within the dispute period
  statement void   --statement FILE   a statement that landed outside its max delay: the object again; half the
                   bond to the funder and half burned, but on a bilateral position landed late (and before its
                   stater may state again) 0.1 KAS to the funder, a quarter of the rest to the other side's
                   margin in the position, the rest back to the stater
  statement dismiss --statement FILE   a dispute that came too late: the statement stands again
  statement kill   --statement FILE [--tx FILE] [--daa DAA] [--force]   a statement sent that has not landed by its
                   time and max delay: a coin of its funding spent back to the funder, so that nobody lands it late
                   (void against its stater); refused before that time unless --force
  statement end-by-note --statement FILE --ledger-note FILE   a withdrawal from a reserve ended by a ledger note that
                   landed before it and is not applied: the stater's bond is lost, half of it to the funder

Offers and bids (the book)
  offer place      --position FILE --price KAS | --unit-price KAS [--offer-coins 5]   the position offered for a price
  offer take       --position FILE --offer FILE --reserve FILE [--units N]   whoever pays takes it (or a part of it)
  offer cancel     --offer FILE   its user ends it: what it held returns
  offer sweep      --dir DIR --reserve FILE --market M.json --price KAS --take-max KAS [--spread-bps 100]
                   offers worth taking at that price, taken into the funder's own holding: the reserve's holder's own
                   tool, with its own key (not an Executor's act)
  bid place        --reserve FILE --market M.json --direction long|short --price KAS --units N --coins KAS
                   --anchor FILE | --registry R-tx.json [--coins-a-unit KAS] [--floor-a-unit KAS]
                   [--fee-bps N | --fee-a-unit KAS] [--fee-days N]   coins that wait to take one side of a position at
                   a price; a leg with a fee is taken where the fee its taker pays is at most --fee-bps N (turned to a
                   unit's at the bid's price, rounded toward 0; below 0, the least it is paid) or --fee-a-unit KAS;
                   none: a leg with no fee, or one whose fee is paid to its taker
  bid hit          --position FILE --bid FILE [--units N]   the position's user sells it (or a part) into the bid
  bid hit          --position FILE --offer FILE --bid FILE   the user of an offered position sells it into the bid,
                   paid what the bid pays
  bid match        --position FILE --offer FILE --bid FILE   anyone: an offered position and a bid that pays what it
                   asks; the user is paid what it asked, the sender a keeper fee at the most (docs 15.24)
  bid cancel       --bid FILE   its owner ends it

Reserves (a reserve is one output that holds a margin for many reserve-backed positions; its holder signs each leg opening)
  reserve open     --market1 M.json --held KAS --lib GENESIS-tx.json --registry R-tx.json [--anchor FILE]
                   [--dispute-period N] [--bond-bps N]   a dispute period of 600 DAA at the least: no reserve and no
                   position of less is opened, given a leg or stated on
  reserve deposit  --reserve FILE --amount KAS   its holder adds coins
  reserve withdraw --reserve FILE [--amount KAS | --leave KAS] --prices FILE --t0 DAA   its holder states a withdrawal
  reserve apply-note --reserve FILE --ledger-note FILE [--void]   a ledger note a position wrote, applied by anyone
  reserve call     --reserve FILE --prices FILE --t0 DAA   a reserve below its lower level is called (a margin call)
  reserve call-close --position FILE --call FILE   each position under the call closed at the call's prices
  reserve call-end --reserve FILE --call FILE   a call ended where no row has a unit and every claim is paid
  reserve back     --reserve FILE   a called reserve of a bilateral registry, holding what its claims ask, not called
                   again (anyone)
  reserve row      --reserve FILE --market M.json --expiry DAA --kind call|put --strike KAS [--remove [--by expiry|called]]
                   an option series in the reserve's ledger
  reserve expiry   --reserve FILE --market M.json (--price-note FILE --seed SEED | --expiry DAA)   an expiry's price
                   in the ledger (`price write-expiry` writes its note)

The Executor (carries trades and watches statements; it holds no position)
  executor run     --dir DIR --reserve FILE --market M.json --registry R-tx.json --node URL --funder KEY [--submit]
                   [--jobs keep,watch | all | apply,void,lapse,dismiss,notes,expire,liquidate,dispute,answer,match,take]
                   [--every 10] [--rounds N] [--take-max KAS] [--bond-max KAS] [--price KAS | --price-file FILE]
                   [--watch-bps N]   a loop: it reads the chain into DIR and does what is due (docs 15.17, 15.18).
                   keep: applies, voids, lapses and dismisses statements, applies ledger notes, expires options;
                   watch: disputes a statement whose end or row is wrong, or whose price is off the round's, and
                   answers disputed ends and rows at once (a price asks a citation: by hand); liquidate: of the
                   positions whose user or reserve's holder the funder is; take: offers worth taking, taken by the
                   reserve's holder's own key (as `offer sweep`: not an Executor's act). --listen [--resync-daa 600]:
                   one connection, subscribed to the DAA score and to the outputs of the registry's folder and the
                   funder; a round where they change and every N DAA, nothing asked between rounds (in place of
                   --every). The form is read from what is given: --reserve FILE this loop; `--keys` or `--watch-for`
                   (or `--position`, `--statement`) the bilateral form's, below. One process serves one form

Markets
  market create    --committee COMMITTEE.json --feed FEED.txt [--out M.json] [--term-daa N] [--idle-daa N]
                   [--grace-daa N] [--max-delay N] [--fallback-daa N] [--mmr-bps N] [--tolerance-bps N]
                   [--liquidation-fee-bps N] [--keeper-fee-min KAS] [--carrier KAS]   a market of a committee's prices
  market check     --market M.json [--feed FEED.txt]   the wallet's check: the id, the feed text, the bounds, that the
                   market's committee began empty and that its spread leaves the tolerance a margin
  market risk      --reserve FILE --market M.json --committee COMMITTEE.json --price KAS [--dir DIR]   before
                   entering: who prices the market and with what at stake, and what a price moves under the reserve
  market candles   --dir DIR --market M.json [--out DIR] [--now-daa N]   the trades of a folder as candles; each
                   trade of trades.json says whether it is settled (100 DAA deep at --now-daa)

Library, registry, fees
  library create   [--copies 2] [--carrier 10] [--committee ID]   copies of each script under one covenant id. Every
                   operation leaves the oracle fee (0.002 KAS) in the copy it used; with --committee the library has a
                   fee pool for that committee's members
  library copy     --lib GENESIS-tx.json --copy NAME [--count K]   K more copies of a script (8 a transaction; up to
                   200, a transaction after another, with --submit): a script's copies are the operations of it one
                   block takes (docs 15.20)
  library check    --lib GENESIS-tx.json [--registry REGISTRY-tx.json]   whether a genesis wrote the family's scripts
                   (a registry's: anchors) and nothing else
  library status   --lib GENESIS-tx.json [--registry REGISTRY-tx.json] --node URL   the live copies of each script and
                   the registry's anchors at the node this moment (one query)
  registry create  --lib GENESIS-tx.json [--copies 4] [--carrier 5]   anchors under one covenant id: what orders and
                   positions enter through
  registry sync    --dir DIR --lib GENESIS-tx.json --registry REGISTRY-tx.json --node URL [--from-now | --catch-up]
                   [--begin-from DIR] [--only KEY]   the folder DIR brought to the present: the files of what the
                   registry's transactions made are written, and those of what was spent go to DIR/spent. A library
                   of the 94 (or 93, 92 or 89) and its registry of bilateral anchors (`library create --form
                   bilateral`): the copies of its scripts that stand in DIR/scripts, its anchors, and the bilateral
                   objects rebuilt from the chain (orders, positions of a match, a taking or a hand-over, statements,
                   disputes, offered sides), each held to its output's script; a match a trade (DIR/trades.jsonl); a
                   match of a fee book at its clock, the later of its orders' landings as the chain read shows them
                   (an order older than the reading searched for a day on from the other's); no --only;
                   [--market M.json ...]: an order's file gets its terms where a match taught them or a market given,
                   in one of its books, at a dispute period and bond rate known, hashes to them, else it is said as of
                   terms not known here. The
                   chain is followed from DIR/cursor.json as the reference's Indexer follows it: a block a
                   reorganization takes out is undone first (what it wrote to DIR/undone, what it spent back from
                   DIR/spent, its trade's line out) and read again where the new chain accepts it; a reading short
                   of the node's present applies nothing past it; a contradiction or a pruned cursor stops it
                   until --from-now or --begin-from. The node's list is held to the chain read: what landed after
                   the reading and an object spent whose spender is not read yet are owed (OWED lines; read on),
                   never put aside; an object goes to DIR/gone only where its spender is older than the chain read
                   (an ALARM line). The count says how many objects are settled (100 DAA deep) and what is owed
  registry read    --tx FILE --dir DIR [--registry REGISTRY-tx.json]   the folder after one transaction's file
  fees sweep       --lib GENESIS-tx.json --node URL --funder KEY [--copy NAME]   the oracle fees gathered in a copy
                   of a script, to the library's fee pool; the sender keeps a twentieth (its keeper fee)
  fees pay         --lib GENESIS-tx.json --node URL --funder KEY --epoch-table T.json --signed-price FILE...   the fee
                   pool paid to every member by its weight; the sender keeps a twentieth

The committee (signs a price only where a statement is disputed; a quorum of 67 % of the stake makes a price)
  committee create [--epoch-daa N] [--unbonding-daa N] [--min-member-stake KAS] [--quorum-bps N] [--min-total KAS]
                   [--epoch-tables N] [--epoch-table-value KAS] [--from DAA] [--out COMMITTEE.json]   a new, empty
                   committee; COMMITTEE.json holds its id and the facts the id is recomputed from
  committee check  --committee COMMITTEE.json [--object R.json]   the id is that of one empty committee
  committee show   --committee R.json [--daa N | --node URL]   the members, their shares, what it takes to outbid each
  committee roll   --committee R.json [--steps M] [--wait]   anyone: start the epoch that holds the present and write
                   its epoch tables (until someone rolls, no price can be signed)
  committee retire-table --epoch-table T.json   an epoch table a whole epoch after its end; its carrier to the funder
  member join      --committee R.json --genesis COMMITTEE.json --member I --amount KAS [--owner KEY|HEX|ADDR]   an
                   empty place, or that of the least-staked member of a full table for a twentieth more than its
                   stake; the member signs from the next roll (--unchecked: without the genesis facts)
  member top-up    --committee R.json --genesis COMMITTEE.json --member I --amount KAS   at least 1 KAS
  member leave     --committee R.json --member I   the stake becomes an unbonding stake, released after the epoch
  member withdraw  --exit E.json   anyone: a released unbonding stake to its key
  member run       --market M.json --key MEMBER (--price-file F | --price-cmd CMD | --price P) --node URL [--dir DIR]
                   [--grid DAA] [--count N | --once] [--sync-secs S] [--keep N]   a member signs unattended: every
                   grid time (default 100 DAA) the feed's price; members on one grid sign the same times
  member forfeit   --committee R.json [--member I] --signed-price A.json --signed-price B.json   anyone: a member
                   that signed two prices for one time is slashed; a tenth to the sender
  member forfeit   --exit E.json --signed-price A.json --signed-price B.json   the same, of an unbonding stake
  price sign       --market M.json --price P (--t0 DAA | --node URL) --key MEMBER [--out FILE]   one signed price; a
                   second price for one time is refused (it is proof against the member)
  price check      --market M.json --epoch-table T.json --signed-price FILE... [--t0 DAA]   the price a set attests
  price write      --statement FILE [--market M.json] [--leg N] --epoch-table1 T.json --signed-price1 F...
                   a price note: the committee's price at the statement's time, written once (`statement answer`
                   cites it)
  price cite       --price-note FILE   a citation of a price note and nothing else
  price reclaim    --price-note FILE   what the price note holds returns to its writer's key
  price write-expiry --reserve FILE --market M.json --epoch-table1 T.json --signed-price1 F... [--t0 DAA]   the price
                   note of an option's expiry (`reserve expiry` takes it)
  charge create    (--committee R.json [--member I] | --exit E.json) --signed-price T.json [--pay-to KEY|HEX|ADDR]
                   anyone, with the committee's bond: the key signed a FALSE price (the judge decides)
  charge stake     --committee COMMITTEE.json --value KAS [--owner KEY|HEX|ADDR]   a stake of the committee's judge
  charge contest   --charge C.json --stake ST.json [--base KAS]   judge stake on NO (the signed price is false)
  charge answer    --dispute D.json --charge C.json --side yes|no --stake ST.json... (--committee R.json [--member I]
                   | --exit E.json) [--before HEX --later ID,ID]   judge stake joins the trailing side
  charge decide    --charge C.json --dispute D.json   after the round: the verdict reaches the charge
  charge settle    --charge C.json (--committee R.json [--member I] | --exit E.json) [--before HEX --later ID,ID]
  charge hold-witness --ids ID,ID,... --of ID   `--before` and `--later` of one of a held stake's charges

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
market's scale (or <n>s for base units). Object files are written by every builder (--out-dir, default ./kpf-out).
";

/// The earlier families, under `kpf legacy`: their commands, flags and words as they were (fixed only where the
/// help named a flag the parser refuses, or where the replace of 22 November broke a sentence: the naming audit,
/// docs/NAMING-AUDIT.md 3.6).
pub const LEGACY_HELP: &str = include_str!("legacy_help.txt");

/// Every command of the main help (`kpf <object> <verb>`, or alone). Nothing else is dispatched: the help's test
/// holds the help and this list to each other, and each name here to a command that takes the flags its line names.
pub const COMMANDS: &[&str] = &[
    "buy", "sell", "book", "show", "help",
    "position open", "position deposit", "position withdraw", "position close", "position liquidate", "position mark",
    "position split", "position hand-over", "position merge", "position pay-owed",
    "leg open", "leg cancel", "leg close", "leg net", "leg expire", "leg token-in", "leg token-out", "leg token-sold",
    "leg vault-pay",
    "statement apply", "statement dispute", "statement answer", "statement lapse", "statement void", "statement dismiss",
    "statement end-by-note", "statement kill",
    "offer place", "offer take", "offer cancel", "offer sweep", "bid place", "bid hit", "bid match", "bid cancel",
    "reserve open", "reserve deposit", "reserve withdraw", "reserve apply-note", "reserve call", "reserve call-close",
    "reserve call-end", "reserve back", "reserve row", "reserve expiry",
    "executor run",
    "market create", "market check", "market risk", "market candles",
    "library create", "library copy", "library check", "library status",
    "registry create", "registry sync", "registry read", "fees sweep", "fees pay",
    "committee create", "committee check", "committee show", "committee roll", "committee retire-table",
    "member join", "member top-up", "member leave", "member withdraw", "member run", "member forfeit",
    "price sign", "price check", "price write", "price cite", "price reclaim", "price write-expiry",
    "charge create", "charge stake", "charge contest", "charge answer", "charge decide", "charge settle",
    "charge hold-witness",
    "key create", "key address", "key sign", "key coins", "key send",
    "node utxos", "node status", "node daa", "node verify", "node submit", "node call", "node probe-seq-commit",
    "node probe-cite",
    "order place", "order match", "order cancel", "order refund", "offer refund",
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

/// The two forms of a position, as its file says.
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
/// (docs/NAMING-AUDIT.md 10.4).
fn form_of(a: &Args, flag: &str) -> Result<Form, String> {
    if let Some(f) = FORM_HINT.with(|c| c.get()) {
        return Ok(f);
    }
    let path = a.need(flag)?;
    let v = files::read_json(path)?;
    Ok(if v.get("bilateral").is_some() { Form::Bilateral } else { Form::ReserveBacked })
}

/// The commands of the book and of a position at will, each one transaction: sent again where the node refused the
/// transaction for an output another transaction spent (docs 15.20).
const AGAIN: [&str; 14] = ["buy", "sell", "offer place", "offer take", "offer cancel", "bid place", "bid hit", "bid cancel", "bid match", "position hand-over", "leg net", "position deposit", "library copy", "fees sweep"];

/// Runs one invocation (without the program name); prints to stdout.
pub fn run(argv: &[String]) -> Result<(), String> {
    if argv.first().is_some_and(|c| c == "shell") {
        return shell(&argv[1..]);
    }
    let a = Args::parse(argv)?;
    // (A copy of a script is one output, spent once a block, and two commands that look at one moment may take
    // the same one. A command that found its copy at the node finds another: three times at the most. One given
    // its copy as a file is not sent again: its files are what it was told.)
    // (`library copy` of more copies than a transaction writes sends several and tries each again itself: the whole
    // of it again would write what it wrote twice.)
    let several = a.command == "library copy" && a.get("count").and_then(|c| c.parse::<i64>().ok()).is_some_and(|c| c > 8);
    let again = a.has("submit") && a.has("node") && !a.has("script") && !several && AGAIN.contains(&a.command.as_str());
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

fn run_one(a: &Args) -> Result<(), String> {
    if a.has("help") || a.command.is_empty() || a.command == "help" {
        print!("{HELP}");
        print!("{}", bilateral_cmds::HELP);
        print!("{}", either_cmds::HELP);
        return Ok(());
    }
    let cmd = a.command.as_str();
    if let Some(name) = cmd.strip_prefix("legacy ") {
        return legacy(a, name);
    }
    if cmd == "legacy" {
        return Err("kpf legacy COMMAND: `kpf legacy help` lists the earlier families' commands".into());
    }
    if !COMMANDS.contains(&cmd) {
        return Err(if args::OBJECTS.contains(&cmd) {
            format!("`kpf {cmd}` needs a verb (try `kpf help`)")
        } else {
            format!("unknown command `{cmd}` (try `kpf help`)")
        });
    }
    // (A file of a position with a side behind a reserve, and its orders, reserves and notes: the first piece of
    // docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9.)
    if let Some(r) = either_cmds::route(cmd, a) {
        return r;
    }
    match cmd {
        // The one entrance (docs/DESIGN-SWITCHES.md, Part A): `--reserve FILE` a reserve-backed position under that
        // reserve; without it a bilateral position.
        "buy" | "sell" if a.has("reserve") => {
            // (`--into FILE`: what the order was handed is then merged into the user's own position: docs 15.25.)
            let since = std::time::SystemTime::now();
            reserve_cmds::trade_cmd(a, cmd == "buy")?;
            reserve_cmds::into_after(a, since)
        }
        "buy" | "sell" => bilateral_cmds::trade_cmd(a, cmd == "buy"),
        // (One book of both forms; `--form` narrows.)
        "book" => entrance::book_cmd(a),
        "show" => match form_of(a, "object")? {
            Form::ReserveBacked => reserve_cmds::show_cmd(a),
            Form::Bilateral => bilateral_cmds::show_cmd(a),
        },

        // Positions: the form is read from the file.
        "position open" => reserve_cmds::open_cmd(a),
        "position deposit" => match form_of(a, "position")? {
            Form::ReserveBacked => reserve_cmds::deposit_cmd(a),
            Form::Bilateral => bilateral_cmds::deposit_cmd(a),
        },
        "position withdraw" => match form_of(a, "position")? {
            Form::ReserveBacked => reserve_cmds::withdraw_cmd(a),
            Form::Bilateral => bilateral_cmds::state_cmd(a, kpf_protocol::bilateral::KIND_POSITION_WITHDRAW),
        },
        "position close" => match form_of(a, "position")? {
            Form::ReserveBacked => reserve_cmds::close_cmd(a),
            // (`--both`: both sides sign an end with no price.)
            Form::Bilateral if a.has("both") => bilateral_cmds::close_cmd(&without(a, "both")),
            Form::Bilateral => bilateral_cmds::state_cmd(a, kpf_protocol::bilateral::KIND_POSITION_CLOSE),
        },
        "position liquidate" => match form_of(a, "position")? {
            Form::ReserveBacked => reserve_cmds::liquidate_cmd(a),
            Form::Bilateral => bilateral_cmds::state_cmd(a, kpf_protocol::bilateral::KIND_POSITION_LIQUIDATE),
        },
        "position mark" => reserve_cmds::kind_cmd(a, "position mark"),
        "position split" => reserve_cmds::kind_cmd(a, "position split"),
        "position hand-over" => match form_of(a, "position")? {
            Form::ReserveBacked => reserve_cmds::hand_over_cmd(a),
            Form::Bilateral => bilateral_cmds::hand_over_cmd(a),
        },
        "position merge" => match form_of(a, "position")? {
            // (`--net`: one merge after another, the legs of one market netted after each, by the user's key.)
            Form::ReserveBacked if a.has("net") => reserve_cmds::merge_net_cmd(&without(a, "net")),
            Form::ReserveBacked => reserve_cmds::merge_cmd(a),
            Form::Bilateral => bilateral_cmds::merge_cmd(a),
        },
        "position pay-owed" => reserve_cmds::pay_owed_cmd(a),

        "leg open" => reserve_cmds::leg_open_cmd(a),
        "leg cancel" => reserve_cmds::leg_cancel_cmd(a),
        "leg close" => reserve_cmds::leg_close_cmd(a),
        "leg net" => match form_of(a, "position")? {
            Form::ReserveBacked => reserve_cmds::net_cmd(a),
            Form::Bilateral => bilateral_cmds::net_cmd(a),
        },
        "leg expire" => reserve_cmds::leg_expire_cmd(a),
        "leg token-in" => reserve_cmds::token_in_cmd(a),
        "leg token-out" => reserve_cmds::kind_cmd(a, "leg token-out"),
        "leg token-sold" => reserve_cmds::kind_cmd(a, "leg token-sold"),
        "leg vault-pay" => reserve_cmds::vault_pay_cmd(a),

        // Statements: the form is read from the file.
        "statement apply" | "statement dispute" | "statement answer" | "statement lapse" | "statement void" | "statement dismiss" => match form_of(a, "statement")? {
            Form::ReserveBacked => match cmd {
                "statement apply" => reserve_cmds::apply_cmd(a),
                "statement dispute" => reserve_cmds::dispute_cmd(a),
                "statement answer" => reserve_cmds::answer_cmd(a),
                "statement lapse" => reserve_cmds::lapse_cmd(a),
                "statement void" => reserve_cmds::void_cmd(a),
                _ => reserve_cmds::dismiss_cmd(a),
            },
            Form::Bilateral => match cmd {
                "statement apply" => bilateral_cmds::apply_cmd(a),
                "statement dispute" => bilateral_cmds::dispute_cmd(a),
                "statement answer" => bilateral_cmds::answer_cmd(a),
                "statement lapse" => bilateral_cmds::lapse_cmd(a, false),
                "statement void" => bilateral_cmds::void_cmd(a),
                _ => bilateral_cmds::lapse_cmd(a, true),
            },
        },
        "statement end-by-note" => reserve_cmds::end_by_note_cmd(a),
        "statement kill" => {
            // (The flags first: the help's test stops here, before a file is read.)
            ocmds::only(a, &["statement", "tx", "force", "daa"])?;
            let net = cmds::network(a)?;
            let deadline = match form_of(a, "statement")? {
                Form::ReserveBacked => reserve_cmds::statement_deadline(a, net)?,
                Form::Bilateral => bilateral_cmds::statement_deadline(a.need("statement")?, net)?,
            };
            ocmds::kill_cmd(a, deadline)
        }

        "order place" => bilateral_cmds::place_cmd(a),
        "order match" => bilateral_cmds::match_cmd(a),
        "order cancel" => bilateral_cmds::cancel_cmd(a, true),
        "order refund" => bilateral_cmds::cancel_cmd(a, false),

        // Offers: the form is read from the file (`--position` of a placement, `--offer` of the rest).
        "offer place" => match form_of(a, "position")? {
            Form::ReserveBacked => reserve_cmds::offer_place_cmd(a),
            Form::Bilateral => bilateral_cmds::offer_place_cmd(a),
        },
        "offer take" => match form_of(a, "offer")? {
            Form::ReserveBacked => reserve_cmds::offer_take_cmd(a),
            Form::Bilateral => bilateral_cmds::offer_take_cmd(a),
        },
        "offer cancel" => match form_of(a, "offer")? {
            Form::ReserveBacked => reserve_cmds::offer_cancel_cmd(a),
            Form::Bilateral => bilateral_cmds::offer_end_cmd(a, true),
        },
        "offer refund" => bilateral_cmds::offer_end_cmd(a, false),
        "offer sweep" => reserve_cmds::offer_sweep_cmd(a),
        "bid place" => reserve_cmds::bid_place_cmd(a),
        // (With `--offer`: the offered position is sold into the bid by its user; without, a position.)
        "bid hit" if a.has("offer") => reserve_cmds::match_cmd(a),
        "bid hit" => reserve_cmds::bid_hit_cmd(a),
        "bid match" => reserve_cmds::match_cmd(a),
        "bid cancel" => reserve_cmds::bid_cancel_cmd(a),

        "reserve open" => reserve_cmds::reserve_open_cmd(a),
        "reserve deposit" => reserve_cmds::reserve_deposit_cmd(a),
        "reserve withdraw" => reserve_cmds::reserve_withdraw_cmd(a),
        "reserve apply-note" => reserve_cmds::reserve_apply_note_cmd(a),
        "reserve call" => reserve_cmds::reserve_call_cmd(a),
        "reserve call-close" => reserve_cmds::call_close_cmd(a),
        "reserve call-end" => reserve_cmds::reserve_call_end_cmd(a),
        "reserve back" => crate::ocmds::only(a, &["reserve", "script"]).and(Err("`reserve back` is of a reserve of a bilateral registry: --reserve FILE of that form".into())),
        "reserve row" => reserve_cmds::reserve_row_cmd(a),
        "reserve expiry" => reserve_cmds::reserve_expiry_cmd(a),

        "executor run" => executor_run(a),

        "market create" => ccmds::market_cmd(a),
        "market check" => ccmds::check_cmd(a),
        "market risk" => reserve_cmds::market_risk_cmd(a),
        "market candles" => reserve_cmds::candles_cmd(a),

        "library create" if a.get("form") == Some("bilateral") => bilateral_cmds::lib_cmd(&without(a, "form")),
        "library create" if a.has("form") => Err("--form is bilateral, or left out".into()),
        "library create" => tcmds::lib_create_cmd(a),
        "library copy" => tcmds::lib_copy_cmd(a),
        "library check" => tcmds::lib_check_cmd(a),
        "library status" => tcmds::lib_status_cmd(a),
        "registry create" => tcmds::registry_create_cmd(a),
        "registry sync" => xcmds::registry_sync_cmd(a),
        "registry read" => reserve_cmds::registry_read_cmd(a),
        "fees sweep" => tcmds::fee_sweep_cmd(a),
        "fees pay" => tcmds::fee_pay_cmd(a),

        "committee create" => ccmds::committee_create_cmd(a),
        "committee check" => ccmds::committee_check_cmd(a),
        "committee show" => ccmds::committee_show_cmd(a),
        "committee roll" => ccmds::committee_roll_cmd(a),
        "committee retire-table" => ccmds::epoch_table_retire_cmd(a),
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
        "price cite" => ncmds::note_cite_cmd(a),
        "price reclaim" => ncmds::note_reclaim_cmd(a),
        "price write-expiry" => reserve_cmds::price_write_expiry_cmd(a),
        "charge create" => ccmds::charge_cmd(a),
        "charge stake" => ccmds::judge_stake_cmd(a),
        "charge contest" => ccmds::charge_contest_cmd(a),
        "charge answer" => ccmds::charge_answer_cmd(a),
        "charge decide" => ccmds::charge_decide_cmd(a),
        "charge settle" => ccmds::charge_settle_cmd(a),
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

/// `executor run` (docs/DESIGN-SWITCHES.md, A.4): a reserve's folder (`--reserve FILE`) is the reserve-backed loop; the
/// keys' positions (`--keys`, `--watch-for`) or one file (`--position`, `--statement`, whose form is read from it) the
/// bilateral. Both forms in one process are not built: two are run.
fn executor_run(a: &Args) -> Result<(), String> {
    let hint = FORM_HINT.with(|c| c.get());
    let bilateral = ["keys", "watch-for", "position", "statement"].iter().any(|f| a.has(f));
    if bilateral && a.has("reserve") {
        return Err("REFUSED: one `executor run` serves one form: --reserve FILE the reserve-backed duties of a reserve's folder, --keys or --watch-for (or --position, --statement) the bilateral ones. One round over both forms is not built (docs/DESIGN-SWITCHES.md, \"As built, Part A\"): run one of each".into());
    }
    if a.has("reserve") || hint == Some(Form::ReserveBacked) {
        return reserve_cmds::executor_run_cmd(a);
    }
    if hint.is_none() {
        for flag in ["position", "statement"] {
            if a.has(flag) && form_of(a, flag)? == Form::ReserveBacked {
                return Err(format!("--{flag} is a file of a reserve-backed position: its statements are kept and watched by the reserve's loop (`executor run --dir DIR --reserve FILE ...`)"));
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
        Some(_) => return reserve_cmds::cosign_cmd(a, &serde_json::Value::Null),
        None => {}
    }
    match a.get("tx").map(files::read_json) {
        Some(Ok(v)) if v["format"].as_str() == Some(tcmds::THIN_PARTIAL) => tcmds::cosign_cmd(a, &v),
        Some(Ok(v)) if v["format"].as_str() == Some(reserve_cmds::POSITION_PARTIAL) => reserve_cmds::cosign_cmd(a, &v),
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
