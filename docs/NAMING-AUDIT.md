# Naming audit: one vocabulary for KPF (2 December 2026)

A proposal. Nothing is renamed by this page. It answers the founder's request: "If KPF's names for its roles
and things do not match what they are, I want them corrected once, all together, so that it is understood at a
glance, and balanced" (and, on 22 November, "do it in one go; remove every old alias, they confuse").

This page is written in plain modern English on purpose. It is about clarity, so it does not use the repository's
archaic style.

**How the words were chosen, in order of preference:** (1) KOB's settled word, where the thing is the same;
(2) the rename approved on 22 November, where it still fits; (3) the word a user of a centralised exchange (CEX)
already knows; (4) a new word, only where none of these fits, with the reason given.

**How counts were taken:** case-insensitive whole-word matches. "Design" means `docs/*.md` and `docs/spec/**`
without `LIVE-*` and `audit/` (71 files). "Records" means `docs/audit/` and `docs/LIVE-*.md` (72 files). "Code"
means `crates/*/src` (58 files). "Tests" means `crates/*/tests` (193 files). "Scripts" means `contracts/*.sil` and
`contracts/committee/*.sil` (94 files). "Help" means the two HELP texts (`crates/kpf-cli/src/lib.rs` and
`twocmds.rs`). The counts are rough because one word can carry several meanings, and that is the problem this page
is about.

## 1. The roles

The founder's picture has three parties and one mechanism. A clearing party is a participant, not a fourth party.

| Party | The word | Japanese | What it does | What it stakes | What it earns |
|---|---|---|---|---|---|
| Participant | **participant** (in prose: "user"; inside a position: "side A" or "side B") | 参加者 | Places orders, holds positions, states its own changes, and disputes or answers statements on its own positions | Its margin: isolated in each position, or cross in its reserve | Its gains, which are capped at the other side's margin |
| A participant with a reserve | **clearing party** | クリアリング役 | Takes the other side where no participant does. Nets every cleared position in its ledger. Signs each leg that enters | Its reserve (held to a requirement), plus the bonds on its statements | Spread and holding fees |
| Executor | **Executor** (its jobs: matcher, keeper, watcher, fronter) | Executor | Carries trades: matches orders, applies statements that stood, voids late statements, refunds expired orders, applies ledger notes. Watches: disputes wrong statements and answers disputes. Fronts: pays a winner at once and holds the winner's maturing claim. **Holds no position** | Dispute bonds and fronting coins | Tips, keeper fees, half of a wrong statement's bond, the fronting discount |
| Committee | **committee**; one staked signer is a **member** | 委員会；メンバー | Signs a price only where a statement is disputed. A quorum (67 % of weight) makes a price | Member stake: forfeited for signing two prices for one time, slashed by a verdict | The oracle fee (0.002 KAS per operation), paid from the fee pool by weight |
| Judge | **judge**, which is a mechanism and not a party | 審判（仕組み） | Decides a charge that a member signed a false price, using judge stake on two sides | Judge stakers' stake, kept apart from members' stake | The losing side's stake |

The Executor's jobs. The split follows KOB, where "`kobd` Executor may play both roles" of matcher and keeper
(`vendor/kob/docs/spec/matcher.md` 15-17):

| Job | KOB's word | What it does in KPF | Paid by |
|---|---|---|---|
| matcher | matcher | Turns two crossing orders into a position, or an offer and a bid into a hand-over | The orders' tips |
| keeper | keeper | Applies, voids, lapses and dismisses statements. Refunds expired orders. Applies ledger notes. Expires options | Keeper fees, refund tips, and a share of bonds |
| watcher | (none) | Disputes a wrong statement. Answers a dispute with a citation | Half of the wrong side's bond |
| fronter | (none) | Pays a winner now and holds the winner's maturing claim (`DESIGN-BOND-BEHIND.md` 3) | The discount |

Three places still have an Executor holding positions, against the founder's picture:

- `GOAL.md` 35: "A few clearing parties (executors) stand in the middle".
- `DESIGN-JUDGE-FROM-SEATS.md` 319: "a hand-over Executor holds positions".
- `exec-accounts --do take` and `exec-offers`: these take offered accounts into the funder's own holding.

Under the founder's picture, all three are clearing-party acts. Liquidation is not an Executor job today: on a
bilateral position only the other side may liquidate (`DESIGN-BILATERAL-STEP2.md` 610), and on a cleared position
only the user or the reserve's owner may (`DESIGN-WHOLE.md`, Decided 5).

Two more words name who acts, not a party. The **operator** is whoever runs an Executor (KOB: "operator hot key",
`vendor/kob/docs/ops/executor.md` 17). The **funder** is the key that pays and sends a transaction (`--funder`).
"Sender" (90 uses in design) is merged into "funder".

## 2. The vocabulary

### 2.1 Objects

| Concept | The word | Japanese | Definition for a newcomer | Replaces |
|---|---|---|---|---|
| One UTXO between two participants | **position** | ポジション | One output between two participants. It holds up to six legs and each side's margin, and it is closed and liquidated as a whole | account, `acct-*`, `Account`, `Two`, account of two, two-party account, pair (`DESIGN-WHOLE.md` 4.1), box (as an object) |
| One market inside a position | **leg** | レッグ | A market's size, direction and entry price inside a position. Options traders already call this a leg | (kept) |
| One half of a position | **side** (A or B) | サイド（A／B） | One key, its margin and its cooldown | 席 (in Japanese), seat |
| Long or short | **direction** | 方向（ロング／ショート） | Whether a leg gains when the price rises | `--dir long\|short`, `--way`, `--side long\|short`, `--dir1`, the field `way` |
| Margin held inside the position | **isolated** (of a side) | 分離 | The side's margin is coins in the position, bound to that position. One isolated margin covers every leg of its position | in the box |
| Margin held in a reserve | **cross** (of a side) | クロス | The side's margin is its party's reserve, which stands behind all of that party's positions | behind |
| Both sides isolated | **bilateral position** | 相対ポジション | Two participants, each posting its own margin | account of two, two-party account, pairs, `two` (the feature, the commands, the types) |
| One side is a reserve | **cleared position** | リザーブ経由のポジション | A participant's isolated side faces a clearing party's cross side | covered account, account under a shard, (box, behind) |
| A clearing party's pooled margin | **reserve** | リザーブ | One output that holds a clearing party's margin for all its cleared positions. It carries a ledger, a requirement and a payout limit | shard, `Shard*`, `shard-*`, "one bond behind many accounts" (`GOAL.md`) |
| The reserve's rows | **ledger** | 台帳 | The reserve's rows per market: net units, gross, and basis | books, `Books`, rows (a single row stays "row") |
| What a position tells its reserve | **ledger note** | 台帳ノート | A small object under the reserve's id that says a leg entered or left, a deposit, or a debt. Anyone may apply it | note (in its reserve sense), `shard-note` |
| A debt the reserve has not paid yet | **IOU** | 未払い証 | A ledger note for what the reserve owes beyond what it held or what its payout limit allowed | note of the rest |
| A token claim | **vault note** | 保管ノート | A note under a position's id for tokens that left the position or were sold | ticket (`KpfTVaultPay`) |
| An order to open | **order** | 注文 | Coins and terms waiting to be matched into a bilateral position | order for an account of two |
| A held side offered for sale | **offer** | 売り提示 | One side of a position, offered for a price | (kept) |
| Coins waiting to buy a side | **bid** | 買い提示 | Coins that wait to take one side of a position at a price | (kept) |
| Everything resting in one market | **book** | 板 | The orders, offers and bids of one market, best first | board |
| A reserve's insurance product (research only) | **cover** | 保証 | Not built. This is the only meaning "cover" keeps | (frees the word: "covered" goes) |
| A user's coins for automatic top-ups | **auto top-up** | 自動追加証拠金 | The user's own coins, which the tool adds to a position's margin before liquidation. Binance calls this "Auto Add Margin" | purse, `two-keep` |

### 2.2 Acts on orders and the book (KOB's words throughout)

| Concept | The word | Japanese | Definition | Replaces |
|---|---|---|---|---|
| Putting an order on the book | **place** | 発注 | The owner signs once, and the coins move into the order | `two-order`, `order-place`, `create-order`, `c-order`, `bid-open` |
| Crossing orders become a position | **match** | 約定 | Anyone sends it. The orders' tips go to the sender | `two-match`, `order-match`, `open`, `meet` |
| Part of an order matched | **partial fill** | 一部約定 | The rest of the order keeps resting | part |
| The owner removes an order | **cancel** | 取消 | The coins go back to the owner | off (`two-off`, `offer-off`, `bid-off`, `acct-enter-off`), `order-cancel` |
| Anyone ends an order after its expiry | **refund** | 返却 | The coins go back to the owner, and the sender keeps a share of the tip | `two-end`, `order-expire`, end (as a verb) |
| Buying an offer, or filling an order as the taker | **take** | 取る | The taker pays and receives the side | `offer-take` (kept), legacy `c-take`. KOB: `kob take` |
| Selling a held side into a bid | **hit** | ヒット | The side's holder signs | `bid-fill`, `hit` |
| The smallest part a match may take | **min fill** | 最小約定量 | Every fill but the last must take at least this | least, `--least`, `--min_fill` |
| Payment to whoever matches or refunds | **tip** | チップ | Set by the order's owner | (kept) |

### 2.3 Acts on a position (one verb per act, for both forms)

