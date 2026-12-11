"""A token's price as step T0 logs it (docs/DESIGN-TOKEN-LIVE.md 2.3 and 9): what a set depth D of KAS fetches when
the token is sold into the bids of its KOB book (the executable bid, not the last trade or the middle), averaged over
the readings of the last W minutes.

  python tools/feed/kob_token.py --token ID --depth KAS --out DIR [--scale N] [--window 10] [--api URL]
                                 [--loop S | --tick N --node URL --kpf PATH]
  python tools/feed/kob_token.py --book FILE --depth KAS --out DIR [--scale N] [--tick-at DAA]   (a book from a file)

The book is KOB's `GET /v1/books/{token}` (vendor/kob/docs/api-reference.md 3.6): bids best first, each level's price
in sompi a whole token and its amount in base units (`scale` of them a whole token; a bid's amount is its buying
power, an upper bound). Selling into them, level by level, until D KAS is fetched: the executable bid is D over the
units sold. Where the bids in all fetch less than D, nothing sells at that depth: the reading's bid is 0 (2.3: a price
of 0; S4: bids that vanish lower the price).

Writes what `quote.py` writes (`price.txt`, `oracle.jsonl`, `oracle.json`), and reads by ticks as it does. Each line of
`oracle.jsonl`: `p`, the price the token's market states, KAS a `--scale` base units (the token leg's scale, 1 unless
said): the average of the executable bids of the window, this one among them; `bid`, this reading's executable bid;
`best`, the best bid; `bids`, the KAS every listed bid would pay; `depth`, D; `n`, the readings averaged; and with
`--tick` the time of the chain it is of. `kpf position close|liquidate --token-feed DIR/oracle.jsonl` states the token at
the reading of its own grid time, and the loop judges a token row by `--feed-log TOKEN-MARKET=DIR/oracle.jsonl`.

The week T0 asks (9: "a feed that logs one KOB token's executable bid, its depth and its ten-minute average for a
week") is this log, run with `--tick 100`. Nothing is sent but the public question of the book; no key, no account.
"""
import argparse
import json
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import xag_kas as base  # noqa: E402  (the node's score, the files)

API = "https://kob-api-tn10.kaspa.ag"
SOMPI = 100_000_000
# Ten DAA a second (testnet-10): a window of W minutes is W x 600 DAA of ticks.
DAA_PER_MINUTE = 600


def executable(bids, depth_kas, scale):
    """What `depth_kas` fetches sold into `bids` (KOB's levels, best first): (the executable bid in KAS a `scale` base
    units, or 0 where the bids fetch less in all; the best bid in the same unit; the KAS the bids pay in all)."""
    need = depth_kas * SOMPI
    units = 0.0
    paid = 0.0
    best = 0.0
    for lv in bids:
        price, amount, lscale = float(lv["price"]), float(lv["amount"]), float(lv.get("scale") or 1)
        if price <= 0 or amount <= 0 or lscale <= 0:
            continue
        per_unit = price / lscale  # sompi a base unit
        best = max(best, per_unit)
        value = per_unit * amount
        paid += value
        if need <= 0:
            continue
        if value >= need:
            units += need / per_unit
            need = 0
        else:
            units += amount
            need -= value
    bid = 0.0 if need > 0 or units <= 0 else depth_kas * SOMPI / units
    return bid * scale / SOMPI, best * scale / SOMPI, paid / SOMPI


def book_of(o):
    if o.book:
        with open(o.book, encoding="utf-8") as f:
            return json.load(f)
    return base.get(f"{o.api.rstrip('/')}/v1/books/{o.token}?depth={o.levels}")


