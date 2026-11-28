"""XAG/KAS from two perpetual venues that trade round the clock (Binance USD-M futures, Hyperliquid).

Each venue gives XAG/USD and KAS/USD; the price is XAG/USD over KAS/USD of each venue, and the middle of the
venues that answered. A perpetual is not spot: it carries a basis, and at weekends its book is thin. The feed's
definition (`markets/xag-kas.feed.txt`) says so.

  python tools/feed/xag_kas.py --out DIR [--lot 0.01] [--loop SECONDS]

Writes in DIR: `price.txt` (KAS a lot, what `kpf exec-accounts --price-file` reads), `oracle.jsonl` (a line a
reading) and `oracle.json` (the readings as the chart page draws them: `[{"t": ms, "p": "KAS a lot"}]`).
Nothing is sent but the two public questions; no key, no account.
"""
import argparse, json, os, sys, time, urllib.request

UA = {"User-Agent": "generic-client"}


def get(url, body=None):
    req = urllib.request.Request(url, data=json.dumps(body).encode() if body is not None else None, headers={**UA, "Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=15) as r:
        return json.loads(r.read().decode())


def binance():
    f = "https://fapi.binance.com/fapi/v1/ticker/price?symbol="
    return float(get(f + "XAGUSDT")["price"]) / float(get(f + "KASUSDT")["price"])


def hyperliquid():
    u = "https://api.hyperliquid.xyz/info"
    return float(get(u, {"type": "allMids", "dex": "xyz"})["xyz:SILVER"]) / float(get(u, {"type": "allMids"})["KAS"])


def reading(lot):
    got = {}
    for name, f in (("binance", binance), ("hyperliquid", hyperliquid)):
        try:
            got[name] = f() * lot
        except Exception as e:  # a venue that does not answer is left out; the other stands
            print(f"{name}: no answer ({type(e).__name__})", file=sys.stderr)
    if not got:
        return None
    v = sorted(got.values())
    mid = (v[len(v) // 2] + v[(len(v) - 1) // 2]) / 2
    return {"t": int(time.time() * 1000), "p": round(mid, 8), **{k: round(x, 8) for k, x in got.items()}}


def write(out, r):
    os.makedirs(out, exist_ok=True)
    with open(os.path.join(out, "oracle.jsonl"), "a", encoding="utf-8") as f:
        f.write(json.dumps(r) + "\n")
    rows = [json.loads(x) for x in open(os.path.join(out, "oracle.jsonl"), encoding="utf-8") if x.strip()]
    with open(os.path.join(out, "oracle.json"), "w", encoding="utf-8") as f:
        json.dump([{"t": x["t"], "p": f'{x["p"]:.8f}'.rstrip("0").rstrip(".")} for x in rows[-5000:]], f)
    with open(os.path.join(out, "price.txt"), "w", encoding="utf-8") as f:
        f.write(f'{r["p"]:.8f}'.rstrip("0").rstrip(".") + "\n")


def main():
    a = argparse.ArgumentParser()
    a.add_argument("--out", required=True)
    a.add_argument("--lot", type=float, default=0.01, help="troy ounces a unit of the market (default 0.01)")
    a.add_argument("--loop", type=int, default=0, help="seconds between readings (0: one reading)")
    o = a.parse_args()
    while True:
        r = reading(o.lot)
        if r:
            write(o.out, r)
            print(f'XAG/KAS {r["p"]} KAS a lot of {o.lot} oz ({", ".join(k + " " + str(v) for k, v in r.items() if k not in ("t", "p"))})')
        if o.loop <= 0:
            return 0 if r else 1
        time.sleep(max(o.loop, 10))


if __name__ == "__main__":
    sys.exit(main())