| Concept | The word | Japanese | Definition | Replaces |
|---|---|---|---|---|
| Open an empty cleared position | **open** | 開設 | The user's coins in, with no leg yet | `acct-open` |
| Add a leg | **open a leg** | レッグを建てる | A leg enters a cleared position, signed by the reserve's owner | enter, `acct-enter`, `KpfTEnterS` |
| Coins in | **deposit** | 入金 | Anyone may add to a side's margin | add, `acct-add`, `two-add`, fund, top up, add-margin |
| Coins out, down to the floor | **withdraw** | 引き出し | A side states that it takes out what it holds above its withdrawal floor | take (`acct-take`, `two-take`, `pos-take`, kinds 1 and 2), draw, trim |
| Move the entry to a price so the gain becomes margin | **mark** | 値洗い | Mark-to-market. No unit moves | (kept; the word loses its other two meanings) |
| One side ends it alone, at a stated price | **close** | 決済 | Stated, then applied after the dispute period | leave (`acct-leave`, `two-leave`), leaving, close alone, declare |
| Both sides sign an end, with no price | **close by both** (`--both`) | 合意決済 | Any split both sides sign | `two-close`, `KpfTBoth2`, `pos-close --mutual`, coop-close, mutual-close |
| The other side ends a side below maintenance | **liquidate** | 清算 | Whole today. A leg at a time is a **partial liquidation** | step, stepped, stepper, liq (`two-liq`, `acct-liq`, `--do liq`) |
| A side goes to a new key for a price | **hand over** | 引き渡し | The leaver and the newcomer sign. The side that stays is not asked | pass (`acct-pass`, `two-pass`), transfer, assign, sale of a side |
| Two positions of the same two parties become one | **merge** | 合体 | Legs sit side by side, and margins are summed | gather (`two-gather`, `acct-gather`), join (`acct-join`, `pos-join`) |
| Legs of one market inside a position | **net** | 相殺 | Opposite legs offset, and same-way legs combine | `two-net`, `acct-merge`, `KpfTLegMerge`, set off, fold |
| The one in the middle leaves | **novate** | 付け替え | The two who stay face each other | out of the middle, `KpfTOut2` (on paper) |
| One position becomes two | **split** | 分割 | | (kept) |

### 2.4 Statements and disputes

| Concept | The word | Japanese | Definition | Replaces |
|---|---|---|---|---|
| A change one side makes alone | **statement** | 申告 | A change with a bond (a withdrawal, a close, a liquidation, a mark), applied unless it is disputed within the dispute period | stated change, change (`change-*`), claim, declaration, proposal |
| Who makes it | **stater** | 申告者 | | claimer |
| Challenging it | **dispute** | 異議 | Posts a bond as large as the stater's | contest and challenge (these words stay only for the judge) |
| One disputed place | **point** | 争点 | Point 0 is the outputs, point 2i-1 is row i, and point 2i is row i's price | (kept) |
| Replying to a dispute | **answer** | 回答 | The row itself, or a citation of the price | prove, refute |
| A statement that stood its period | **apply** | 適用 | Anyone sends it | settle (`stated-settle`, `two-settle`, `KpfTChangeSettle`, `--do settle`), finalize |
| A disputed point nobody answered | **lapse** | 失効 | Both bonds go back | (kept) |
| A dispute that came too late | **dismiss** | 却下 | | (kept) |
| A statement that landed outside its time | **void** | 無効 | | late (`stated-late`, `two-late`, `KpfTChangeLate`) |
| The committee stays silent for Q | **fallback close** | フォールバック決済 | The position settles at its last signed price | quiet, exit (`pos-exit`), "no price since S", claim of no price |

### 2.5 The reserve

| Concept | The word | Japanese | Definition | Replaces |
|---|---|---|---|---|
| Making one | **open** | 開設 | Done through an anchor of the registry | `shard-open` |
| The owner's coins in and out | **deposit** / **withdraw** | 入金／引き出し | A withdrawal is stated and disputable | `shard-fund`, `shard-draw`, draw |
| The reserve is below its lower level | **call** (a margin call) | コール | Nothing enters and nothing is withdrawn until the call is paid or the call ends | (kept) |
| Each position closed at the call's price | **call close** | コール決済 | Anyone may send it | call step (`acct-call-step`, `KpfTCStep`) |
| The most the reserve pays at once and per hour | **payout limit** | 払い出し上限 | | allowance |
| What the reserve must hold | **requirement** | 必要額 | Computed on the net and the gross | (kept) |
| The check on every entry | **gate** | 関門 | | (kept) |

### 2.6 Times

| Concept | The word | Japanese | Definition | Replaces |
|---|---|---|---|---|
| The time to dispute a statement | **dispute period** | 異議期間 | 600 DAA at the least | window, `dispute_daa`, `--dispute_daa`, `WINDOW_MAX` |
| How late a statement may land after its time | **max delay** | 最大遅延 | | lateness, `late_daa` |
| Max delay plus dispute period | **statement life** | 申告の寿命 | | life (now always qualified) |
| The times at which members sign | **price grid**; one such time is a **grid time** | 価格グリッド | Multiples of 100 DAA | the members' grid, tick (as a time) |
| Before this time, nothing at will happens to a position | **position cooldown** | ポジションの待機時刻 | | the time at will |
| Before this time, a side states nothing and is not handed over | **side cooldown** | サイドの待機時刻 | | a side's time, the user's time |
| When an order may be refunded | **expiry** (of an order) | 期限 | | end, `--end`, `--days` |
| The last day of an option | **expiry** (of an option) | 満期 | | day, dated, the suffix `D` |
| The committee's period | **epoch** | エポック | | (kept) |

### 2.7 Money

| Concept | The word | Japanese | Definition | Replaces |
|---|---|---|---|---|
| Coins that back a side | **margin** | 証拠金 | | (kept) |
| Below this, a side may be liquidated | **maintenance margin** | 維持証拠金 | | maintenance |
| What a side must keep, at the other side's request | **counter margin** | 相手に求める証拠金 | Set as basis points of notional. 0 means maintenance | ask (the order field), cushion, min-counter-margin, `--ask-bps` |
| The most counter margin a side accepts | **margin cap** | 拘束上限 | | keep, `--keep-bps` |
| What must stay after a withdrawal | **withdrawal floor** | 引き出し下限 | Maintenance plus the counter margin asked of you | floor |
| Both margins of a position together | **pot** | 壺 | The most a winner can be paid | (kept) |
| Size times price | **notional** | 想定元本 | | worth |
| A statement's or a dispute's deposit | **bond** | 保証金 | Never used for a reserve | (kept) |
| A member's or a judge staker's deposit | **stake** | ステーク | | (kept) |
| The miners' fee | **network fee** | ネットワーク手数料 | | (kept) |
| What the committee earns per operation | **oracle fee** | オラクル手数料 | | dues |
| Where oracle fees gather | **fee pool** | 手数料プール | | dues pool, purse (old) |
| A cleared leg's daily fee | **holding fee** | 保有手数料 | | fee a day |
| The sender's share for upkeep | **keeper fee** | キーパー手数料 | | keeper's fee, "a twentieth to the sender" |
| The liquidator's fee | **liquidation fee** | 清算手数料 | | step fee, stepper's fee |
| KAS held in an object, returned when it is spent | **carrier** | キャリア | KOB's word | script value, `--value`, `--script-value` |

### 2.8 Price, committee and judge

| Concept | The word | Japanese | Definition | Replaces |
|---|---|---|---|---|
| A member's signature on one price at one time | **signed price** | 署名価格 | | tick (old), attestation (as a noun) |
| The members and their stakes for one epoch | **epoch table** | エポック表 | | ticket (old) |
| A signed price written on chain once | **price note** | 価格ノート | Anyone may cite it | note (`KpfNote`, `note-write`), day note |
| Proof that a block accepted a price note | **citation** | 引用 | | (kept) |
| The outside price source | **feed** | フィード | | (kept) |
| The feed's price at one grid time | **feed reading** | フィードの読み | | tick, `--tick-log` |
| How far a stated price may sit from the committee's | **tolerance** | 許容幅 | | g, band |
| Its staked signers | **member** | メンバー | | seat, roster (for the whole) |
| The accusation that a member signed a false price | **charge** | 告発 | | (kept) |
| The judge's decision | **verdict** | 裁定 | | (kept) |
| A member's stake on its way out | **unbonding stake** | 解除中のステーク | | exit (`KpfExit`, `exit-withdraw`) |

### 2.9 Library and chain objects

| Concept | The word | Japanese | Definition | Replaces |
|---|---|---|---|---|
| Every script copy under one covenant id | **library** | ライブラリ | | (kept, approved 22 Nov) |
| One output of a script | **script copy** | スクリプトのコピー | A block can spend one copy once | copy |
| The genesis of anchors that orders and positions enter through | **registry** | 登録簿 | KOB's registry is a token list; the word is kept, and the difference is said once in the docs | (kept, approved 22 Nov) |
| One entry point of a registry | **anchor** | アンカー | | (kept) |
| Any state output | **object** | オブジェクト | Its script is `KpfSlot` | slot (as a noun) |
| The terms two orders must share | **terms** | 条件 | KOB's "template" means a compiled script, so KPF does not use the word for orders | template (order sense), `tpl` |
| The build flag for the bilateral form | **`bilateral`** | | | the feature `two` |

## 3. The mismatches, with evidence

### 3.1 KOB's settled words for the things KPF shares

| KOB's word | KOB's defining sentence (file) | KPF today |
|---|---|---|
| Executor | "one binary with two roles, the **Executor** and the **Indexer**" (`docs/ops/executor.md` 3) | Executor, executor, exec, watcher, keeper, sender |
| matcher / keeper | "A **matcher** builds batches of crossing orders and earns the crossing spread plus tips ... A **keeper** refunds orders for their `refundTip`" (`docs/spec/matcher.md` 15-16) | meet, match, the loop's `--do` names |
| maker / taker | "The maker signs once, when placing" (`docs/faq.md` §2); "`kob take` fill a resting order as the taker" (`crates/kob-cli/README.md`) | owner; "take" also means withdrawing a gain |
| place, cancel, refund, replace | the `kob` command table (`crates/kob-cli/README.md` 102-121) | place, off, end, `two-order` |
| partly filled | "shows the status 'partly filled'" (`docs/user-guide.md` §6) | part |
| minimum fill | "Every kind carries `minFill`" (`docs/spec/order-types.md` 102) | least, min_fill, min-fill |
| expiry, refund | "Expiry is soft. An order is refundable by anyone (keeper, for `refundTip`) from its expiry" (`order-types.md` 143) | end (`--end`), `two-end` |
| tip | "Priority tip ... Your tip per token to make matchers prefer your order" (`user-guide.md` §10) | tip (same) |
| carrier | "The KAS that sits in a contract output. Not a fee; returned when the output is spent" (`user-guide.md` §14) | script value, value, held |
| book, ask, bid | "the order book (asks above, bids below)" (`user-guide.md` §4) | board; "ask" is the counter margin |
| tick / price step | "The smallest price change of a market" (`user-guide.md` §14) | tick = a feed reading |
| template, contract version | "Every byte of an order covenant is part of its template hash" (`docs/spec/template-retirement.md` 3); the user sees "older contract version" (`user-guide.md` §7) | template = an order's terms |
| registry | "Token registry: the supported programs and a pinned snapshot of token facts" (`docs/repository-map.md`) | registry = a genesis of anchors |
| covenant id | "The 64-hex identity of a token (or of an order)" (`user-guide.md` §14) | covenant id (same) |
| merge | "Merge token UTXOs" (`user-guide.md` §8) | merge = two legs, or two positions |
| Indexer | "The server that follows the chain and lists books, trades and orders" (`user-guide.md` §14) | `registry-sync`, Indexer v1 |

