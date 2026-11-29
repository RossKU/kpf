"""XAG/KAS from two perpetual venues that trade round the clock (Binance USD-M futures, Hyperliquid).

Each venue gives XAG/USD and KAS/USD; the price is XAG/USD over KAS/USD of each venue, and the middle of the
venues that answered. A perpetual is not spot: it carries a basis, and at weekends its book is thin. The feed's
definition (`markets/xag-kas.feed.txt`) says so.

  python tools/feed/xag_kas.py --out DIR [--lot 0.01] [--loop SECONDS] [--apart PERCENT]

A reading is written only where it can be acted on: every venue that answered gave a number above zero, and two
venues are no more than `--apart` per cent from each other (default 3). Else nothing is written, and the file of
the price keeps its age: `kpf exec-accounts` reads no price older than its `--price-age`.

Writes in DIR: `price.txt` (KAS a lot, what `kpf exec-accounts --price-file` reads), `oracle.jsonl` (a line a
reading) and `oracle.json` (the readings as the chart page draws them: `[{"t": ms, "p": "KAS a lot"}]`).
Nothing is sent but the two public questions; no key, no account.
"""
import argparse, json, math, os, sys, time, urllib.request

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


def reading(lot, apart=3.0, venues=None):
    got = {}
    for name, f in venues or (("binance", binance), ("hyperliquid", hyperliquid)):
        try:
            x = f() * lot
        except Exception as e:  # a venue that does not answer is left out; the other stands
            print(f"{name}: no answer ({type(e).__name__})", file=sys.stderr)
            continue
        if not (math.isfinite(x) and x > 0):  # a venue that answers zero or no number says nothing
            print(f"{name}: {x} is no price", file=sys.stderr)
            continue
        got[name] = x
    if not got:
        return None
    v = sorted(got.values())
    if (v[-1] / v[0] - 1) * 100 > apart:  # one of them is wrong, and nothing here says which
        print(f"the venues are more than {apart} % apart ({got}): no reading", file=sys.stderr)
        return None
    mid = (v[len(v) // 2] + v[(len(v) - 1) // 2]) / 2
    return {"t": int(time.time() * 1000), "p": round(mid, 8), **{k: round(x, 8) for k, x in got.items()}}


def write(out, r):
    os.makedirs(out, exist_ok=True)
    with open(os.path.join(out, "oracle.jsonl"), "a", encoding="utf-8") as f:
        f.write(json.dumps(r) + "\n")
    rows = [json.loads(x) for x in open(os.path.join(out, "oracle.jsonl"), encoding="utf-8") if x.strip()]
    # (Each file is written beside itself and put in its place whole: a reader never finds it empty.)
    def put(name, fill):
        tmp = os.path.join(out, name + ".tmp")
        with open(tmp, "w", encoding="utf-8") as f:
            fill(f)
        for _ in range(10):  # a reader that has the file open a moment holds it (Windows)
            try:
                os.replace(tmp, os.path.join(out, name))
                return
            except OSError:
                time.sleep(0.2)
        print(f"{name}: not put in place (held by a reader): the next reading writes it", file=sys.stderr)

    put("oracle.json", lambda f: json.dump([{"t": x["t"], "p": f'{x["p"]:.8f}'.rstrip("0").rstrip(".")} for x in rows[-5000:]], f))
    put("price.txt", lambda f: f.write(f'{r["p"]:.8f}'.rstrip("0").rstrip(".") + "\n"))


def main():
    a = argparse.ArgumentParser()
    a.add_argument("--out", required=True)
    a.add_argument("--lot", type=float, default=0.01, help="troy ounces a unit of the market (default 0.01)")
    a.add_argument("--loop", type=int, default=0, help="seconds between readings (0: one reading)")
    a.add_argument("--apart", type=float, default=3.0, help="the most two venues differ, per cent, for a reading to be written (default 3)")
    o = a.parse_args()
    while True:
        r = reading(o.lot, o.apart)
        if r:
            write(o.out, r)
            print(f'XAG/KAS {r["p"]} KAS a lot of {o.lot} oz ({", ".join(k + " " + str(v) for k, v in r.items() if k not in ("t", "p"))})')
        if o.loop <= 0:
            return 0 if r else 1
        time.sleep(max(o.loop, 10))


if __name__ == "__main__":
    sys.exit(main())
