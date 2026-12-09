"""A market whose price is the number a venue shows (BTCUSDT, ETHUSDT, KASUSDT, USDJPY, NAS100), settled in KAS.

The price a statement says is KAS a unit: the shown price times `--lot`, the KAS a unit is worth for one of the
shown price's own units. A unit long gains `lot` KAS for each 1.0 the shown price rises, whatever KAS is worth:
no reading of KAS/USD enters, but in the market of KAS/USD itself (docs/MARKETS.md).

Venues trade round the clock (perpetuals): Binance USD-M futures and Hyperliquid (its own book, and the `xyz`
book for USDJPY and the Nasdaq-100). The middle of the venues that answer is the reading; where they are more
than `--apart` per cent apart there is none. A market with one venue has no second opinion: a reading is that
venue's word alone, and the tool says so each time.

  python tools/feed/quote.py --market BTCUSDT --out DIR [--lot KAS] [--loop S | --tick N --node URL --kpf PATH]

Writes what `xag_kas.py` writes (`price.txt`, `oracle.jsonl`, `oracle.json`), and reads by ticks as it does.
"""
import argparse
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import xag_kas as base  # noqa: E402  (the venues' reading, the node's score, the files)

HL = "https://api.hyperliquid.xyz/info"
BN = "https://fapi.binance.com/fapi/v1/ticker/price?symbol="

# market: (the lot by default: KAS a unit for 1.0 of the shown price; Binance's symbol or None; Hyperliquid's book and name)
MARKETS = {
    "BTCUSDT": (0.001, "BTCUSDT", (None, "BTC")),
    "ETHUSDT": (0.03, "ETHUSDT", (None, "ETH")),
    "KASUSDT": (2000.0, "KASUSDT", (None, "KAS")),
    "USDJPY": (0.3, None, ("xyz", "xyz:JPY")),
    "NAS100": (0.002, None, ("xyz", "xyz:XYZ100")),
}


def venues(market):
    _, bn, (dex, name) = MARKETS[market]
    v = []
    if bn:
        v.append(("binance", lambda: float(base.get(BN + bn)["price"])))
    body = {"type": "allMids", "dex": dex} if dex else {"type": "allMids"}
    v.append(("hyperliquid", lambda: float(base.get(HL, body)[name])))
    return tuple(v)


def main():
    a = argparse.ArgumentParser()
    a.add_argument("--market", required=True, choices=sorted(MARKETS))
    a.add_argument("--out", required=True)
    a.add_argument("--lot", type=float, help="KAS a unit is worth for 1.0 of the shown price (default: the market's)")
    a.add_argument("--loop", type=int, default=0, help="seconds between readings (0: one reading)")
    a.add_argument("--apart", type=float, default=1.0, help="the most two venues differ, per cent (default 1)")
    a.add_argument("--tick", type=int, default=0, help="read as the chain's DAA score passes each multiple of this")
    a.add_argument("--kpf", default="kpf")
    a.add_argument("--node")
    a.add_argument("--network", default="testnet-10")
    o = a.parse_args()
    if o.tick > 0 and not o.node:
        a.error("--tick asks the node its score: --node URL")
    lot = o.lot if o.lot is not None else MARKETS[o.market][0]
    vs = venues(o.market)
    one = len(vs) == 1
    score = base.Score(o.kpf, o.node, o.network, o.tick) if o.tick > 0 else None
    silent = max(30.0, 3 * o.tick / 10)
    while True:
        tick = None
        if o.tick > 0:
            tick = base.next_tick(o.tick, score, silent)
            if tick is None:
                print(f"no multiple of {o.tick} of the node's DAA score in {silent:.0f} s: waiting again", file=sys.stderr)
                continue
        r = base.reading(lot, o.apart, vs)
        if r and tick is not None:
            r = {"tick": tick, **r}
        if r:
            base.write(o.out, r)
            shown = r["p"] / lot
            print(f'{o.market} {shown:.8g} shown: {r["p"]} KAS a unit at {lot} KAS a point'
                  + (" (ONE venue: no second opinion)" if one else f' ({", ".join(k + " " + str(v) for k, v in r.items() if k not in ("t", "p", "tick"))})'))
        if o.tick > 0:
            continue
        if o.loop <= 0:
            return 0 if r else 1
        time.sleep(max(o.loop, 10))


if __name__ == "__main__":
    sys.exit(main())
