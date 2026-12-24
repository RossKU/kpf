# Principles (read before anything else; one page)

What the founder decided on 2 and 3 December 2026, in the founder's own sentences where they are on record. Where
another document, a comment or the code says otherwise, this page holds and the other is a gap to close: it is never
explained as the design. A rule that is replaced is deleted, not kept beside the new one ("keeping it is confusing").

Status: drafted by the tool's writer from the founder's words on 3 December 2026 (not a page that stood before);
line 8 as the founder corrected it that day; the other lines **await the founder's reading**.

## 原則（創業者の言葉）

1. **当事者は 3 つだけ**: 利用者・執行者（Executor）・委員会。「業者」という当事者はいない。
2. **ポジションは必ず利用者と利用者の間のもの。**「リザーブ相手」という種類の相手は存在しない。
3. **コード上のスイッチは 2 つだけ**: リザーブの有無（各側が証拠金を箱の中に置くか、自分のリザーブで支えるか）と、
   保有手数料の有無。能動・受動は運用の言い方で、コード上の物ではない。
4. **リザーブは誰でも選べる。** 大きな持ち主が 1 人で数十人の相手になるのは構わないが、それは規模であって身分ではない。
5. **「引き受ける」役割はない。** 保有手数料は役割への対価ではなく、入るときに 2 人が合意する符号付きの数字 1 つ。
   動くのは差額だけ。どの組み合わせでも同じ決まり。
6. **9 割は利用者どうし、残りを取りたい人が取る。** 取る人は役割で、誰でもなれる。
7. **骨格を先に。** 4 つの組み合わせ（リザーブの有無 × 手数料の有無）を 1 つの入口から選べることが、機能の追加より先。
8. **証拠金の置き方は側ごとに選べ、どちらでもポジションを持てる。** 利用者は、箱に証拠金を置く形（相対）でも、
   自分のリザーブで支える形でも、ポジションを持てる。箱に置く形では、ポジションの間の証拠金を自分の意思で手動で
   配分し直すやり方を受け入れる。複数の相手と個別にレッグを組むことを、どちらか一方の形に限らない。

目標は `GOAL.md` の一文のまま: 「清算機関のサービスを、清算機関なしで」。置かないのは、他人のために清算する役割の当事者。

## The same, for whoever writes code or documents here

1. Three parties: participants, Executors, the committee. No dealer, no house, no clearing party.
2. Every position is between two participants. A reserve is where one side keeps its margin; it is not a kind of
   counterparty.
3. Two switches in code and no more: with a reserve or without (each side: its margin in the position, or behind in
   its own reserve), with a holding fee or without. Active and passive are ways of running, not things in code.
4. Anyone may hold a reserve. Size is not a role.
5. Nobody is paid for a role. A holding fee is one signed number the two sides agree at entry; only the net moves; one
   rule for every combination.
6. Nine tenths between participants; whoever chooses takes what nobody matched.
7. The skeleton first: the four combinations chosen from one entrance, before features.
8. Where a side keeps its margin is that side's choice, and a participant holds positions either way: its margin in
   the position, or behind in its own reserve. With margins in positions, a participant moving its margin between its
   positions by its own hand is accepted. Legs with several counterparties, each its own, are not kept to one of the
   two ways.

The goal is `GOAL.md`'s sentence as written: the services of a clearing house with no clearing house. What is not
kept is a party whose role is to clear for others.

## Words not to write, and what to write instead

| Not | Instead |
|---|---|
| 業者, dealer, house, market maker (as a party), clearing party, cross trader | 利用者 / participant; where the reserve matters: "リザーブで支える側", "the side backed by a reserve", "the reserve's holder" (a participant) |
| リザーブ相手（のポジション）, "against a reserve", "the user and the holder" as two kinds | "片側がリザーブのポジション", "a position with one side behind a reserve"; side A, side B |
| 引き受ける, carries / takes on the other side (as a role), "is paid for carrying" | "合意した保有手数料", "the fee the two sides agreed" |
| "the user always pays", "a user is never paid" (as a rule) | "not built" for a direction that is not built |
| 口座, account (for a position) | ポジション / position |

## Where the code is not yet so (gaps, not rules)

