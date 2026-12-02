# The markets to begin from (3 December 2026; the founder's list; the testnet)

Five markets beside XAG/KAS. **Each is of the number a venue shows**, settled in KAS (the founder's choice of
3 December: "A"): the price a statement says is KAS a unit, the shown price times the market's lot; a unit long
gains `lot` KAS for each 1.0 the shown price rises, whatever KAS is worth. No reading of KAS/USD enters any of
them but the market of KAS/USD itself. (XAG/KAS, the first market, is the other kind: silver's price over
KAS's, so KAS's own moves are in it and both readings can be wrong.)

| Market | What is shown | A unit by default | Venues the feed reads | Hours |
|---|---|---|---|---|
| BTCUSDT | USDT a bitcoin | 0.001 KAS a point (about 60 KAS a unit at 59,900) | Binance USD-M futures `BTCUSDT`; Hyperliquid `BTC` | round the clock |
| ETHUSDT | USDT an ether | 0.03 KAS a point (about 50 KAS) | Binance `ETHUSDT`; Hyperliquid `ETH` | round the clock |
| KASUSDT | USDT a KAS | 2,000 KAS a point (about 52 KAS at 0.026) | Binance `KASUSDT`; Hyperliquid `KAS` | round the clock |
| USDJPY | yen a dollar | 0.3 KAS a point (about 48 KAS at 160.7) | Hyperliquid's `xyz` book, `xyz:JPY` **alone** | round the clock there |
| NAS100 | the Nasdaq-100 as a perpetual shows it | 0.002 KAS a point (about 54 KAS at 27,245) | Hyperliquid's `xyz` book, `xyz:XYZ100` **alone** | round the clock there |

The feed: `python tools/feed/quote.py --market NAME --out DIR [--lot KAS] [--loop S | --tick N --node URL]`. It
writes what `tools/feed/xag_kas.py` writes and reads by feed readings as it does. One reading of each was taken on 3
December 2026; the venues were a hundredth of a percent apart where there are two.

## What to know before one is used

- **One venue is no feed.** USDJPY and NAS100 have one source: whoever moves that book for a moment, or that
  venue's own error, is the price. They are for trying on the testnet. (Binance lists `QQQUSDT`, a fund of the
  same index in another unit: a check by eye, not a second reading.) What the research on disputes found
  (`RESEARCH-ORACLE-FAILURES.md`): three venues or more, each venue's reading published, so that a charge can be
  replayed.
- **KASUSDT is the thin one.** Two venues, and the market most easily moved of the five; its terms are to be
  stricter than the others' (a wider tolerance of the committee's, a lower leverage). Not set here.
- **Names.** "NAS100" is a name of the testnet; an index's name is not used on a main network without its owner.
- **Whoever hedges** a market of this kind on a venue of dollars holds a size that follows KAS's price (the gain
  is in KAS): the two who trade with each other need no hedge; a clearing party that hedges prices it in its
  spread.
- **A market is not on the chain by this page.** A market's block (its feed's hash, its terms, its committee) is
  made with `kpf market create`, and the members sign its grid's times; none of the five is made yet. The lot is the
  tool's default and is said to the feed, not held by a script: two users that read different lots read
  different prices: the market's block is to say its lot when it is made.