KOB itself still shows the traces of its own renames:

- "matcher" in code (`crates/kobd`, 1,585 uses; the spec file is `matcher.md`, titled "matcher / executor") against
  "Executor" in the README and FAQ (627 uses in docs). The user guide's glossary still says "Matcher / keeper".
- Files: "an older build's `kob-executor.toml` and `kob-executor.log` are not read, rename them" (`executor.md` 3).
  No alias was kept.
- Config: `[records]` is "formerly [rawlog], still accepted" (`executor.md` 1437). Here an alias was kept.
- CLI: deprecated `--key file:PATH` spellings "still work and print a deprecation warning" (`kob-cli/README.md` 96-98).
- `contracts/v2/` became `contracts/orders/` (`faq.md` preamble).
- Two levels on purpose: the user sees **Amend** while the CLI says `kob replace`, and the user sees "older contract
  version" while the code says "retired template".

The lesson for KPF: KOB kept an alias twice and dropped one once, so its documents still carry both words in two
places. The founder's rule for KPF is no aliases at all.

### 3.2 One thing, several names

| Concept | Names in use (counts: design / help / code / scripts) |
|---|---|
| The two-party holding | account (3,653 / 215 / 2,098 / 757), position (361 / 66 / 1,235, mostly legacy), pair (1,083 design; "the pairs' family"), account of two (228 / 19), two-party account, box (83). `GOAL.md` row 1 uses "account" for everything a user holds |
| The bilateral form | `two` (feature), `two-*` (21 commands), `Two*` types (1,396 uses), "registry of two", "anchor of two". Every position is "of two" (the founder's picture), so the word does not tell the forms apart |
| The pooled margin | shard (2,591 / 42 / 1,604 / 717; tests 6,205), reserve (343; the model file is `reserve.rs`), clearing party (180), owner (90), purse (51), "one bond behind many accounts" (`GOAL.md`) |
| Liquidation | step (1,905 design, in mixed senses), stepped (191), stepper (75), liq (`acct-liq`, `two-liq`, `--do liq`), liquidate (497, legacy), call step |
| A gain taken out | take (`acct-take`, `two-take`, `pos-take`; kinds 1 and 2), draw (441), trim (`c-trim`), "coins out" |
| One side's close | leave (`acct-leave` closes a leg; `two-leave` closes the whole account), leaving (205 in `ARCHITECTURE.md`), close alone (47), `pos-close`, exit |
| A close by both | `two-close`, `KpfTBoth2`, `pos-close --mutual`, `coop-close`, `c-coop-close`, `x-coop-close`, `oracle-coop-close` |
| The stated change | statement (1,406), claim (1,153), stated change (`KpfTChange` header), change (`change-*`), declare (30), propose (303, legacy) |
| Acts on a statement | four command families do the same acts: `stated-*` (6), `two-*` (6), `pos-*` (6), `change-*` (4, missing from HELP) |
| Applying what stood | settle (`stated-settle`, `KpfTChangeSettle`), apply (522 design), finalize (legacy) |
| Combining | gather (231), join (178), merge (120: `acct-merge` merges legs, `pos-merge` merges positions), net (`two-net`), fold (40), set off (45) |
| Handing a side over | pass (commands), hand-over (369), hand on, transfer (124), assign, sale (101), `offer-take` |
| The dispute wait | dispute period (256), window (276 design; `window` in the state formula, `forms.md` 165; 137 in scripts), `dispute_daa` (24 help), `dispute-daa` (code) |
| The landing wait | lateness (357 / 9 / 110 / 180), `late_daa` (59 / 16 / 216) |
| The counter margin | ask (the field and `--ask-bps`), cushion (255), keep (`--keep-bps`), floor (245), min-counter-margin (legacy flag), "the least margin of the other side" |
| Min fill | least (`--least`, the field `least`), `--min_fill` (help), `--min-fill` (code), least fill |
| The committee's signers | member (242 / 34 / 482), seat (509 design; `DESIGN-COMMITTEE.md` 128, `DESIGN-JUDGE-FROM-SEATS.md` 131), roster (283; JUDGE-FROM-SEATS 98) |
| The committee's pay | oracle fee (`ORACLE_FEE`), fee pool (`KpfFeePool`), dues (36 design), "the pool" |
| Price words | signed price (50 / 16 / 223), tick (481 design), attestation (93), price note (20), note (`KpfNote`), "a day's price" |
| Direction flag | `--dir long\|short` (`acct-enter`), `--way` (`bid-open`, `two-order`), `--side long\|short` (`order-place`, `c-order`), `--dir1` (`pos-open`) |
| Size flag | `--units` (acct and two), `--size` and `--size1` (legacy), `--n` (legacy builders) |
| An order's end | `--end DAA \| --days N` (`two-order`), `--expiry DAA` (`order-place`); KOB uses expiry |
| Cancel | off (`two-off`, `offer-off`, `bid-off`, `acct-enter-off`), cancel (`order-cancel`, `cancel`, `c-cancel`) |
| Refund | `two-end`, `order-expire`, `refund`, `c-refund` |
| Show an object | `acct-show` (any object), `pos-show`, `x-show`, `inspect`, `committee-show` |
| The Executor's loop | `exec-accounts`, `exec-offers`, `exec-run` (legacy), `two-watch`, `c-margin-run` |

### 3.3 Names that do not say what the thing is

| Name | What a newcomer reads | What it is |
|---|---|---|
| shard | A fragment of a database | A clearing party's pooled margin behind all its positions |
| step | A stage | A whole liquidation in step 2 ("a step: every leg leaves, the account ends", `forms.md` 180) |
| take | Taking an order (KOB, CEX) | Withdrawing margin above the floor |
| two, `two-*`, suffix `2` | A count | One of two forms, while every position is between two |
| prefix `KpfT` | Nothing. `T` meant the thin family, which is now legacy (`docs/README.md` 59) | Any current script |
| `KpfTStepEnd` | The end of a liquidation | The answer to a **withdraw** ("answers the point 0 of a take (kind 2)", its header line 1) |
| `KpfTKind`, entry `wrong` | Nothing | Voids a withdrawal stated on the wrong kind of object |
| suffix `C` | Unclear | Covered (`KpfTOpenC`, `KpfTAddC`, `KpfTJoinC`), called (`KpfTLeftC`, `KpfTMarkNoteC`), and as a prefix the covered answerers (`KpfTCEnd`, `KpfTCRow`); in legacy it means committee (`KpfPairC`) |
| suffixes `D`, `S`, `1` | Unclear | D: an option leg (dated). S: stated (`KpfTEnterS`). 1: one leg (`KpfTCStep1`) |
| "the time at will" | Unclear | The time before which nothing optional happens to the position (`forms.md` 24 and 78) |
| covered | Insured | Under a reserve. A separate "cover" product exists (`RESEARCH-COVER.md`) |
| board, meet, off | A plank, a greeting, a switch | The order book; a match by anyone; a cancel |
| purse, dues, ticket | Old words of the fee pool, the oracle fee and the epoch table | Now: a user's top-up coins, the oracle fee, and a vault note |

### 3.4 Collisions: one word, several things

| Word | Its meanings today | Evidence |
|---|---|---|
| step | (1) liquidation, kind 3; (2) a call's closing of each position (`KpfTCStep`); (3) the point-by-point answerers ("one of the KpfTStep scripts answers it", `KpfTPoint` header); (4) building stages (`DESIGN-STEP1/2`, "Part 5 step 1"); (5) `--steps` | 1,905 design, 2,436 tests |
| take | (1) withdrawing a gain; (2) buying an offer (`offer-take`); (3) an Executor taking offers (`exec-accounts --do take`); (4) KOB's `kob take` | 2,108 design, 134 help |
| note | (1) the committee's price note (`KpfNote`, `note-write`); (2) ledger notes (`shard-note`); (3) an offer ("The offer is a note", `KpfTOffer`); (4) a vault ticket; (5) the `send --text NOTE` payload | 1,553 design, 780 scripts |
| mark | (1) mark-to-market (`acct-mark`, kind 13); (2) the order's consent to merge (ways 11 and 12); (3) a cleared position "marked" by a pending entry (`KpfTEnterS`, 180 bytes) | `forms.md` 107-113; `KpfTEnterS` header |
| book | (1) the order book (KOB; the `book` command); (2) a reserve's books; (3) the old name of the registry ("runregistry", `lib.rs` 260) | 531 design |
| ask | (1) the counter margin (order field; bytes 120..129 of 138); (2) in the 171-byte form, those same bytes are "A's ask: the count" and "B's ask: the user's time" (`forms.md` 28-29); (3) a KOB sell order | 763 design |
| keep | `--keep KAS` (an amount to leave), `--keep-bps` (a margin cap), `two-keep` (the purse), `c-keep-alive`, `member-run --keep N` | help |
| close | `two-close` means both sign; `pos-close` means one side at a price | `twocmds.rs` HELP 76; `lib.rs` 146 |
| leave | a leg leaves (`acct-leave`); the account closes alone (`two-leave`); the first leg is sold to a third party (`pos-leave`) | `lib.rs` 42, 176; `twocmds.rs` 81 |
| exit | a committee stake leaving (`KpfExit`); a no-price exit (`pos-exit`, `--exit-daa`); the shell's `exit`; KOB's take-profit and stop exits | `lib.rs` 181, 345 |
| end | an order's expiry (`--end`); a refund (`two-end`); terminating (`acct-end`); point 0 of a statement ("the end") | `twocmds.rs` 73; `forms.md` 179 |
| settle | applying a statement; paying a judge pool (`settle-pool`); an idle pair at entry (`lapse-settle`); `charge-settle`; KOB's fill and settle entries | `lib.rs` |
| cover / covered | an insurance product; "covered account"; the legacy underwriter's cover | 600 / 477 design |
| `--dir` | a direction (`acct-enter --dir long`), or a folder (`exec-accounts --dir DIR`, `book --dir DIR`) | `lib.rs` 38, 68, 80 |
| registry | KPF: a genesis of anchors. KOB: a token list | as above |
| template | KPF: an order's terms (`tpl`, 201 bytes). Compiler and KOB: a compiled script (the template hash) | `forms.md` 136-148 |
| tick | a feed reading (`--tick-log`); the old name of a signed price; KOB's price step | 481 design |
| pool | the fee pool; the judge's pool (`settle-pool`); "one pool" (in Not goals) | |
| bond | a statement's bond; "one bond behind many accounts" (`GOAL.md` 47, the README) | |
| Executor | carries, watches, fronts (the founder); a clearing party (`GOAL.md` 35); a holder of positions (`DESIGN-JUDGE-FROM-SEATS.md` 319) | section 1 |
| 席 (Japanese) | a committee seat, and a position's side ("the liquidator takes over the seat") | Japanese reports |
| 清算 (Japanese) | liquidation (ロスカット), and in 清算役 the clearing party | Japanese reports |

### 3.5 Words the founder already replaced on 22 November, still in use

| Old word | Approved new word | Still in |
|---|---|---|
| account (`acct-*`) | position (`pos-*`) | `acct-*` 877 uses in 104 files; "account" 215 times in HELP. Brought back on purpose on 25 November for the n-leg form, but the founder still says "position" |
| roster / seat / ticket | committee / member / epoch table | roster 283 and seat 509 in design (`DESIGN-JUDGE-FROM-SEATS.md`, written after the approval: 98 and 131); seat 14 in `THREAT_MODEL-WHOLE.md`; ticket 83 in `DESIGN-COMMITTEE.md` |
| tick | signed price | 112 in `DESIGN-COMMITTEE.md`; `--tick-log` and `--tick` 116 uses (now meaning the feed's reading) |
| dues / purse | oracle fee / fee pool | dues 22 in `DESIGN-COMMITTEE.md`; "purse" reused for a user's top-up coins (`DESIGN-WHOLE.md` 603) |
| window | dispute period | 276 design; the state formula in `forms.md` 165; 137 in scripts; `WINDOW_MAX` |
| quiet | exit | `KpfTQuietPay2`, `KpfTQuietEnd`, `two-quiet` on paper (`DESIGN-WHOLE.md` 4.1, 4.6) |
| ask | min-counter-margin | `--ask-bps`, the order field `ask` (`forms.md` 143), `--ask` (`DESIGN-WHOLE.md` 4.6) |
| least | min-fill | `--least`, the field `least`, "least fill" |
| guard | watchtower | HELP prints `guard` (`lib.rs` 123); the code takes `watch` (`xcmds.rs` 578) |
| 口座 (Japanese) | ポジション | The founder's word. The English stayed "account" |

### 3.6 Damage left by the 22 November replace (done word by word, not token by token)

- HELP prints six flags that the parser refuses: `--dispute_daa`, `--dispute_daa-daa`, `--min_fill`,
  `--min_counter`, `--a-min_counter`, `--b-min_counter`. The parser `Args::only` rejects unknown flags
  (`args.rs` 96-103). The code accepts `dispute-daa`, `min-fill` and `min-counter-margin` (`tcmds.rs` 765, 1181).
- The prose broke: "it min_counters the node three small things" (`lib.rs` 128), "what each min_counters"
  (138), "a resting min_counter" (225), "at min_fill 1 KAS" (339), "the min_fill member" (337), "signed signed
  prices" (347, 350; 8 more in code), "runregistry" (260).
- HELP lists `c-position`, but the dispatcher has `c-account` (`lib.rs` 406, 657). Nineteen dispatched commands
  are missing from HELP (`change-*`, `pos-take`, `take-answer`, `note-*`, `vault-pay`, `acct-token-*`, and more).
- HELP still calls the thin family "the main one" (`lib.rs` 94), although it is legacy.

The lesson: the next rename runs on tokens with rules for each file type, and a test holds HELP to the dispatcher
and to each command's flag list.

## 4. The command grammar

**Rule:** `kpf <object> <verb> [--flags]`, the way KOB already does it in `kob token create`,
`kob registry validate` and `kob order sweep`. The objects are `order`, `offer`, `bid`, `position`, `leg`,
`statement`, `reserve`, `executor`, `library`, `registry`, `fees`, `committee`, `member`, `price`, `charge`,
`key` and `node`.

A few CEX shortcuts stay at the top level: `kpf buy`, `kpf sell`, `kpf book` and `kpf show FILE`.

**The form comes from the file, not from the command.** A position's moving part is 183 bytes (bilateral) or 171
bytes (cleared), and `forms.md` says "the form is the length". So one verb serves both forms, and the four
statement families become one.

| Today | Proposed |
|---|---|
| `two-order --way long --units 5 --limit 10 --least 1 --end D --ask-bps 50 --keep-bps 200` | `kpf order place --direction long --units 5 --price 10 --min-fill 1 --expiry D --counter-margin-bps 50 --margin-cap-bps 200` |
| `two-off --order F` / `two-end --order F` | `kpf order cancel --order F` / `kpf order refund --order F` |
| `two-match --long F --short F` / `meet --offer F --bid F` | `kpf order match --long F --short F` / `kpf bid match --offer F --bid F` |
| `bid-fill` / `hit` / `offer-take` | `kpf bid hit` / `kpf offer take` |
| `two-add` / `acct-add` / `shard-fund` | `kpf position deposit` / `kpf reserve deposit` |
| `two-take` / `acct-take` / `shard-draw` | `kpf position withdraw` / `kpf reserve withdraw` |
| `two-leave` / `acct-leave --leg N` | `kpf position close` / `kpf leg close --leg N` |
| `two-close --key A --key B` / `pos-close --mutual` | `kpf position close --both --key A --key B` |
| `two-liq` / `acct-liq` | `kpf position liquidate` |
| `acct-enter` / `acct-enter-off` | `kpf leg open` / `kpf leg cancel` |
| `two-pass` / `acct-pass` | `kpf position hand-over` |
| `two-gather` / `acct-gather` / `acct-join` ; `two-net` / `acct-merge` | `kpf position merge` ; `kpf leg net` |
| `stated-dispute` / `two-dispute` / `pos-dispute` / `change-dispute` | `kpf statement dispute` |
| `stated-settle` / `two-settle` ; `stated-late` / `two-late` | `kpf statement apply` ; `kpf statement void` |
| `shard-open` / `shard-call` / `acct-call-step` / `shard-call-end` | `kpf reserve open` / `reserve call` / `reserve call-close` / `reserve call-end` |
| `exec-accounts --do settle,late,liq,take` / `exec-offers` / `two-watch` | `kpf executor run --jobs keep,watch` (`apply,void,lapse,dismiss,notes,expire,dispute,answer`); taking offers moves to `kpf offer take` (a clearing party's act) |
| `lib-create` / `two-lib` / `lib-copy` / `registry-create` / `fee-sweep` | `kpf library create [--form bilateral]` / `library copy` / `registry create` / `fees sweep` |

**One flag for one meaning:**

| Meaning | Flag | Replaces |
|---|---|---|
| A position or another object file | `--position FILE` (any object: `--object FILE`) | `--account`, `--pair`, `--claim` (as an object) |
| A statement file | `--statement FILE` | `--stated`, `--claim`, `--change` |
| Long or short | `--direction long\|short` | `--dir`, `--way`, `--side long\|short`, `--dir1` |
| Side A or B | `--side a\|b` | (kept) |
| Size in lots | `--units N` | `--size`, `--n` |
| A folder | `--dir DIR` (only this meaning) | |
| An order's limit | `--price KAS` (KOB) | `--limit`, `--x` |
| The waits | `--dispute-period DAA`, `--max-delay DAA` | `--dispute-daa`, `--dispute_daa`, `--late-daa` |
| Min fill and expiry | `--min-fill N`, `--expiry DAA`, `--days N` | `--least`, `--end` |
| Counter margin and its cap | `--counter-margin-bps`, `--margin-cap-bps` | `--ask-bps`, `--min-counter-margin`, `--keep-bps` |
| Amount to leave after a withdrawal | `--leave KAS` | `--keep KAS` |
| The feed's log | `--feed-log FILE` | `--tick-log` |
| A copy's carrier | `--carrier KAS` | `--value`, `--script-value` |

## 5. What a rename costs, and how to do it once

### 5.1 What touches compiled bytes

The compiler builds each entry's dispatch tag from `blake3("name(param types)")`, taking the first 4 bytes
(`vendor/kob/vendor/silverscript/silverscript-lang/src/compiler/compile/helpers.rs` 144-158). So:

- **Changes bytes:** entry names and entry parameter types.
- **Does not change bytes:** parameter names, internal function names, comments, and every Rust name.
- **Not expected to change bytes:** contract and file names. The genesis order is an explicit list
  (`thin_artifacts.rs` 149), not alphabetical. To confirm, rename the files first and check that
  `kpf-artifacts check` reports the same template hashes.

State tags and kinds are numbers, so no rename here touches them.

### 5.2 Batch 1: no compiled byte changes

Do it now, as one series of commits.

| Area | What changes | Size (excluding records and past run scripts) |
|---|---|---|
| Commands | 237 dispatched names under 46 prefixes become about 17 objects. The legacy families leave HELP (they build only with `legacy`) | `acct-*` ~440 uses, `two-*` ~630, `stated-*` ~170, `shard-*` ~160, `exec-*` ~160; about 250 files |
| Flags | About 25 renamed (section 4). The 6 broken help flags are fixed | ~300 uses |
| The feature | `two` becomes `bilateral` | 84 uses in 31 files |
| Rust names | `Two*` becomes `Bilateral*`, `Account` becomes `Position`, `Shard*` becomes `Reserve*`, plus `covered`, `take`, `step` and `liq` in function names, and test file names (`two_legs.rs` becomes `bilateral_legs.rs`) | ~5,000 uses in ~250 files. The frozen legacy `Position` (`thin.rs`) collides with the new name: move it behind `legacy` or rename it `ThinPosition` first |
| HELP | Rewritten from the vocabulary, plus a test that checks every listed command is dispatched and every listed flag is accepted | 2 files |
| Design docs | `README`, `GOAL`, `MARKETS`, `RUNBOOK`, `THREAT_MODEL-WHOLE`, `DESIGN-*`, `forms.md`, `spec/scripts/*.md` | ~6,000 to 8,000 prose words in 71 files, by a reviewed diff and not by blind replace |
| Japanese | The Japanese column of section 2 becomes the glossary for reports | 1 note |

Total: roughly 13,000 to 15,000 uses in about 350 files. Batch 1 changes no artifact and no library.

### 5.3 Batch 2: compiled bytes change

Do it with the next library, not as a separate rebuild.

**Script names.** The pattern is `Kpf<Scope><Verb>[Qualifier]`. Scope is `Bi` (bilateral), `Cl` (cleared), `Res`
(reserve), `Order`, `Offer`, `Bid`, `Stmt` (generic statements), `Price`, `Lib` or `Fee`. Qualifiers are spelled
out (`Part`, `Called`, `Option`, `OneLeg`) and never single letters. Examples:

- `KpfTChange2` → `KpfBiState`
- `KpfTStepEnd2` → `KpfBiAnswerWithdraw`
- `KpfTStepLiq2` → `KpfBiAnswerClose`
- `KpfTGather2` → `KpfBiMerge`
- `KpfTPass2` → `KpfBiHandOver`
- `KpfTOpenC` → `KpfClOpen`
- `KpfTEnterS` → `KpfClOpenLeg`
- `KpfTCStep` → `KpfResCallClose`
- `KpfTLeftDC` → `KpfResApplyLeftOptionCalled`
- `KpfTShardOpen` → `KpfResOpen`
- `KpfTChangeSettle` → `KpfStmtApply`
- `KpfTNote` → `KpfPriceNoteWrite`

The committee's four scripts keep their names.

**Size of the name change:** `KpfT*` appears about 10,000 times outside records (12,891 in all) in about 200
files. Every artifact JSON, both manifests, both `SHA256SUMS` files and the 35 `docs/spec/scripts/*.md` files are
renamed or regenerated.

**Entry names.** About 20 entries in about 17 scripts change, and these change bytes:

| Script | Entry: old → new |
|---|---|
| `KpfTChangeSettle` | `settle` → `apply` |
| `KpfTChangeLate` | `late` → `void` |
| `KpfTCStep`, `KpfTCStep1` | `step` → `close` |
| `KpfTGather2`, `KpfTJoinC` | `gather`, `join` → `merge` |
| `KpfTLegMerge` | `merge` → `net` |
| `KpfTPass`, `KpfTPass2` | `pass` → `handOver` |
| `KpfTMeet` | `meet` → `match` |
| `KpfTOff2`, `KpfTOfferOff`, `KpfTBidOff`, `KpfTEnterOff` | `off` → `cancel` |
| `KpfTOff2` | `end` → `refund` |
| `KpfTBidFill` | `fill` → `hit` |
| `KpfTKind` | `wrong` → `void` |
| `KpfTDayIn` | `none` → `fallback` |
| `KpfTCallPay` | `claim` → `pay` |

`release`, `answer`, `state`, `dispute`, `lapse`, `dismiss` and `go` stay as they are.

**Cost.** Each changed script gets a new template hash, so the genesis changes and a new library and registry are
needed. On testnet, live run 34's library of 85 scripts at 7 KAS a copy locked 595 KAS. Objects on the old
library are ended under it first, or its artifacts are kept for ending only (KOB's "cancel-only" pattern,
`template-retirement.md`).

**When.** With the next library each family needs anyway: step 1 changes two scripts of the 75
(`DESIGN-WHOLE.md`, Decided 1), and `KpfTGather2` and `KpfTNet2` are being changed now. Batch 2 is worth doing
then, not now.

### 5.4 The order that keeps the build green

1. **Freeze the records.** Give each record a two-line header that points to section 2 of this page. Rewrite nothing
   inside them.
2. **Write the renamer.** It maps exact old tokens to new tokens, with rules for each file type: Rust identifiers,
   quoted command strings, `only([...])` lists, flags, and code spans in Markdown. Prose changes by a reviewed diff
   and never by sed (the 22 November damage). The renamer never touches the founder's quoted words, finding IDs,
   dates or hashes.
3. **Commit code, tests, HELP and flags together.** Build and test the default build and `--features bilateral`.
   Add the HELP-against-dispatcher test.
4. **Commit the documents.** Then the Japanese glossary.
5. **Batch 2 at the next library.** Rename files and contracts and check that template hashes are unchanged. Then
   rename the entries, rewrite the artifacts, build the new library, and run on testnet.

No step keeps an alias.

### 5.5 What must not be renamed

- Records: `docs/audit/*.md` (52), `docs/LIVE-*.md` (20) and the scripts under `run/` of past runs.
- Finding numbers (X15, T29-8, H1 and the rest) and review file names.
- The founder's quoted words.
- Commit history.
- Every number: tags, kinds, offsets and constants' values.
- `vendor/kob`.
- The frozen legacy sources (`contracts/legacy/`, the `legacy` module), except where they collide with a new name.
- Objects already on chain.

## 6. What is the founder's to choose

These are matters of taste, not logic. They do not block batch 1. On 3 December the founder let the words be
chosen without waiting, so each line can simply be overruled before the renamer runs.

| # | Question | Candidates, and what each suggests to a newcomer | Pick |
|---|---|---|---|
| 1 | The two-party UTXO | **account**: an exchange account, and `GOAL.md` row 1 already uses it for everything a user holds. **position**: what the founder says in Japanese and approved on 22 November; "multi-leg position" is plain options language | **position** |
| 2 | The pooled margin | **shard**: a database fragment. **reserve**: says what it is, matches the model file `reserve.rs`, and joins the shard with the unbuilt "reserve behind pairs" | **reserve** |
| 3 | The two forms | **account of two / covered account**: every position is of two, and "covered" reads as insured. **bilateral / cleared**: the docs' own family names (`DESIGN-BILATERAL`, `ARCHITECTURE-CLEARING`, the name `docs/ARCHITECTURE.md` had then). **peer / reserve-backed**: clear but coined | **bilateral / cleared** |
| 4 | Where a side's margin sits | **in the box / behind**: the founder's frame. **isolated / cross**: what every CEX user knows. Note that one isolated margin covers all legs of one position | **isolated / cross** |
| 5 | The list of resting orders | **board**: unusual. **book**: KOB and CEX use it, and the command is already `book` (the reserve's "books" become "ledger") | **book** |
| 6 | Taking a gain out | **take**: means taking an order in KOB. **withdraw**: plain, and 引き出し is already used. **remove margin**: Binance's words | **withdraw** |
| 7 | Japanese for liquidation and clearing | 清算 for liquidation (Binance and Bybit Japan say 清算価格) with クリアリング for clearing; or ロスカット for liquidation with 清算 for clearing | **清算 = liquidation, クリアリング = clearing** |
| 8 | The Executor's jobs | **carry, watch, front**: the founder's verbs. **match, keep, watch, front**: KOB's matcher and keeper split "carry" in two | **KOB's split** in commands (`--jobs`), "carry" as the summary word in prose |

## 7. What I did not read

- **KOB:** I read the README, the user guide, the FAQ, the repository map, the CLI README, and the opening sections
  of `matcher.md`, `order-types.md`, `template-retirement.md` and `ops/executor.md`. I did not read the web app's
  source (`web/src`), `REFERENCE.md`, `api.md`, `api-reference.md`, `packages/` or the x402 specs. I took the web's
  labels from the user guide's quotations.
- **KPF documents I did not read whole:** `ARCHITECTURE.md` and `DESIGN-COMMITTEE.md` (searched and
  counted only); `DESIGN-BILATERAL-STEP1/2.md`, `DESIGN-STEP2-LEGS.md` and `THREAT_MODEL-WHOLE.md` beyond their
  first sections; `RUNBOOK.md` beyond its headings; every `RESEARCH-*` file, and the records.
- **KPF code and tools:** I read the scripts' header lines and entry names only, not their bodies. I read the
  dispatcher and HELP, but not the bodies of `acmds.rs`, `twocmds.rs` or `tcmds.rs`. I did not read the legacy
  contracts, `tools/feed`, or the `run/` scripts.
- **Not built or run:** no cargo was run. Whether a contract name enters the bytes was inferred from the
  compiler's dispatch-tag code and is to be confirmed by `kpf-artifacts check`.
- **Counts:** these are word matches, not meanings. For example, "step" and "take" carry several senses, so their
  occurrence estimates are upper bounds.

## 8. Decided (3 December 2026)

The founder left the choice of words to the author ("choose by your own standard; it reads well"), and agreed
to the list when it was shown. The vocabulary of section 2 is adopted as it stands, with section 6's choices
taken as picked there:

| | Decided |
|---|---|
| The thing a user holds | **position** (Japanese: ポジション). "Account" is no longer said of it |
| The two forms | **bilateral position** (both sides isolated) and **cleared position** (the user isolated, the clearing party cross) |
| A side's margin | **isolated** (in the position) or **cross** (in that party's reserve) |
| The pooled margin behind many positions | **reserve** (控え); its holder is a **clearing party** (クリアリング役). **"Shard" is not kept**, in English or in Japanese: the thing stays, the word goes |
| Liquidation | **liquidate** / liquidation (清算); "step" and "liq" go. Clearing is クリアリング in Japanese, so that 清算 means one thing |
| A gain taken out | **withdraw** (引き出し); KOB keeps "take" for an order taken |
| The committee's words | **committee**, **member**, **oracle fee**, **fee pool**, **dispute period**, as approved on 22 November |
| The order book | **book** (板) |
| "Note" | always qualified: price note, ledger note, vault note |
| An Executor's jobs | matcher, keeper, watcher, fronter in commands; "carry" in prose |
| Commands | `kpf <object> <verb>`, the form read from the file (section 4) |

**How it is done**: batch 1 (section 5.2: commands, flags, the feature's name, Rust names, the help and a test
that holds the help to the dispatcher, the documents, the Japanese glossary; no compiled byte) as one change
by itself, after step 2 is pushed and before step 3 begins; batch 2 (section 5.3: entries' names and the
scripts' file names) with the next library. No alias of an old name is kept. Records of live runs and of
reviews are not rewritten: each gets a pointer to this table at its head.

**Who holds a reserve** (said after the founder's question, the same day: "so it is the one that runs a reserve
passively?"). A reserve is the object; whoever holds one is a participant that is cross. The two ways to run
it have a word each, by what the holder DOES and not by what it holds: a **cross trader** chooses its own legs
and their time (active); a **clearing party** takes the other side of what comes, by its terms, and is paid a
spread and a holding fee (passive). Both are held to the same requirement and watched alike. Today only an
owner that signs each entry exists; a reserve that takes entries by rule is research (`RESEARCH-PASSIVE-SHARD.md`
and its review: not yet a form).

## 9. Amended, 3 December 2026

A reader's comments on sections 2 and 8, accepted the same day, and the founder's own words for the parties. They
hold over sections 2 and 8 where those differ; the rest of this page stands as written.

1. **Reserve in Japanese is リザーブ**, everywhere (section 8 said 控え). The founder says リザーブ.
2. **"Clearing party" names a way of running a reserve, not a thing built apart.** Nothing in the scripts tells a
   clearing party from a cross trader: today every reserve's holder signs each entry itself (by hand or by its
   tool's loop), and a reserve that takes entries by rule is research, not built. Where a mechanism is described,
   the words are the scripts' own: the reserve, and its holder (or owner). "Clearing party" is used where the role
   is meant (whoever takes the other side of what comes, by its terms, for a spread and a fee), "cross trader" for
   one that chooses its own legs, and "the reserve's holder" where either may be meant.
3. **"Cleared position" is not used.** In finance "cleared" says that a clearing house guarantees the trade; here
   the other side is one party, and where its reserve runs out the user is not paid. The form's name is
   **reserve-backed position** (Japanese: リザーブ相手のポジション): the user's side isolated, the other side cross,
   backed by that party's reserve and by nothing more. The two forms are the **bilateral position** (both sides
   isolated) and the **reserve-backed position**. Where the form is introduced to a reader, one sentence says the
   limit: the user is paid as far as that reserve holds. In code: `reserve-backed`, `ReserveBacked`.
4. **`GOAL.md` line 35**, which made clearing parties executors, is corrected to the roles (an Executor holds no
   position), with a dated note. `DESIGN-JUDGE-FROM-SEATS.md` about line 319 is in a review section (a record):
   it is left and listed. The command that takes offered positions for a reserve (`kpf offer sweep`, and the job
   `take` of `kpf executor run`) is the reserve's holder's own tool acting with the holder's key: the help and the
   documents say so; it is not an Executor's act.
5. **Pot in Japanese is 証拠金合計** (not 壺). The English "pot" stays where it is short for "the two margins
   together".
6. **The three parties in Japanese** (the founder's words): **利用者** (participant; not 参加者), **執行者** (the
   Executor; the English word stays "Executor"), **委員会** (the committee). The judge (審判) is a mechanism and
   not a party. The founder's summary: "with the reserve or without, with a fee or without, are the only switches
   in code; active and passive are ways of running, not things in code; so the parties are three: participants,
   Executors, the committee."

## 10. Batch 2: the scripts' names and entries, as done

Done with the next library (section 5.3). Every current script has its final name, file and contract, by the pattern `Kpf<Scope><Verb>[Qualifier]`, with one change from 5.3: the scope of the reserve-backed position is `Backed` (not `Cl`: "cleared" is not used, section 9, 3; the Rust module is `backed.rs`). The scopes: `Bi` (bilateral position), `Backed` (reserve-backed position), `Res` (reserve), `Order`, `Offer`, `Bid`, `Stmt` (statements of any form, and the position of 138 bytes that no reserve backs), `Price`, `Lib`, `Fee`. Qualifiers are words: `Part`, `Called`, `Option` (a leg or row with an expiry: the old `D`), `OneLeg`, `Many` (two to six legs: the old `All`), `Empty`, `Both`, `Token`, `Offered`. A name is judged by whether a newcomer who knows the glossary would guess what the script does. The committee's four scripts (`KpfCommittee`, `KpfEpochTable`, `KpfExit`, `KpfCharge`) keep their names, and so does everything under `contracts/legacy/` and behind the feature `legacy` (the thin position family's 26 among them: `KpfTAdd`, `KpfTSettle`, ...).

An answerer of a statement is named by the point it answers where one script answers that point for every kind (`AnswerRow`, `AnswerPrice`), and by the statement's kind where point 0 has a script a kind (`AnswerWithdraw`, `AnswerClose`, `AnswerSplit`, ...). A script that ends a statement as not within the rule, its stater's bond lost, voids it (`Void`), as `KpfTKind`'s `wrong` became `void` in 5.3.

### 10.1 The scripts, old and new

**The objects' scripts** (3)

| Old | New | Entries renamed | What it does |
|---|---|---|---|
| `KpfSlot` | `KpfObject` |  | The one script of every object (an object is any state output) |
| `KpfNote` | `KpfPriceNote` |  | A price note: a signed price written once, cited by anyone |
| `KpfFeePool` | `KpfFeePool` |  | Where a library's oracle fees gather (kept: already scope and noun) |

**Price notes, fees and the library (`Price`, `Fee`, `Lib`)** (6)

| Old | New | Entries renamed | What it does |
|---|---|---|---|
| `KpfTNote` | `KpfPriceWrite` | `note` → `write` | Writes a price note from the committee's epoch table |
| `KpfTDay` | `KpfPriceWriteExpiry` |  | Writes the price note of an option's expiry, which stays |
| `KpfTCite` | `KpfPriceCite` |  | Holds that a chain block accepted a price note |
| `KpfTSweep` | `KpfFeeSweep` |  | Moves what a script copy gathered to the fee pool |
| `KpfTPay` | `KpfFeePay` |  | Pays the fee pool to the committee's members by weight |
| `KpfTCopy` | `KpfLibCopy` |  | Writes more script copies of the library |

**Statements, and the position of 138 bytes that no reserve backs (`Stmt`)** (11)

| Old | New | Entries renamed | What it does |
|---|---|---|---|
| `KpfTChange` | `KpfStmtState` |  | States a change of a position or a reserve, with a bond |
| `KpfTChangeSettle` | `KpfStmtApply` | `settle` → `apply` | Applies a statement nobody disputed within the dispute period |
| `KpfTChangeDispute` | `KpfStmtDispute` |  | Disputes a statement whole, and lets an unanswered dispute lapse |
| `KpfTChangeLate` | `KpfStmtVoid` | `late` → `void` | Voids a statement that landed outside its time |
| `KpfTPoint` | `KpfStmtDisputePoint` |  | Disputes one point of a statement; lapses or dismisses it |
| `KpfTKind` | `KpfStmtVoidWrongKind` | `wrong` → `void` | Voids a withdrawal of kind 1 stated on a position it is not of |
| `KpfTTake` | `KpfStmtAnswerWithdrawTwoLegs` |  | Answers a withdrawal (kind 1) on a position of two legs, by the committee's prices |
| `KpfTStepRow` | `KpfStmtAnswerRow` |  | Answers a point 2i - 1: row i of a statement's trace |
| `KpfTStepPrice` | `KpfStmtAnswerPrice` |  | Answers a point 2i: the price of row i, by a citation |
| `KpfTStepEnd` | `KpfStmtAnswerWithdraw` |  | Answers point 0 of a withdrawal (kind 2) on a position of 138 bytes |
| `KpfTStepLiq` | `KpfStmtAnswerClose` |  | Answers point 0 of a partial liquidation (kind 3) or a leg's close (kind 4) |

**The reserve (`Res`)** (28)

| Old | New | Entries renamed | What it does |
|---|---|---|---|
| `KpfTShardOpen` | `KpfResOpen` |  | Opens a reserve through an anchor of the registry |
| `KpfTShardEnd` | `KpfResAnswerWithdraw` |  | Answers point 0 of a reserve's withdrawal (kind 5) |
| `KpfTCallEnd` | `KpfResAnswerCall` |  | Answers point 0 of a call (kind 11) |
| `KpfTShardRow` | `KpfResAnswerRow` |  | Answers a point 1 to 4 of a withdrawal's or a call's trace: a row of the ledger |
| `KpfTShardPrice` | `KpfResAnswerPrice` |  | Answers a point 5 to 100 of such a trace: a price, by a citation |
| `KpfTShardRowD` | `KpfResAnswerRowOption` |  | Answers the point of an option row (a dated row) of such a trace |
| `KpfTCStep` | `KpfResCallClose` | `step` → `close` | Call close: closes one reserve-backed position of a called reserve |
| `KpfTCStep1` | `KpfResCallCloseOneLeg` | `step` → `close` | The call close of a position of one leg |
| `KpfTCallPay` | `KpfResCallPay` | `claim` → `pay`, `off` → `end` | Pays what a called reserve owes, and ends its call |
| `KpfTCallEnter` | `KpfResCallVoidOpenLeg` | `end` → `void` | Voids the opening of a leg that landed at or after a call's time |
| `KpfTDrawNote` | `KpfResVoidWithdrawByNote` | `end` → `void` | Voids a reserve's withdrawal by a ledger note that landed before it |
| `KpfTDrawEntry` | `KpfResVoidWithdrawByOpenLeg` | `end` → `void` | Voids a reserve's withdrawal by an opening of a leg that ended and is not undone |
| `KpfTRest` | `KpfResPayIou` | `rest` → `pay` | Pays an IOU as far as the reserve holds |
| `KpfTLeft` | `KpfResApplyLeft` |  | Applies the ledger note that one leg left a position |
| `KpfTLeftC` | `KpfResApplyLeftCalled` |  | The same, to a called reserve |
| `KpfTLeftD` | `KpfResApplyLeftOption` |  | The same, of one option leg |
| `KpfTLeftDC` | `KpfResApplyLeftOptionCalled` |  | The same, of one option leg, to a called reserve |
| `KpfTLeftAll` | `KpfResApplyLeftMany` |  | Applies the ledger note that two to six legs left a position |
| `KpfTLeftAllC` | `KpfResApplyLeftManyCalled` |  | The same, to a called reserve |
| `KpfTLeftAllD` | `KpfResApplyLeftManyOption` |  | The same, some of them option legs |
| `KpfTLeftAllDC` | `KpfResApplyLeftManyOptionCalled` |  | The same, some of them option legs, to a called reserve |
| `KpfTLeftVoid` | `KpfResVoidLeft` |  | Spends a ledger note of legs that no script applies |
| `KpfTLeftVoidD` | `KpfResVoidLeftOption` |  | The same, of an option leg |
| `KpfTMarkNote` | `KpfResApplyMark` |  | Applies the ledger note that a leg was marked |
| `KpfTMarkNoteC` | `KpfResApplyMarkCalled` |  | The same, to a called reserve |
| `KpfTRowIn` | `KpfResPutRowOption` |  | Puts an option row (a dated row) into the reserve's ledger |
| `KpfTRowOut` | `KpfResRemoveRowOption` |  | Removes an option row, or an expiry's leaf, from the ledger |
| `KpfTDayIn` | `KpfResWriteExpiry` | `none` → `fallback` | Writes the price of an expiry into the reserve's ledger, once |

**The reserve-backed position (`Backed`)** (19)

| Old | New | Entries renamed | What it does |
|---|---|---|---|
| `KpfTOpenC` | `KpfBackedOpen` |  | Opens a reserve-backed position through an anchor, with no leg |
| `KpfTAddC` | `KpfBackedDeposit` | `add` → `deposit` | Deposits to a reserve-backed position's margin, or to a reserve |
| `KpfTAddSpot` | `KpfBackedDepositToken` | `add` → `deposit` | Deposits tokens as margin: a token leg |
| `KpfTPass` | `KpfBackedHandOver` | `pass` → `handOver` | Hands the user's side over to another key |
| `KpfTJoinC` | `KpfBackedMerge` | `join` → `merge` | Merges two positions of one user under one reserve |
| `KpfTAcctEnd` | `KpfBackedCloseEmpty` | `end` → `close` | Closes a position that has no leg |
| `KpfTEnterS` | `KpfBackedOpenLeg` |  | States the opening of a futures leg (kind 10) |
| `KpfTEnterSD` | `KpfBackedOpenLegOption` |  | States the opening of an option leg |
| `KpfTEnterOff` | `KpfBackedCancelLeg` | `off` → `cancel` | Undoes the opening of a leg that ended |
| `KpfTCEnter` | `KpfBackedAnswerOpenLeg` |  | Answers point 0 of the opening of a leg |
| `KpfTCEnd` | `KpfBackedAnswerWithdrawClose` |  | Answers point 0 of a withdrawal, a close or a liquidation (kinds 7 to 9) |
| `KpfTCRow` | `KpfBackedAnswerRow` |  | Answers a point 2i - 1 of such a statement: a row |
| `KpfTCSplit` | `KpfBackedAnswerSplit` |  | Answers point 0 of a split (kind 12) |
| `KpfTCMark` | `KpfBackedAnswerMark` |  | Answers point 0 of a mark (kind 13) |
| `KpfTCTok` | `KpfBackedAnswerTokenOut` |  | Answers point 0 of a token leg's leaving or sale (kinds 14, 15); lapses a sale |
| `KpfTOwed` | `KpfBackedPayOwed` |  | Pays what a position owes its reserve, and applies the payment |
| `KpfTLegMerge` | `KpfBackedNet` | `merge` → `net` | Nets two futures legs of one market into one |
| `KpfTVaultPay` | `KpfBackedPayVaultNote` |  | Pays a vault note: the vault's tokens to the note's key |
| `KpfTDayLeg` | `KpfBackedExpireLeg` | `end` → `expire` | Expires an option leg at its expiry's price |

**Offers and bids (`Offer`, `Bid`)** (11)

| Old | New | Entries renamed | What it does |
|---|---|---|---|
| `KpfTOffer` | `KpfOfferPlace` | `offer` → `place` | Offers the user's side of a position for a price |
| `KpfTOfferTake` | `KpfOfferTake` |  | Takes a position that stands offered |
| `KpfTOfferPart` | `KpfOfferTakePart` | `part` → `take` | Takes whole units of an offered position of one futures leg |
| `KpfTOfferOff` | `KpfOfferCancel` | `off` → `cancel` | Cancels an offer |
| `KpfTBidOpen` | `KpfBidPlace` | `open` → `place` | Places a bid: coins that wait to take a side at a price |
| `KpfTBidFill` | `KpfBidHit` | `fill` → `hit` | Hits a bid with a whole position of one futures leg |
| `KpfTBidPart` | `KpfBidHitPart` | `part` → `hit` | Hits a bid with part of such a position |
| `KpfTBidOff` | `KpfBidCancel` | `off` → `cancel` | Cancels a bid |
| `KpfTHit` | `KpfBidHitOffered` |  | Hits a bid with an offered position, as its user signs |
| `KpfTMeet` | `KpfBidMatch` | `meet` → `match` | Matches a bid and an offer: nobody signs |
| `KpfTMeetPart` | `KpfBidMatchPart` | `part` → `match` | Matches what a bid still takes with part of an offered position |

**The bilateral position and its orders (`Order`, `Bi`; the feature `bilateral`)** (12)

| Old | New | Entries renamed | What it does |
|---|---|---|---|
| `KpfTPlace2` | `KpfOrderPlace` |  | Places an order for a bilateral position |
| `KpfTMatch2` | `KpfOrderMatch` |  | Matches two crossing orders into a bilateral position |
| `KpfTOff2` | `KpfOrderCancel` | `off` → `cancel`, `end` → `refund` | Cancels an order (its owner), or refunds it after its expiry (anyone) |
| `KpfTAdd2` | `KpfBiDeposit` | `add` → `deposit` | Deposits to either side's margin |
| `KpfTBoth2` | `KpfBiCloseBoth` | `both` → `close` | Close by both: both sides sign |
| `KpfTChange2` | `KpfBiState` |  | States a withdrawal, a liquidation or a close, with a bond |
| `KpfTStepEnd2` | `KpfBiAnswerWithdraw` |  | Answers point 0 of a withdrawal (kind 2) |
| `KpfTStepLiq2` | `KpfBiAnswerClose` |  | Answers point 0 of a liquidation (kind 3) or a close (kind 4) |
| `KpfTStepPrice2` | `KpfBiAnswerPrice` |  | Answers a point 2i: a row's price, by a citation |
| `KpfTPass2` | `KpfBiHandOver` | `pass` → `handOver` | Hands a side over to a newcomer |
| `KpfTGather2` | `KpfBiMerge` | `gather` → `merge` | Merges two bilateral positions of the same two keys |
| `KpfTNet2` | `KpfBiNet` |  | Nets two legs of one market |

90 scripts: 78 of the default build (75 operations and 3 objects' scripts) and 12 of the feature `bilateral`; 89 renamed (`KpfFeePool` stays). 36 entries renamed in 34 scripts.

### 10.2 The entries

5.3's table, and where the vocabulary asked for more (the entries that stay: `release`, `answer`, `state`, `dispute`, `lapse`, `dismiss`, `go`, `apply`, `void`, `cite`, `write`, `copy`, `more`, `sweep`, `pay`, `put`, `out`, `price`, `open`, `take`, `hit`, `match`, `place`, `net`, `reclaim`):

| Old | New | Scripts | Why |
|---|---|---|---|
| `note` | `write` | `KpfPriceWrite` | a note is always qualified; the act is the command's (`price write`) |
| `settle` | `apply` | `KpfStmtApply` | 5.3 |
| `late` | `void` | `KpfStmtVoid` | 5.3 |
| `wrong` | `void` | `KpfStmtVoidWrongKind` | 5.3 |
| `step` | `close` | `KpfResCallClose`, `KpfResCallCloseOneLeg` | 5.3 (call close) |
| `claim` | `pay` | `KpfResCallPay` | 5.3 |
| `off` | `end` | `KpfResCallPay` | "off" is retired; the call ends (2.5: "until the call is paid or the call ends"), `reserve call-end` |
| `end` | `void` | `KpfResCallVoidOpenLeg`, `KpfResVoidWithdrawByNote`, `KpfResVoidWithdrawByOpenLeg` | it voids a statement (a stater's bond lost), as `wrong` does |
| `rest` | `pay` | `KpfResPayIou` | it pays an IOU ("note of the rest" is retired) |
| `none` | `fallback` | `KpfResWriteExpiry` | 5.3 |
| `add` | `deposit` | `KpfBackedDeposit`, `KpfBackedDepositToken`, `KpfBiDeposit` | deposit replaces add (2.3) |
| `pass` | `handOver` | `KpfBackedHandOver`, `KpfBiHandOver` | 5.3 |
| `join` | `merge` | `KpfBackedMerge` | 5.3 |
| `end` | `close` | `KpfBackedCloseEmpty` | the act is a close (`position close`); "end" as a verb is retired |
| `off` | `cancel` | `KpfBackedCancelLeg`, `KpfOfferCancel`, `KpfBidCancel`, `KpfOrderCancel` | 5.3 |
| `merge` | `net` | `KpfBackedNet` | 5.3 |
| `end` | `expire` | `KpfBackedExpireLeg` | the act is `leg expire` |
| `offer` | `place` | `KpfOfferPlace` | the act is `offer place` (2.2) |
| `part` | `take` | `KpfOfferTakePart` | "part" is retired (partial fill); the act is a take, the script says Part |
| `open` | `place` | `KpfBidPlace` | place replaces `bid-open` (2.2) |
| `fill` | `hit` | `KpfBidHit` | 5.3 |
| `part` | `hit` | `KpfBidHitPart` | the same: a hit, the script says Part |
| `meet` | `match` | `KpfBidMatch` | 5.3 |
| `part` | `match` | `KpfBidMatchPart` | the same: a match, the script says Part |
| `end` | `refund` | `KpfOrderCancel` | 5.3 |
| `both` | `close` | `KpfBiCloseBoth` | the act is close by both (2.3); the script says Both |
| `gather` | `merge` | `KpfBiMerge` | 5.3 |

An entry's name is in its dispatch tag (5.1), so these scripts' bytes change by their tags; no size changes (10.6).

### 10.3 The scripts' parameters

A parameter's name is in no byte (5.1); these were renamed where a retired word named a field of a state, so that a script's field, its Rust field and its flag are one word. The header of each script lists them so.

| Old | New | Scripts |
|---|---|---|
| `claimer` | `stater` | 34 scripts of statements |
| `window` | `disputePeriod` | 33 scripts of statements |
| `late` | `maxDelay` | 33 scripts of statements |
| `way` | `direction` | `KpfBidPlace`, `KpfOrderPlace`, `KpfOrderCancel` |
| `limit` | `price` | `KpfOrderPlace`, `KpfOrderCancel` |
| `ask` | `counterMargin` | `KpfOrderPlace`, `KpfOrderCancel` |
| `keep` | `marginCap` | `KpfOrderPlace`, `KpfOrderCancel` |
| `least` | `minFill` | `KpfOrderPlace`, `KpfOrderCancel` |
| `endAt` | `expiry` | `KpfOrderPlace`, `KpfOrderCancel` |

Kept: `slotLen` and the function `slotOf` (an object's script length; a function's name is not a parameter, and the two are renamed together or not at all), `who`, `ageb`, the per-side abbreviations of `KpfOrderMatch` (`la`, `lkeep`, `ln`, `le`, ...), and `floor`, `cmax`, `fmax`, `upto` of a bid.

### 10.4 The files' kinds and keys

An object file says its kind, and the tool finds files by it. No old kind or key is read: objects on the earlier libraries are worthless, and every library is made anew after this batch.

| Old kind or label | New |
|---|---|
| covered account | reserve-backed position |
| account | position |
| shard | reserve |
| note that legs left | ledger note that legs left |
| note of the rest | IOU |
| note that a leg was marked | ledger note that a leg was marked |
| ticket of a token leg | vault note of a token leg |
| note of a payment of what an account owed | ledger note of a payment of what a position owed |
| marked account | marked position |
| note that a leg did not enter | ledger note that a leg did not open |
| steps note | ledger note of a call close |
| stated draw | stated withdrawal |
| disputed draw | disputed withdrawal |
| order of two | bilateral order |
| account of two | bilateral position |
| anchor of two | bilateral anchor |
| statement of two | bilateral statement |
| disputed statement of two | disputed bilateral statement |
| stated change | statement |
| stated entry | stated leg opening |
| day's note | expiry's price note |

The labels of a transaction's inputs and outputs (shown by `--dry-run`) took the same words ("account" is "position", "shard" is "reserve"). Kept: "claim" (what a called reserve owes a key: the ordinary sense), the kinds of the thin position family's objects (`thin.rs`, legacy), and the committee's and the earlier families'.

| Old key | New key | What it holds |
|---|---|---|
| `two` | `bilateral` | a bilateral object's state; the form is read from it (`kpf show`, the verbs of both forms) |
| `clearing` | `backed` | the state of an object of the reserve-backed family (a position, a reserve, a note, an offer, a bid, a statement) |
| `books` | `ledger` | the leaves of a reserve's tree of option rows |

### 10.5 The state fields (Rust)

Renamed at their definitions and at every use the compiler found, in both builds:

| Struct | Old | New |
|---|---|---|
| `BilateralOrder` (`bilateral.rs`) | `way`, `limit`, `ask`, `keep`, `least`, `end` | `direction`, `price`, `counter_margin`, `margin_cap`, `min_fill`, `expiry` |
| `Bilateral` (`bilateral.rs`) | `at_will`, `a_time`, `b_time`, `dispute_daa` | `cooldown`, `a_cooldown`, `b_cooldown`, `dispute_period` |
| `BilateralTerms` (`bilateral.rs`) | `dispute_daa` | `dispute_period` |
| `Position` (`thin.rs`) | `dispute_daa`, `expiry`, `a_min_counter`, `b_min_counter` | `dispute_period`, `cooldown`, `a_counter_margin`, `b_counter_margin` |
| `Reserve` (`reserve.rs`) | `dispute_daa`, `expiry` | `dispute_period`, `cooldown` |
| `Statement` (`thin.rs`) | `window`, `late` | `dispute_period`, `max_delay` |
| `Bid` (`backed.rs`) | `way` | `direction` |

`Position.cooldown` and `Reserve.cooldown` were `expiry`: the time before which nothing at will happens (forms.md, 84..93), not an expiry. `past_end` (an order's check) is `past_expiry`. Kept: `XTerms.late_daa` (the terms are the frozen cross family's struct, `cross.rs`, shared with it) and the fields of the legacy structs (`ThinPosition`, `Template`, `Market`, `Cross`).

### 10.6 The builders named after scripts

104 functions of `thin_build.rs` and `bilateral_build.rs` take the new scripts' names or the vocabulary's words, for example: `step_end` → `answer_withdraw`, `step_row` → `answer_row`, `meet_as` → `bid_match_as`, `bid_fill` → `bid_hit`, `change_settle` → `stmt_apply`, `change_late` → `stmt_void`, `kind_wrong` → `void_wrong_kind`, `c_end` → `backed_answer_withdraw_close`, `c_enter_state` → `open_leg_state`, `enter_off` → `cancel_leg`, `claim_pay` → `call_pay_iou`, `call_off` → `end_call`, `call_end` → `answer_call`, `draw_note_left` → `void_withdraw_by_note_left`, `day_in` → `write_expiry`, `day_end` → `expire_leg`, `left_apply_dc` → `apply_left_option_called`, `vault_pay` → `backed_pay_vault_note`, `two_merge` → `bilateral_merge`, `bilateral_answer_end` → `bilateral_answer_withdraw`. The whole map is kept with the change, outside the repository, as batch 1's was. The builders of the frozen thin position family keep theirs.

### 10.7 What the bytes show

The renamed files and contracts alone changed no compiled byte: all 90 scripts compiled to the bytecode and the template hashes of `932d288` (the artifacts' JSON changes only by the contract's name). With the entries renamed, each old artifact (`git show 932d288`) was compared with the new one byte for byte: 34 scripts differ, in 144 bytes, every one of them inside a 4-byte dispatch tag of a renamed entry, at its place (36 tags, all four bytes of each). No script's size moved, so no pinned size changed. The parameters' and comments' changes moved nothing further. Every code line of every script is its line at `932d288` with only the contract's, the entries' and the listed parameters' names changed. The legacy and the committee's artifacts are as they were.

At this point the default build passed 966 tests and the build with `bilateral` 1,118, none failed (966 and 1,118 at `932d288`); `kpf-artifacts check` passes in both; `python tools/check-sil-comments.py` finds no error.

### 10.8 Chosen here, and left

Chosen where 5.3 or the vocabulary did not decide:

- `Backed` for the reserve-backed position's scope, as asked (5.3 said `Cl`).
- `KpfPriceWrite` for `KpfTNote`, not 5.3's `KpfPriceNoteWrite`: the verb follows the scope, as in every other name, and the command is `price write`; its expiry's twin is `KpfPriceWriteExpiry` (`price write-expiry`).
- `KpfSlot` is `KpfObject` ("slot" as a noun is retired, 2.9) and `KpfNote` is `KpfPriceNote` (a note is always qualified). `KpfFeePool` is already scope and noun, and stays.
- The scripts of the position of 138 bytes that no reserve backs (`KpfTStepEnd`, `KpfTStepLiq`, `KpfTTake`, `KpfTKind`) and the answerers every form shares (`KpfTStepRow`, `KpfTStepPrice`) are `Stmt`: that position is neither form of 9, 3.
- Statement-ending scripts whose stater loses its bond void it (`KpfStmtVoidWrongKind`, `KpfResVoidWithdrawByNote`, `KpfResVoidWithdrawByOpenLeg`), as 5.3 made `wrong` into `void`; `KpfResCallVoidOpenLeg` voids an opening that landed in a call.
- `KpfTCEnd`, which answers point 0 of a withdrawal, a close and a liquidation, is `KpfBackedAnswerWithdrawClose` (the bilateral form has a script for each: `KpfBiAnswerWithdraw`, `KpfBiAnswerClose`).
- `KpfTAddC` deposits to a reserve-backed position or to a reserve (both 171 bytes) and is `KpfBackedDeposit`.
- Qualifiers: `Many` for the old `All` (two to six legs), `Option` for `D`, `Called` for `C`, `OneLeg` for `1`, `Empty` for a position with no leg, `Both` for a close by both, `Token`, `Offered`.
- Entries beyond 5.3 (10.2): `note` is `write`, `add` is `deposit`, `end` is `close`, `void` or `expire` by what it does, `KpfResCallPay`'s `off` is `end` (the call ends; `reserve call-end`), `rest` is `pay`, `offer` and `open` are `place`, `part` is `take`, `hit` or `match`, `both` is `close`.
- Step 3's two new scripts (`DESIGN-STEP3-OFFERED.md`) are `KpfOfferPlaceBilateral` and `KpfOfferTakeBilateral`: `KpfOfferPlace` and `KpfOfferTake` are the reserve-backed position's.
- File keys: `clearing` is `backed` (the family of the reserve-backed position and the reserve; "cleared" is not used, 9, 3). The partial transaction's format is `kpf-position-partial/1`; an expiry's price note's file is `*-expiry-price-note.json` with its key `expiry`.
- The builder of `KpfBackedPayVaultNote` is `backed_pay_vault_note`: a test's own helper is `pay_vault_note`.

Left, and why:

- The scripts' `slotLen` and their function `slotOf` (a function's name is not a parameter; the two go together), and their locals (`lateness`, `shard`): 5.1's rule changes only what the batch names.
- `XTerms.late_daa`: the terms are the frozen cross family's struct (`cross.rs`), shared with it. The legacy structs' fields, and code behind `legacy`, which no build compiled here (the legacy build is frozen).
- The names of scripts never built that papers plan or recall (`KpfTFill2`, `KpfTOut2`, `KpfTAgree2`, `KpfTLegAdd`, `KpfTBid`, ...): they are named by this pattern when they are built. Review sections and records keep their names.
- The kind "claim" (what a called reserve owes a key: the ordinary sense) and the kinds of the thin position family's objects.
- `ARCHITECTURE.md` 15.13, 15.14 and 15.24 describe the offer's and the bid's entries as they were before each became a script of its own (`off`, `fill`, `meet`); their scripts' names were renamed, their entries' prose left as the journal of its day.
- The Rust comments of the tests (about 190 files) were renamed by rule in batch 1 and read by nobody; the reading pass read the sources' comments, messages and help.