- Three kinds of position and no more (the founder's decision of 7 December 2026): both margins in the position (183
  bytes); one side in the position and one behind its own reserve; both behind their own reserves (these two of 249
  bytes; docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9). The 171-byte family (one side behind a reserve, side A fixed as
  the side in the position and side B as the side behind) moved to `contracts/legacy/` on 7 December 2026 by the
  founder's decision, ahead of porting its features to the 249 form: every command and flag of it is refused, and no
  loop or reader follows it (docs/DESIGN-RESERVE-SOUND.md, "As built, the 171 family to legacy"). Bids are
  not built on the live forms until rebuilt on the 249 form. Options are built on the 183 form (docs/DESIGN-OPTIONS.md,
  "As built, O1": the committee that writes day tables; the seven scripts of a series' match, the statement, its answers
  and the companion that computes R, in the library of 86 with the four of O2, the four of O3a and the three of O3b; the command line of a series; the loop's duties on an option
  position: its statements judged, disputed, answered, applied and voided, the other side liquidated by R, the position
  closed at its day at a day note's price, the coins added before the day, the holder's line written and the writer's
  surplus withdrawn where its owner says; with job `days`, a series' order ended at its expiry, the roll in the day's
  epoch and the day note written; the registry's folder and the Indexer keeping a series' orders, its positions and
  statements, its matches and closes at the day, and the day notes), of one option leg a position; a side of it sold before the day by a note or a hand-over, or the position closed by both
  (docs/GOAL-COVERAGE.md, H1; with a side behind a reserve the side in the position is sold so, and the option closed by
  both: docs/DESIGN-H3-H4.md); and of O2 ("As
  built: before O2, the migration, and O2"), a futures market's book moved to the committee that writes day tables, the
  merge of a position of options with futures or with options of the same two (two to five legs, a companion of several
  legs and its ends) and its ended options settled and dropped at their day; and of O3a ("As built, O3a", library of
  83), the holder behind its own reserve: a position of 249 bytes of one option leg, the holder's order naming its
  reserve and paying the premium and a least out of its own coins, the reserve not spent, the writer in the position
  measured by R with its whole gain (its withdrawal, its step by the holder's key, either side's close from the day), the
  payoff paid into the holder's reserve by a note of no legs; and of O3b ("As built, O3b", library of 86), the writer
  behind its own reserve: its order naming its reserve, firm as a futures order behind one, taken by a match whose take
  writes the series' row into the reserve (a written call short at K, a put long at K, the premium in, the floor at K
  and the premium), the holder in the position (its order facing a reserve) marking its gain out of the reserve near the
  option's floor, its line worthless, a close's note asking the reserve the payoff (its floor at once, the rest whole or a
  claim), anyone's close of the writer's side behind a called reserve; and of O3c ("As built, O3c", no script), the
  taker that values a writer's order behind a reserve (`buy` and the loop's job take: Black's value at three quarters of
  the market's five-minute realized volatility, taken only below it by more than 0.1 KAS), the reserve owner's loop
  applying the written and held options' notes and ending its own writer's orders a taker would take, firm, and the
  Indexer reading O3a and O3b; not both behind. Token
  legs are built on the 183 form (step T1,
  docs/DESIGN-TOKEN-LIVE.md, "As built, T1") and on the 249 form with one side behind, the token the margin of the side
  in the position (step T2, "As built, T2"; a reserve holds no token, so a position of both sides behind takes none):
  one a position, one side's margin, counted for its standing and never for a coin out, its end paying that side's
  coins first and then its tokens, the units owed to a side behind to its owner's key, not into its reserve (a
  ticket's close among its ends on the 183 form; the 249 form takes no ticket). On the 183 form a token position is withdrawn from by its side's own key (step T3.1, "As built, T3": the mark of
  that form, a part of a futures leg, the token leg leaving with every unit paid back), the floor counting no token and
  both lines counting it; on both forms a side is handed over with its tokens, and offered and taken by a note (on the 249 form
  the side in the position alone); on the 183 form it is liquidated in steps, what a side's coins do not pay paid in its tokens
  (docs/DESIGN-H3-H4.md). Its merges and nets are not built, nor a withdrawal, a step or a ticket on the 249 form
  (docs/GOAL-COVERAGE.md, H7, H12). Parts are built on both forms (a part is
  the side's own withdrawal (183) or mark (249) that cuts one leg by at least the least, from the one exit, `position
  exit --units N`, and pays the other side, where it is in the position, its margin on the cut units: review IR19):
  with both margins in the position, any leg of it, one with a holding fee by reading alone, no test of it at the
  engine (docs/DESIGN-PORTS-LIVE.md, "As built, parts on the 183 form
  (P1)"); with a side behind a reserve, with a holding fee or without, of a position of one leg in all three
  cells and of two to four legs with one side behind, every reserve behind
  taking the piece out at the new entry ("As built, parts on the 249 form (P2)"); of several legs with both sides behind not, and parts sold to a
  newcomer are dropped for good; marks are built in their first three steps
  (one leg, with a holding fee or without, one side behind or both: docs/DESIGN-MARK-LIVE.md, "As built, step 1", "As
  built, step 2: fee legs" and "As built, step 3: both sides behind"; with both behind, beside
  `KpfResSettleBilateral`), and of two to four legs, one a market, with one side behind (`KpfBiApplyWithdrawLegsBehind`);
  several legs with both behind are not. A library written before the present one is not read: its positions are
  operated and closed with the tool of its own scripts' bytes (docs/DESIGN-SPLIT.md, decision 274).
- The 249 form is the shape's entry and end, uncalled, with part payments to a key: it is entered by a match (a side
  behind a reserve only through its own order that stood a minute in the clear, which anyone may take first, the
  reserve's output and the copies of the scripts its match runs 2 s untouched, the order firm two minutes and refunded
  by anyone from its expiry: the exposure rule; a `buy` with a reserve rests its order and says so; the loop of a
  side facing a reserve takes that reserve's order off the market), added to by a side in the position, and ended by a
  close, a liquidation or a close by both (which asks a reserve nothing: a gain a reserve owes closes by a statement), in all
  three cells (A behind, B behind, both). Each leg keeps a floor in the reserve behind it (5 % of what it was entered at,
  or the maintenance where higher, and thirty days of a fee the reserve pays), which the reserve holds beyond what it
  owes at every take, a hedge too, keeps at a withdrawal, and pays at once at the leg's end, called or not. A reserve of this form takes no
  statement: no statement calls it (a note it cannot pay does); its owner adds to it, and withdraws at once while it owes nothing, keeping what every
  unit it backs is worth at its market's limit, no gain of its own counted (review T39: a withdrawal stated at prices
  counted gains a side in the position could not pay; on a market whose limit is the price cap, the owner closes its
  legs first). Its positions hold one to six legs, of one market, or of up to four markets where every order behind
  them carried the mark (the tool's default; `--market-only` keeps one market), merged (across markets only between
  marked positions) and netted within a market (two opposite legs set off, the pieces leaving each reserve by a note),
  stated at a price a leg, each its market's at one grid time, with a holding fee or without (thirty days of a fee a reserve pays held in
  it; beyond them a note that asks more than that reserve holds free pays nothing and calls it). A side is handed over or offered and taken (the side that stays signing
  wherever the side's backing changes, or the plain form: the leaver closes, the newcomer enters) by a newcomer in the
  position, from a leaver in the position or behind (a leaver behind paid into its reserve, which is shown and holds
  what its owner's withdrawal keeps, else the plain form); a newcomer behind a reserve enters by a match. A reserve that cannot pay in full is called by the
  note it cannot pay, or by the note, of one leg or several, whose own move asks more of the rows the reserve keeps on
  the note's side, of every market, each as a part of what its legs were entered at, than the reserve then holds free
  (no price is said for a whole reserve: one market's move is taken for the others, so a reserve with legs in several
  markets can be called while it could pay, and is then brought back by anyone before any share), its positions ended
  one by one at their own prices (by either side, or once it is called by anyone, the reserve shown; anyone's close
  judged for whoever states it), and every claim paid as due, rows open or not, what it asks where it is counted whole, else the same multiple of its
  floor as every other claim not counted whole, never more than it asks, never first come, a part below a note's least
  swept only once its level is final (or the claim thirty days old) and the last claim ending the call; a reserve made whole before any share is uncalled by anyone;
  a claim owed to a reserve is paid into it and counted there, holds back no withdrawal of its owner, and is written
  off by no signature (a claim to a reserve whose part is below a note's least is swept thirty days after nothing
  moves, where its payee alone owes the paying reserve). Its take's gate reads every row, each other row at what its
  legs were entered at. A statement's bond counts what its note asks of another's reserve no further than that reserve
  holds when the statement lands (a side's own close that asks it more than the position holds shows it, spending its
  output and writing it again: no script reads an output it does not spend); coins that come into that reserve before
  the note is applied may pay the note more than its bond counted, and anyone's close of a called reserve's side whose
  note asks the other side's reserve stakes the whole ask. Not built on it: a
  withdrawal from the position other than a mark (a withdrawal of the whole, `position withdraw` and `position mark`), a
  part of a leg (the same with `--cut`) or a leg out; at the command line, a refund, a lapse and a dismiss (the loop sends them). The loop, the watch and the Indexer follow it (a lie disputed, a
  statement that stood applied, its note applied to its reserve, the owner's addition; a liquidation at a price a
  market, each a reading of the one grid time; a note that calls its reserve applied, that reserve's positions closed
  by the loops of its owner, its counterparties and its claimants, who judge the closes of its positions (a claimant's
  loop learns them from the registry's folder, `--sync-dir`), its claims paid their share and swept, a reserve made
  whole brought back; a late statement voided). A disputed price is answered with the committee's price note, which
  the loop writes from the members' posts on chain (each member's loop posts its kept signature of the time a dispute
  asks: docs/RESEARCH-COMMITTEE-ONCHAIN.md, section 9), from signed prices it is given, or by hand; where members
  holding the quorum do not post, by nobody. Run on testnet-10 (docs/LIVE-37.md, 38, 40 and 52 to 60).
- One book a market (the founder's decision of 8 December 2026: docs/DESIGN-ONE-BOOK.md): every order of a market, a
  side in the position or behind its own reserve, with a holding fee or without, is of one form and crosses every other.
  A holding fee is one signed number on each order (`--fee-bps N`, 0 by default: what this side pays a day, below zero
  what it is paid; 500 bp at the most, a match writing a unit's fee of the market's limit over 200 at the most, and its
  payer told the same a year above 10 bp); the order whose output landed first rests (the long at one DAA score) and its
  number is the fee written, the other's the most it pays; a resting 0 writes a position of no fee, and a default order
  pays nothing. `book` ranks by price alone and its taker filters by fee (`--fee-bps`, 0 by default). It is built in all
  four cells, paid by either side, merged and netted, with no end (thirty days of it are held where a reserve pays it,
  150 % of the notional at 500 bp; a mark settles it to its time, and the loop of the side in the position marks a fee
  the reserve behind pays where the side's gain nears the leg's floor in that reserve or the fee's clock nears the 1,000
  days a statement counts; with both sides behind, the loop of the side paid the fee marks it from the other side's
  reserve on the same trigger). With both margins in the position, a merge of positions with a fee asks both signatures,
  and a position keeps the flag of a fee once it had one. What rests of an order after a part carries the first
  landing of the order it is a part of, and the price is the resting order's limit, as its fee is (review IR20: no
  split, self-fill or sender moves either); a fee leg is written only on a market whose limit is a million KAS a unit
  or below. `buy` and `sell` take, with no `--fee-bps`, only lines of no fee (with `--fee-bps N` those within N either
  way), and an order behind a reserve from its rest's end; the loop's taker judges a reserve's order by its price and a
  day of its fee together, and holds a day a take whose fee it is paid.
- With both margins in the position, legs are made one only between the same two participants; a participant's
  margin does not move between its positions but by a withdrawal and an addition of its own. A participant long against
  one participant and short against another in one market, one leg each and no holding fee, leaves the middle by an out
  its own key signs at sending (`position out`, its loop's job `sort`), the two facing each other after it, each held
  to a counterparty no weaker than before (docs/DESIGN-SORT-LIVE.md, "As built, S1"); not built where a side is behind
  a reserve, with a holding fee, or of several legs.
- Not built for the library of the live forms at the command line: `fees sweep`, `fees pay` (they took the default
  library alone, the 171 family's, and are refused with it); its genesis writes no fee pool. `library copy`, `library
  check` and `library status` serve it (review IR10-7).
- The eight shared scripts that only the 171 family's and the thin family's objects reach (`KpfStmtState`,
  `KpfStmtDispute`, `KpfStmtAnswerWithdrawTwoLegs`, `KpfStmtVoidWrongKind`, `KpfStmtAnswerPrice`,
  `KpfStmtAnswerWithdraw`, `KpfStmtAnswerClose`, `KpfPriceWriteExpiry`) are compiled still beside the shared ones
  (the default library and the feature `legacy` write them), and so are the Rust model and builders of the family (the 249 form shares the reserve's codec and some
  builders with them).

## How this page is kept

- Every brief to a builder, a writer or a reviewer begins with this page's path and its eight lines.
- `python tools/check-words.py` lists the words of the table in the living documents and the tool's texts; it is run
  before a commit.
- A document written before 2 December 2026 that contradicts this page gets one line at its top saying so, or goes to
  `docs/legacy/`.
