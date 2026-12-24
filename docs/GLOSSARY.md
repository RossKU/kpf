# Glossary

The words of KPF, one page: who acts, what each thing is called, and what the old words were. The decision and its
evidence are `NAMING-AUDIT.md` (sections 2, 8 and 9); this page is what a newcomer and a reader of the records keep
open.

**The founder's summary:** "with the reserve or without, with a fee or without, are the only switches in code;
active and passive are ways of running, not things in code; so the parties are three: participants, Executors, the
committee."

**The three kinds of position** (the founder's decision of 7 December 2026, `docs/PRINCIPLES.md`): both margins in the
position (a bilateral position of 183 bytes); one side in the position and one behind its own reserve; both sides
behind their own reserves (these two a position of 249 bytes, in three cells: A behind, B behind, both). One binary
and one entrance serve them (`buy`, `sell`, `book` and `show`; `--reserve MY-RESERVE.json` is my side behind my
own reserve, none is my side in the position; no `--fee-bps` is no fee: `DESIGN-SWITCHES.md`, Part A). They stand in
one library and its registry: `library create --form bilateral` writes its 132 scripts (one a call of the sources of
`contracts/`: `DESIGN-SPLIT.md`) and a bilateral registry, which has no
fee pool. A holding fee is built on both, on **one book a market** (`DESIGN-ONE-BOOK.md`, 8 December 2026): every order
carries its own fee number, what its side pays a day (500 bp at the most); the order that landed first rests and its number is the fee
written (0: a position of no fee); a position with a fee is merged and netted, and a reserve that pays a fee holds
thirty days of it. The fee books of `DESIGN-SWITCHES.md` B.2 (b) are no more.

**The 171-byte family is legacy.** A position of 171 bytes (side A always in the position, side B always behind a
reserve: the reserve-backed position), its reserve, ledger notes, IOUs, vault notes, bids and offers, calls,
options, token legs, marks and parts, its default library (`library create` with no form) and its registry moved to
`contracts/legacy/` on 7 December 2026 by the founder's decision, ahead of porting its features to the 249 form. Its
words below are kept for the records and marked "(legacy)"; every command and flag of it answers one REFUSED line.
The library of the live forms writes none of the family's scripts since 8 December 2026.

## The roles

| Party | Japanese | What it does | What it stakes | What it earns |
|---|---|---|---|---|
| **participant** (in prose: "user"; in a position: side A or side B) | 利用者 | Places orders, holds positions, states its own changes, disputes or answers statements on its own positions | Its margin: in each position (isolated), or behind in its own reserve (cross) | Its gains, at most the other side's margin |
| **Executor** (jobs: matcher, keeper, watcher, fronter; "carry" in prose) | 執行者 | Carries trades and watches statements: matches orders, applies statements that stood, voids late ones, refunds expired orders, applies ledger notes; disputes wrong statements and answers disputes; fronts a winner's maturing claim. **Holds no position** | Dispute bonds and fronting coins | Tips, keeper fees, half of a wrong statement's bond, the fronting discount |
| **committee**; one staked signer is a **member** | 委員会；メンバー | Signs a price only where a statement is disputed; a quorum (67 % of the weight) makes a price | Member stake | The oracle fee, from the fee pool, by weight |
| **judge** (a mechanism, not a party) | 審判 | Decides a charge that a member signed a false price, with judge stake on two sides | Judge stakers' stake | The losing side's stake |

A participant that keeps its side behind a **reserve** of its own is **the reserve's owner** (in the 171 family's
records, its holder, cross on its side of each reserve-backed position), whatever way it runs the reserve (choosing its own legs and their time, or entering what comes at terms it
sets, each entry's price and holding fee agreed by both sides). Nothing in the scripts tells those ways apart, and no word names
them: every reserve's holder signs each entry itself today, and a reserve that takes entries by rule is research. A
participant that takes what another offered or left resting is **a taker**. The **operator** runs an Executor; the
**funder** is the key that pays and sends a transaction.

## The words

| Word | Japanese | For a newcomer |
|---|---|---|
| **position** | ポジション | One output between two sides: up to six legs and each side's margin, closed and liquidated as a whole |
| **bilateral position** | 相対ポジション | Both sides isolated: two participants, each posting its own margin |
| **reserve-backed position** (legacy) | 片側がリザーブのポジション（旧） | The 171-byte family's position: side A always in the position, side B always behind a reserve; moved to `contracts/legacy/` on 7 December 2026. A side behind its own reserve is now a side of a position of 249 bytes |
| **switch a side**, **position of 249 bytes** | 側ごとに証拠金の置き方を選べるポジション | The form of a side behind its own reserve: each side keeps its margin in the position or behind a reserve of its own, in three cells (A behind, B behind, both); one to six legs, of up to four markets. Its scripts are named in "The scripts" below |
| **in the position** / **behind** (a reserve) | ポジションの中／リザーブで支える側 | Where a side keeps its margin, its own choice: in the position, or behind it in a reserve of its own. In the records the same two places are **isolated** and **cross** |
| **leg** | レッグ | A market's size, direction and entry price inside a position |
| **side** (A or B) | サイド | One key, its margin and its cooldown |
| **direction** | 方向 | Long or short: whether a leg gains when the price rises |
| **isolated** / **cross** | 分離／クロス | A side's margin in the position / in its own reserve, behind all the sides it keeps there |
| **reserve** | リザーブ | One output that holds its owner's margin for every side it keeps behind it (of the 249 form: `KpfResOpenBilateral`; the 171 family's, with a ledger, a requirement and a payout limit, is legacy) |
| **ledger** | 台帳 | The reserve's rows per market: net units, gross and basis |
| **ledger note** | 台帳ノート | A small object a position writes under its reserve's id (a leg entered or left, a deposit, a debt); anyone applies it (`reserve apply-note`) |
| **IOU** (legacy) | 未払い証 | The 171 family's ledger note of what the reserve owes beyond what it held or its payout limit allowed |
| **vault note** (legacy) | 保管ノート | The 171 family's note of tokens that left a position or were sold; its vault pays it |
| **order** | 注文 | Coins and terms that wait to be matched into a bilateral position |
| **offer** / **bid** | 売り提示／買い提示 | A side offered for a price / coins that wait to take a side at a price (a bid is the 171 family's alone: legacy) |
| **book** | 板 | The orders, offers and bids of one market, best first |
| **place**, **match**, **partial fill**, **cancel**, **refund**, **take**, **hit** | 発注、約定、一部約定、取消、返却、取る、ヒット | Put an order on the book; crossing orders become a position; part of an order matched; the owner removes it; anyone ends it after its expiry; buy an offer; sell a held side into a bid |
| **min fill** | 最小約定量 | The least a match may take of an order, but for the last part |
| **tip** | チップ | What the order's owner pays whoever matches or refunds it |
| **open**, **open a leg**, **deposit**, **withdraw** | 開設、レッグを建てる、入金、引き出し | A position with no leg; a leg enters; coins in; coins out down to the withdrawal floor (stated) |
| **mark** (legacy) | 値洗い | The 171 family's: the entry moves to a price and the gain becomes margin. The mark of an order of tag 26 or 32 (its direction 10 more) is another word: it lets its position merge across markets |
| **close**, **close by both** | 決済、合意決済 | One side ends it alone at a stated price; both sides sign an end with no price |
| **liquidate** (a **partial liquidation**: one leg) | 清算 | The other side ends a side below its maintenance margin |
| **hand over** | 引き渡し | A side goes to a new key for a price; the side that stays is not asked |
| **merge**, **net**, **split** | 合体、相殺、分割 | Two positions of the same two parties become one (of the 249 form, with the same two reserves); two legs of one market offset or combine (of the 249 form, two of opposite directions are set off by the smaller's size); one position becomes two (the 171 family's alone: legacy). The participant's own loop merges and nets on its own by default (jobs `merge` and `net`), a delegate's only where named. `novate` is not a live word: it is the frozen thin family's (`KpfTNovate`, `kpf legacy pos-novate`) |
| **statement** (by a **stater**) | 申告（申告者） | A change one side makes alone, with a bond, applied unless disputed within the dispute period |
| **dispute**, **point**, **answer** | 異議、争点、回答 | A challenge with a bond as large as the stater's; the place disputed; the row itself, or a citation of the price |
| **apply**, **lapse**, **dismiss**, **void**, **kill** | 適用、失効、却下、無効、取り下げ | A statement that stood is applied; a point nobody answered lapses; a late dispute is dismissed; a statement that landed outside its time is void; a statement sent that has not landed by its time is killed by its own tool (a coin of its funding spent back, so that it never lands) |
| **fallback close** | フォールバック決済 | The committee silent for a long while: the position settles at its last signed price |
| **call**, **call close** | コール、コール決済 | Of the 171 family (legacy): a reserve below its lower level; each position under it closed at the call's prices. Of the 249 form: a reserve is **called** by the note it cannot pay, and each position it backs is closed one by one at its own price (by either side or, once the reserve is called, by anyone); no price is said for a whole reserve, and `reserve call`, `call-close` and `call-end` are refused of this form |
| **claim**, **share** | | Of a reserve of the 249 form that cannot pay in full: a **claim** is what a note it cannot pay asks, owed to a key or to another reserve; each claim is paid one **share** of all the reserve held, never first come, a part below a note's least is swept, and the last claim ends the call |
| **back** | | `reserve back`: anyone brings back a called reserve that holds what its claims are owed and its floors: when it was called is written, and 3,600 DAA later every claim counts whole; not called again where no share was paid |
| **payout limit**, **requirement**, **gate** | 払い出し上限、必要額、関門 | The most a reserve pays at once and an hour; what it must hold; the check on every entry |
| **dispute period**, **max delay**, **statement life** | 異議期間、最大遅延、申告の寿命 | The time to dispute (600 DAA at the least); how late a statement may land; the two together |
| **price grid**, **grid time** | 価格グリッド | The times members sign at (multiples of 100 DAA) |
| **position cooldown**, **side cooldown** | ポジションの待機時刻、サイドの待機時刻 | Before it, nothing at will happens to the position / the side states nothing and is not handed over |
| **expiry** | 期限／満期 | When an order may be refunded / an option's last day |
| **rest**, **open time**, **quiet** (the exposure rule) | | Of the 249 form (`RESEARCH-RESERVE-EXPOSURE.md`): an order behind a reserve shows its terms whole when placed and may be taken only 600 DAA (a minute) after it landed, by anyone, at its own limit (its **rest**; an order written again, a part filled or a new price, rests again); where it has an expiry it stays takeable 600 DAA more (its **open time**); a take spends the reserve only where the reserve's output stood 20 DAA (its **quiet**: no owner steers the race by spending it just before). A side in the position waits for nothing. A price far from the market goes to whoever takes it first; the loop of a side facing the reserve takes it (job `take`, within `--take-budget`) |
| **epoch** | エポック | The committee's period |
| **margin**, **maintenance margin** | 証拠金、維持証拠金 | Coins that back a side; below the maintenance margin a side may be liquidated |
| **counter margin**, **margin cap** | 相手に求める証拠金、拘束上限 | What a side must keep at the other side's request (basis points of notional; 0 means maintenance); the most a side accepts |
| **withdrawal floor** | 引き出し下限 | What must stay after a withdrawal |
| **pot** | 証拠金合計 | Both margins of a position together: the most a winner can be paid |
| **notional** | 想定元本 | Size times price |
| **bond**, **stake** | 保証金、ステーク | A statement's or dispute's deposit (never a reserve); a member's or judge staker's deposit |
| **network fee**, **oracle fee**, **fee pool**, **holding fee**, **keeper fee**, **liquidation fee** | ネットワーク手数料、オラクル手数料、手数料プール、保有手数料、キーパー手数料、清算手数料 | The miners'; the committee's per operation (0.002 KAS); where oracle fees gather (the 171 family's default library made with `--committee` had one; the library of the live forms has none); a leg's fee a day, one signed number a unit a day that its two sides agree at its entry; the side it names pays the other (`--fee-bps N`: this side pays its counterparty N basis points of the entry's notional a day, below zero what it is paid; no flag, no fee): built with both margins in the position, paid by either side (a fee book: `DESIGN-SWITCHES.md`, B.9; the 171 family's B.5 is legacy), and on a position of 249 bytes (an order of a fee book, `--fee-bps` on an order of tag 32); the sender's share for upkeep; the liquidator's |
| **carrier** | キャリア | KAS held in an object, returned when it is spent (KOB's word) |
| **auto top-up** | 自動追加証拠金 | The user's own coins, which its tool adds to a position's margin before liquidation |
| **signed price**, **epoch table**, **price note**, **citation** | 署名価格、エポック表、価格ノート、引用 | A member's signature on one price at one time; the members and stakes of one epoch; a signed price written on chain once; proof a block accepted it |
| **feed**, **feed reading**, **tolerance** | フィード、フィードの読み、許容幅 | The outside price source; its price at one grid time; how far a stated price may sit from the committee's |
| **charge**, **verdict**, **unbonding stake** | 告発、裁定、解除中のステーク | The accusation that a member signed a false price; the judge's decision; a member's stake on its way out |
| **library**, **script copy**, **registry**, **anchor**, **object**, **terms** | ライブラリ、スクリプトのコピー、登録簿、アンカー、オブジェクト、条件 | Every script copy under one covenant id; one output of a script; the genesis of anchors orders and positions enter through; one of its entry points; any state output; what two orders must share |
| **cover** | 保証 | A reserve's insurance product: research only, not built |
| **`bilateral`** | | Was the cargo feature of the bilateral form. Since `DESIGN-SWITCHES.md` Part A every build serves both forms (today the three kinds of position; the reserve-backed form is legacy); the name stays an empty feature of `kpf-artifacts` alone, because the pinned bilateral manifest's line "regenerate" names it |

## The commands

`kpf <object> <verb> [--flags]`; `buy`, `sell`, `book`, `show`, `shell` and `help` stand alone; the earlier
families answer under `kpf legacy <their command>` (`kpf legacy help`). The objects: `position`, `leg`,
`statement`, `order`, `offer`, `bid`, `reserve`, `executor`, `market`, `library`, `registry`, `fees`,
`committee`, `member`, `price`, `charge`, `key`, `node`. `kpf help` is held to the dispatcher by
`crates/kpf-cli/tests/help_cli.rs`. The commands of the 171-byte family (`position open`, `mark`, `split` and `pay-owed`, the
`leg` verbs but `leg net`, the `bid` verbs, `offer sweep`, `reserve call`, `call-close`, `call-end`, `row` and `expiry`,
`market risk`, `library copy`, `check` and `status`, `registry create` and `read`, `fees sweep` and `pay`, `price
write-expiry`, `statement end-by-note`, and `library create` with no form) answer one REFUSED line, as every other
command does where it is given a file or a flag of that family (`help_cli.rs`, `the_171_family_is_refused_in_one_line`).

## The scripts

A script's name is `Kpf<Scope><Verb>[Qualifier]` (`NAMING-AUDIT.md` 10). The scopes: `Bi` (a position of two
participants: both margins in it, or with `Behind` a side behind its reserve), `Backed` (a reserve-backed position: the
171 family's, legacy, but `KpfBackedDeposit`, a reserve's addition, which the 249 form takes too), `Res` (a reserve; with
no `Bilateral` the 171 family's, legacy, and its calls `ResCall`), `Order`, `Offer`, `Bid`, `Stmt` (a statement of any form), `Price`, `Lib` and `Fee`. The
qualifiers: `Behind` (a side of a position of 249 bytes is behind a reserve), `LegsBehind` (the same, of several legs),
`Bilateral` (of a bilateral registry: a reserve of the 249 form, as `KpfResOpenBilateral`; or the offer of a bilateral
position, as `KpfOfferPlaceBilateral`), `HoldingFee` and `Fee` (a holding fee), `Called` (of a called reserve), `Many`
(two to six legs), `OneLeg` and `Option`. The Map of `contracts/README.md` names every script once, with its size. The
28 of the 249 form, by what they do:

- **A reserve:** `KpfResOpenBilateral` (opens it through an anchor); `KpfResTakeLeg` (puts a leg, with a holding fee
  or without, and its floor into its ledger after its owner's order's rest and the reserve's quiet; `KpfResTakeHandOver`, a hand-over into a newcomer's reserve, is retired by rebuild D);
  `KpfResApplyLeftBilateral`, `KpfResApplyLeftManyBilateral` and `KpfResApplyLeftFeeBilateral` (apply the ledger note of
  one leg, of several legs, of a leg with a holding fee; a note the reserve cannot pay calls it); `KpfResWithdrawBilateral`
  (its owner withdraws; `back`); `KpfResCallPayBilateral` (a claim of a called reserve is paid as due: its ask, or the level times its floor).
- **Orders** (one book a market, `DESIGN-ONE-BOOK.md`): `KpfOrderPlace` (every order; one behind a reserve shows its
  terms whole), `KpfOrderCancel`, `KpfOrderMatch` (two sides in the position) and `KpfOrderMatchBehind` (a side
  behind, and the firm end of an order that names a reserve); each match writes the resting order's fee.
- **Ends:** `KpfBiStateBehind` and `KpfBiStateLegsBehind` (state a liquidation or a close); `KpfBiAnswerCloseBehind` and
  `KpfBiAnswerCloseLegsBehind` (answer its end); `KpfBiAnswerPriceBehind`, `KpfBiAnswerPriceLegsBehind` and
  `KpfBiAnswerPriceHoldingFeeBehind` (answer a price); `KpfBiCloseBothBehind` and `KpfBiCloseBothLegsBehind` (close by
  both).
- **The position's other operations:** `KpfBiDepositBehind`, `KpfBiMergeBehind`, `KpfBiMergeHoldingFeeBehind`,
  `KpfBiNetBehind`, `KpfBiNetHoldingFeeBehind`, `KpfBiHandOverBehind` and `KpfOfferTakeBehind` (an offered side taken).

## Chosen while renaming

Where the vocabulary did not decide, the choice was made by the audit's order (KOB's word; the approval of
22 November; a CEX user's plain word; a coined word last):

- **An eighteenth object, `market`** (`market create`, `check`, `candles`; `risk` legacy, refused): the market file is neither a
  committee's nor a reserve's, and "market" is KOB's and every exchange's word. `fees` is plural as in section 4.
- **The earlier families under `kpf legacy`**, keeping their own names (`kpf legacy c-trim`): they are frozen, their
  tests are not run, and their words are of their day. The help's flags were corrected to what the parser takes
  (`--window-daa`, `--quiet-daa`, `--account` of `x-*`, `--min-counter-margin`), and `c-account` is dispatched as
  `c-position`, the name its help already gave.
- **One verb for both forms reads the form from the file** (a bilateral object's file holds its state under the key
  `bilateral`; a file of the reserve-backed form, legacy, is refused). Where the two forms' commands took different flags, one was chosen: `position hand-over --price` (was
  `--paid`; on a position of 249 bytes `--paid KAS` stands again, for what a leaver behind is paid into its reserve by
  its note, a leaver in the position having its margin back), `leg net --legs I,J` (was `--leg N --with N`),
  `position merge --position F --with F` (was `--account
  twice). `position merge --net` is the former `acct-gather` (merges, each followed by netting); without it, the
  former `acct-join`. `bid hit` with `--offer` is the former `hit`, without it `bid-fill`. `member forfeit --exit` is
  the former `exit-forfeit`. `key sign` signs every form's partial transaction (it was `cosign` and `two-cosign`).
- **Job names of `executor run --jobs`**: `apply, void, lapse, dismiss, notes, expire` (a keeper's; `--jobs keep`; over bilateral positions the one pass of `--statement FILE` takes `keep` as `apply` alone, and the watch's loop, `executor run --dir DIR --keys K | --watch-for K`, takes `keep`, `watch`, `liquidate`, `merge`, `net`, `offers`, `take`, `exits`, `settle`, `close-both` and `sort`, its `keep` being apply, void, lapse and dismiss: `DESIGN-STEP3-OFFERED.md` 3 and "As built, part B"). **On by default** in the participant's own loop (`--keys`): `keep`, `watch`, `take`, `exits`, `settle`, `merge` and `net`; in a delegate's (`--watch-for`): `keep`, `watch` and `exits`; the rest are named. An explicit `--jobs` list is the whole list: naming none of `merge` and `net` turns them off (`DESIGN-SORT-LIVE.md`, "As built, the merge by default"),
  `dispute, answer` (a watcher's; `--jobs watch`), `liquidate`, `match`, and `take` (KOB's sense: taking an offer).
  `take` and `offer sweep` are the reserve's holder's own tool with its own key, not an Executor's act; moving them
  out of the loop changes behaviour and is left for a later change.
- **Verbs coined where the audit gave none:** `reserve apply-note`, `reserve row`, `reserve expiry`,
  `statement end-by-note` (a withdrawal ended by a ledger note that landed before it), `position pay-owed`,
  `leg expire`, `leg token-in` / `token-out` / `token-sold` / `vault-pay`, `price write` / `cite` / `reclaim` /
  `write-expiry` (price notes), `charge create` / `stake`, `member top-up`, `committee retire-table`,
  `registry read`, `offer sweep` (KOB's `kob order sweep`), `key coins`, `key send`, `node call`, `statement kill`
  (review T35-7: a statement sent that has not landed by its time and max delay, its funding coin spent back),
  `reserve back` (anyone, in two steps 3,600 DAA apart, counts every claim of a called reserve of a bilateral registry
  whole, where it holds what they are owed) and `offer refund` (anyone ends an offered side's note after its expiry: all it
  holds goes back to the leaver but 0.1 KAS, the sender's; `offer cancel` is its leaver's).
- **Flags beyond section 4:** `--reserve` (was `--shard`), `--statement` (`--stated`), `--feed-log` (`--tick-log`),
  `--price-note` / `--ledger-note` (`--note`, by what the note is), `--vault-note` (`--ticket`), `--expiry` (`--day`
  of an option, `--end` of an order), `--offer-coins` (`--note-coins`), `--withdraw-surplus` / `--withdraw-script`,
  `--merge-script`, `--match-min`, `--jobs` (`--do`), and on `market create` `--max-delay`, `--tolerance-bps`,
  `--liquidation-fee-bps`, `--fallback-daa`; on `committee create` `--unbonding-daa`.
- **Flags of step 3, part B** (`DESIGN-STEP3-OFFERED.md`, "As built, part B"): `--fee-max` (the most network fee one
  transaction bound to a time pays; beside `--fee-rate`, as KOB's `--fee-max-tx-kas`); of the watch's loop
  `--watch-for` (a delegate's: the participant's public keys, none of its keys), `--margin-bps` (beyond the tolerance),
  `--coins`, `--reoffer`, `--resume`, `--loop` (its round's seconds), `--rounds`, `--scripts`, `--begin-from`; and
  `--judge-stake` (a judge's stake file, for the committee's line). A **delegate** is an Executor given a
  participant's public keys and folder and no key of its; its watch disputes and answers and never liquidates, offers
  or sets off. After review T35: `--no-wait` (a bilateral statement sent is not waited for until its time, nor killed
  where it has not landed), and `--tx` of `statement kill` (the statement's transaction, where it is not beside its
  file).
- **Listening on one connection** (`DESIGN-STEP3-OFFERED.md`, its section of that name): `--listen` of `executor run`
  (both forms: a round where a watched output, the funder's coins or the registry's outputs change, where the DAA
  score reaches a time the folder waits for, and the slow round) and of `node daa` (the score as the node notifies
  it); `--resync-daa N` (the slow round's period, counted from the last round that read the chain: a third of the
  shortest dispute period watched at the most, 600 DAA where none is shorter, a larger one refused unless `--force`;
  not `--fallback-daa`, which is a market's term); `--every N` of `node daa --listen` (a line `score S` where the
  score passes a multiple of N); `--sync-dir DIR --sync-registry REGISTRY-tx.json` with `--lib` on the watch's loop
  (the folder `registry sync` keeps, on the loop's connection, of a bilateral registry; of a reserve-backed one (legacy) no more:
  what the runs call the **Indexer**, with `market candles`; of a bilateral registry the loop **learns** from it the
  watched keys' new positions, each said "newly watched"); the **slow round** (a round that reads everything again
  where nothing asked one); a **slow poll** (where the node notifies no outputs: the chain read every half slow
  round); a duty **tried again** (a round 5 DAA after one that failed, the pause doubling to 40: not a poll); the
  **load's line** (`node load: N connection(s) opened; ...`, said every twenty rounds and at the end, and written to
  `DIR/node-load.txt` after each round).
- **Flags of the switch a side** (the 249 form: `either_cmds.rs` HELP, `DESIGN-RESERVE-EITHER-SIDE.md`, section 9):
  `--takes-behind` (an order of a side in the position that takes a side behind, tag 32; without it an order is of tag
  26, coins only), `--coins-only` (an order of a side behind faces only a side in the position), `--positions N` (how
  many positions an order of a side behind may make, 1 KAS each; 1 by default), `--market-only` (an order of tag 32
  carries the mark unless this is given, so that its position may merge across markets), `--prices X,Y,...` (one price a
  leg, each its market's at the statement's time, in place of `--price`), `--take` (a copy of the script that takes a
  leg into the reserve's ledger: `KpfResTakeLeg` or `KpfResTakeLegFee`), `--bond-bps` (of
  `reserve open`: the bond rate of its positions, 1,000 by default) and `--paid` (see above). `--forgo` of `reserve
  withdraw` (its owner writes off what claims owe its reserve) is removed by the founder's decision of 7 December 2026
  (`DESIGN-IR-CORRECTIONS.md`, section 7, "Decided"): a reserve's owner may withdraw while claims owe its reserve, and
  nothing an owner signs moves what claims owe it. The removal, and the withdrawal while owed, are decided and being
  built; the command takes `--forgo` until they are.
- **After live run 36** (`LIVE-36.md`, "Corrected after the first part"): a statement with `--feed-log` and a node
  **waits for the feed's next reading** where its newest is more than 80 DAA old (two of the feed's intervals at the
  most, then "is it running?"); `--no-wait` refuses at once, and is taken by the reserve-backed statements too. A
  crossing order of a bilateral `buy` carries an expiry four max delays on.
- **The one entrance** (`DESIGN-SWITCHES.md`, Part A, 3 December 2026): `--reserve FILE` on `buy` and `sell` is the
  first switch (none: a bilateral position); `--fee-bps N` the second, with one meaning wherever it is taken ("this
  side pays its counterparty N basis points of the entry's notional a day", two decimals, turned to a unit's fee and
  rounded down once): on `buy`, `sell` and `order place`, with a reserve or without (the order's fee number on the
  market's one book: `DESIGN-ONE-BOOK.md`); on `leg
  open` and on `bid place` (in place of `--fee-max-a-unit`, turned at the bid's price; `--fee-a-unit KAS` the exact form
  there as on `leg open`) (legacy: both are of the 171-byte family, refused). `--rest` of a bilateral `buy` places what is left as the user's order at the limit.
  `book --form any`, the default, lists the live kinds (`--form reserve-backed` is legacy, refused); `--reserve FILE` may be given more than once. `executor run`
  serves one form a process, read from what it is given.
- **Batch 2, with the next library** (`NAMING-AUDIT.md` 10): every current script's file, contract and entries
  (`KpfTChange` is `KpfStmtState`, `KpfTCStep` is `KpfResCallClose` and its `step` is `close`, `KpfSlot` is
  `KpfObject`, `KpfNote` is `KpfPriceNote`; the table is 10.1), a few of the scripts' parameters (`claimer`,
  `window`, `late`; the bilateral order's fields), the files' kinds and keys (`covered account` is `reserve-backed
  position`, `shard` is `reserve`, the key `two` is `bilateral`, `clearing` is `backed`, `books` is `ledger`), the
  state fields of the Rust, and the builders named after the scripts (`step_end` is `answer_withdraw`). No old kind,
  key or name is read: objects on the earlier libraries are not carried over.
- **Rust:** `Account` is `Position` (the frozen thin family's `Position` became `ThinPosition`), `Two*` is
  `Bilateral*` (`TwoTemplate` is `BilateralTerms`), `Shard*` is `Reserve*`, `Books` is `Ledger`, `Stated` is
  `Statement`, `claimer` is `stater_key`; modules `bilateral`, `bilateral_build`, `bilateral_artifacts`, `backed`
  (was `covered`), `ledger` (`books`), `posobj` (`aobj`), `backed_row` (`crow`); in the command line
  `bilateral_cmds` (`twocmds`) and `reserve_cmds` (`acmds`). The fields of the order and position states changed
  with the scripts' in batch 2 (`way` is `direction`, `limit` is `price`, `ask` is `counter_margin`, `keep` is
  `margin_cap`, `least` is `min_fill`, `end` is `expiry`, `a_time` is `a_cooldown`; `NAMING-AUDIT.md` 10.5).
- **Documents' file names are kept** (`DESIGN-JUDGE-FROM-SEATS.md`, `RESEARCH-PASSIVE-SHARD.md`,
  `DESIGN-SHARD-SERVICES.md`): records cite them by name.
- **The three earlier families' documents** (`DESIGN.md`, `DESIGN-ORACLE*.md`, `DESIGN-TWO-STEP.md`,
  `DESIGN-STAKE-BUNDLE.md`, `THREAT_MODEL.md`, `TESTNET.md`), "kept as they were written" (`README.md`), are
  treated as records: a pointer, no rewrite.
- **Purse** had two senses: in `DESIGN-COMMITTEE.md` and in the code the old fee pool, elsewhere the user's top-up
  coins (auto top-up).
- **Words the vocabulary had none for:** the feed's tick as a time is a **grid time**; "claim of no price" is a
  **statement of no price** (its end is the fallback close); the note an offer carries stays "the offer's note";
  putting a position under a reserve has no verb of its own (the documents say "backed by").
- **Under `contracts/`**, batch 2 changed the scripts' names and comments and `contracts/README.md`; the bilateral
  artifacts moved to `artifacts/bilateral/`, and their manifest's line "regenerate" says `--features bilateral`.
- **The feed tool** (`tools/feed/xag_kas.py`) calls `kpf node daa` where it called `kpf daa`: the command was renamed
  and no old name is kept, so its call changed with it.

## Old words, new words

For whoever reads a record. A word in more than one sense is given by its sense.

| Old | New |
|---|---|
| account, `Account`, `acct-*`, account of two, two-party account, pair (`DESIGN-WHOLE.md` 4.1), box | position (`Position`); bilateral position |
| covered account, account under a shard, cleared position | reserve-backed position |
| `two` (the feature, `two-*`, `Two*`), of two | `bilateral` (`Bilateral*`) |
| shard, `Shard*`, `shard-*`, the shard's owner | reserve (`Reserve*`), the reserve's holder |
| books (of a shard), `Books` | ledger (`Ledger`) |
| note (of a shard), `shard-note`; note of the rest; day note; ticket (vault) | ledger note; IOU; price note; vault note |
| in the box | isolated; in the position |
| behind (of a margin kept in a reserve) | cross, in the reserve-backed form. In the 249 form "behind" is a current word: a side behind a reserve of its own |
| board | book |
| step, stepped, stepper, liq (a liquidation) | liquidate, liquidated, liquidator; a partial liquidation |
| call step | call close |
| take, draw, trim (coins out) | withdraw, withdrawal |
| leave, leaving, close alone, declare | close |
| `two-close`, coop-close, mutual close | close by both (`--both`) |
| pass, transfer, assign (a side) | hand over |
| gather, join | merge |
| merge (two legs), set off, fold | net |
| meet, open (orders) | match |
| off | cancel |
| end (an order) | refund; its time: expiry |
| least, least fill | min fill |
| ask, cushion, min-counter-margin | counter margin |
| keep (`--keep-bps`) | margin cap |
| floor | withdrawal floor |
| worth | notional |
| stated change, change, claim (a change one side states), declaration, proposal | statement. `claim` is also a current word, of another thing: see **claim** in "The words" |
| claimer | stater |
| settle (a statement), finalize | apply |
| late (a statement) | void |
| prove, refute | answer |
| quiet, exit (no price) | fallback close |
| window, `dispute_daa` | dispute period |
| lateness, `late_daa` | max delay |
| the time at will; a side's time | position cooldown; side cooldown |
| tick (a feed's), `--tick-log` | feed reading, `--feed-log` |
| tick (old), attestation | signed price |
| roster, seat | committee, member |
| ticket (old) | epoch table |
| dues; dues pool, purse (old) | oracle fee; fee pool |
| purse (a user's coins) | auto top-up |
| allowance | payout limit |
| exit (`KpfExit`, `exit-withdraw`) | unbonding stake (`member withdraw`) |
| step fee, stepper's fee | liquidation fee |
| script value, `--value`, `--script-value` | carrier, `--carrier` |
| template (an order's), `tpl` | terms |
| g, band | tolerance |
| slot (an object), `KpfSlot`; `KpfNote` | object, `KpfObject`; price note, `KpfPriceNote` |
| the scripts' `KpfT*` names (`KpfTChange`, `KpfTCStep`, `KpfTPass2`, ...) | `NAMING-AUDIT.md` 10.1 (`KpfStmtState`, `KpfResCallClose`, `KpfBiHandOver`, ...) |
| day, dated (an option's), the suffix `D` | expiry, option (`KpfResApplyLeftOption`) |
| the suffix `C` (called), `All` (two to six legs), `1` (one leg) | `Called`, `Many`, `OneLeg` |
| `novate` (`KpfTNovate`, `kpf legacy pos-novate`) | no live word: the frozen thin family's |
| 口座, 席, 控え, シャード, 壺, 参加者 | ポジション, メンバー／サイド, リザーブ, リザーブ, 証拠金合計, 利用者 |

The commands, old to new: `acct-open` → `position open`; `acct-add`, `two-add` → `position deposit`; `acct-take`,
`two-take` → `position withdraw`; `acct-end`, `two-leave` → `position close`; `two-close` → `position close --both`;
`acct-liq`, `two-liq` → `position liquidate`; `acct-mark`, `acct-split` → `position mark`, `position split`;
`acct-pass`, `two-pass` → `position hand-over`; `acct-join`, `two-gather` → `position merge`; `acct-gather` →
`position merge --net`; `acct-owed-pay` → `position pay-owed`; `acct-enter`, `acct-enter-off`, `acct-leave`,
`acct-day-end` → `leg open`, `leg cancel`, `leg close`, `leg expire`; `acct-merge`, `two-net` → `leg net`;
`acct-spot-add`, `acct-token-out`, `acct-token-sold`, `vault-pay` → `leg token-in`, `leg token-out`,
`leg token-sold`, `leg vault-pay`; `stated-*`, `two-*` of statements (settle, dispute, answer, lapse, late, dismiss)
→ `statement apply`, `dispute`, `answer`, `lapse`, `void`, `dismiss`; `draw-note` → `statement end-by-note`;
`two-order`, `two-match`, `two-off`, `two-end` → `order place`, `match`, `cancel`, `refund`; `acct-offer`,
`offer-take`, `offer-off`, `exec-offers` → `offer place`, `take`, `cancel`, `sweep`; `bid-open`, `bid-fill` and
`hit`, `meet`, `bid-off` → `bid place`, `bid hit`, `bid match`, `bid cancel`; `acct-show` → `show`;
`shard-open`, `shard-fund`, `shard-draw`, `shard-note`, `shard-call`, `acct-call-step`, `shard-call-end`,
`shard-row`, `shard-day` → `reserve open`, `deposit`, `withdraw`, `apply-note`, `call`, `call-close`, `call-end`,
`row`, `expiry`; `exec-accounts`, `two-watch` → `executor run`; `c-market`, `c-check`, `board-risk`, `candles` →
`market create`, `check`, `risk`, `candles`; `lib-create` (and `two-lib`: `--form bilateral`), `lib-copy`,
`lib-check`, `lib-status` → `library create`, `copy`, `check`, `status`; `registry-create`, `registry-sync`,
`acct-read` → `registry create`, `sync`, `read`; `fee-sweep`, `fee-pay` → `fees sweep`, `pay`;
`committee-create`, `-check`, `-show`, `-roll`, `epoch-table-retire` → `committee create`, `check`, `show`, `roll`,
`retire-table`; `committee-join`, `committee-topup`, `committee-leave`, `exit-withdraw`, `member-run`,
`member-forfeit`, `exit-forfeit` → `member join`, `top-up`, `leave`, `withdraw`, `run`, `forfeit`;
`price-sign`, `price-check`, `note-write`, `note-cite`, `note-reclaim`, `day-note` → `price sign`, `check`, `write`,
`cite`, `reclaim`, `write-expiry`; `charge`, `judge-stake`, `charge-*`, `hold-witness` → `charge create`, `stake`,
`contest`, `answer`, `decide`, `settle`, `hold-witness`; `keygen`, `address`, `cosign`, `two-cosign`, `coins`,
`send` → `key create`, `address`, `sign`, `sign`, `coins`, `send`; `utxos`, `status`, `daa`, `verify`, `submit`,
`node-call`, `probe-*` → `node utxos`, `status`, `daa`, `verify`, `submit`, `call`, `probe-*`. Every other old
command is `kpf legacy <it>`.

The flags, old to new: `--account` → `--position`; `--shard` → `--reserve`; `--stated` → `--statement`; `--way`,
`--dir long|short` → `--direction`; `--limit` (of an order) → `--price`; `--least` → `--min-fill`; `--end` →
`--expiry`; `--past-end` → `--past-expiry`; `--ask-bps` → `--counter-margin-bps`; `--keep-bps` →
`--margin-cap-bps`; `--keep KAS` → `--leave KAS`; `--dispute-daa` → `--dispute-period`; `--late-daa` →
`--max-delay`; `--tick-log` → `--feed-log`; `--value`, `--script-value` (a copy's) → `--carrier`; `--do` →
`--jobs`; `--note` → `--price-note` or `--ledger-note`; `--ticket` → `--vault-note`; `--day` → `--expiry`;
`--paid` → `--price` (and `--paid KAS` of a position of 249 bytes, above); `--note-coins` → `--offer-coins`;
`--take-surplus`, `--take-script` → `--withdraw-surplus`, `--withdraw-script`; `--gather-script` → `--merge-script`; `--meet-min` → `--match-min`; `--g-bps` →
`--tolerance-bps`; `--liq-fee-bps` → `--liquidation-fee-bps`; `--quiet-daa` → `--fallback-daa`; `--exit-daa` (of a
committee) → `--unbonding-daa`. The cargo feature `two` → `bilateral`. The full map of Rust names (590 entries)
and the scripts of the rename (`map.json`, `cmdmap.py`, `prose.py` and the passes) were kept outside the repository
with the change.