def window(out, now_tick, now_ms, minutes):
    """The executable bids of the log's readings inside the window before this one: by their tick where there is one
    (W x 600 DAA), else by when they were read."""
    path = os.path.join(out, "oracle.jsonl")
    if not os.path.exists(path):
        return []
    got = []
    with open(path, encoding="utf-8") as f:
        lines = f.readlines()[-2000:]
    for line in lines:
        try:
            v = json.loads(line)
            bid = float(v["bid"])
        except Exception:
            continue
        if now_tick is not None and "tick" in v:
            if now_tick - minutes * DAA_PER_MINUTE < int(v["tick"]) < now_tick:
                got.append(bid)
        elif now_tick is None and now_ms - minutes * 60_000 < int(v.get("t", 0)) < now_ms:
            got.append(bid)
    return got


def reading(o, tick):
    try:
        book = book_of(o)
    except Exception as e:  # no answer: nothing is written, the log keeps its age
        print(f"the book: no answer ({type(e).__name__})", file=sys.stderr)
        return None
    bid, best, paid = executable(book.get("bids") or [], o.depth, o.scale)
    now_ms = int(time.time() * 1000)
    before = window(o.out, tick, now_ms, o.window)
    avg = (sum(before) + bid) / (len(before) + 1)
    r = {"t": now_ms, "p": round(avg, 8), "bid": round(bid, 8), "best": round(best, 8), "bids": round(paid, 8), "depth": o.depth, "n": len(before) + 1}
    return {"tick": tick, **r} if tick is not None else r


def main():
    a = argparse.ArgumentParser()
    a.add_argument("--token", help="the token's id (hex), as KOB lists it")
    a.add_argument("--book", help="a book's file (KOB's answer to /v1/books/{token}) in place of the API: no network")
    a.add_argument("--depth", type=float, required=True, help="D: the KAS a reading sells into the bids")
    a.add_argument("--scale", type=float, default=1, help="the base units a price is of (the token leg's scale, 1 unless said)")
    a.add_argument("--window", type=float, default=10, help="W: the minutes of readings averaged (default 10)")
    a.add_argument("--levels", type=int, default=200, help="the bids' levels asked of the API (its most: 200)")
    a.add_argument("--api", default=API, help=f"KOB's API (default {API}; mainnet https://kob-api.kaspa.ag)")
    a.add_argument("--out", required=True)
    a.add_argument("--loop", type=int, default=0, help="seconds between readings (0: one reading)")
    a.add_argument("--tick", type=int, default=0, help="read as the chain's DAA score passes each multiple of this")
    a.add_argument("--tick-at", type=int, help="one reading said to be of this time of the chain (with --book: a test)")
    a.add_argument("--kpf", default="kpf")
    a.add_argument("--node")
    a.add_argument("--network", default="testnet-10")
    o = a.parse_args()
    if not o.token and not o.book:
        a.error("--token ID (read from KOB's API) or --book FILE")
    if o.depth <= 0 or o.scale <= 0 or o.window <= 0:
        a.error("--depth, --scale and --window are above nothing")
    if o.tick > 0 and not o.node:
        a.error("--tick asks the node its score: --node URL")
    score = base.Score(o.kpf, o.node, o.network, o.tick) if o.tick > 0 else None
    silent = max(30.0, 3 * o.tick / 10)
    while True:
        tick = o.tick_at
        if o.tick > 0:
            tick = base.next_tick(o.tick, score, silent)
            if tick is None:
                print(f"no multiple of {o.tick} of the node's DAA score in {silent:.0f} s: waiting again", file=sys.stderr)
                continue
        r = reading(o, tick)
        if r:
            base.write(o.out, r)
            said = "nothing sells at that depth" if r["bid"] == 0 else f'{r["bid"]} KAS'
            print(f'token {o.token or o.book}: {o.depth} KAS sold into the bids: {said}; the market states {r["p"]} KAS (the average of {r["n"]} reading(s) of {o.window} min); best bid {r["best"]}, the bids pay {r["bids"]} KAS in all')
        if o.tick > 0:
            continue
        if o.loop <= 0:
            return 0 if r else 1
        time.sleep(max(o.loop, 10))


if __name__ == "__main__":
    sys.exit(main())
