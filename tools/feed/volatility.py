"""A market's realized volatility from its feed's log (docs/DESIGN-OPTIONS.md, step O0: the log the taker of options
of step O3b reads, 4.3).

Reads the readings of `oracle.jsonl` (as `xag_kas.py` and `quote.py` write them: a line a reading, its time `t` in
milliseconds, its price `p` in KAS a unit, and read by ticks its grid time `tick`). A return is the log of a reading
over the one before it, over the seconds between them; two readings further apart than --max-gap seconds make no
return (a feed that stopped: said as a gap). A window's volatility is its returns' squares summed over the seconds they
span, of a year of 365 days (the venues trade round the clock), of a day, and of a grid time of 100 DAA (ten seconds).
Nothing is demeaned: over a day the drift is far below the noise.

  python tools/feed/volatility.py --log DIR/oracle.jsonl [--log ...] [--out FILE.jsonl] [--market NAME]
      [--window 86400] [--every 3600] [--grid] [--sample SECONDS] [--max-gap 600] [--follow SECONDS]

--grid keeps the readings of the grid alone (those read at a tick, one a tick): the prices the market's statements say,
which is what a taker reads of the market's own. --sample S keeps the first reading of each S seconds (a gap is then
at least two of them): the venues' middles at ten seconds carry their own noise (the W3 log of XAG/KAS, 45 hours: 63.7
% a year at its grid, 70.5 sampled at a minute, 67.6 at five). The taker of options reads the five minutes, `--sample
300` (docs/DESIGN-OPTIONS.md, "As built, O3c", decision 107), and a line of no other sampling. Several logs are read as
one market's.

Writes FILE.jsonl (by default `volatility.jsonl` beside the first log), a line a window that ends at a multiple of
--every seconds, after the last line it holds:
  {"market": NAME, "t": ms (the window's end), "tick": the last grid time in it, "window": s, "returns": n, "gaps": n,
   "span": s (the seconds its returns cover), "sigmaYear": x, "sigmaDay": x, "sigmaGrid": x, "sample": S (0: every
   reading), "grid": true or false}
A window whose returns span less than a quarter of it is written with "thin": true. With --follow S the log is read again
every S seconds and the windows that ended since are written. Nothing is sent anywhere.
"""
import argparse, json, math, os, sys, time

YEAR = 365 * 86_400
GRID_S = 10.0


def readings(paths, grid, sample=0):
    """The readings of the logs, by time, each time once: (t ms, p, tick or None). With `grid`, one a tick; with
    `sample` seconds, the first of each such stretch of time."""
    got = {}
    for path in paths:
        try:
            f = open(path, encoding="utf-8")
        except OSError as e:
            print(f"{path}: {e}", file=sys.stderr)
            continue
        with f:
            for line in f:
                try:
                    r = json.loads(line)
                    t, p = int(r["t"]), float(r["p"])
                except (ValueError, KeyError, TypeError):
                    continue
                if not (p > 0 and math.isfinite(p)):
                    continue
                tick = r.get("tick")
                if grid and tick is None:
                    continue
                got.setdefault(t, (t, p, tick))
    rows = sorted(got.values())
    if grid:
        seen, kept = set(), []
        for x in rows:
            if x[2] not in seen:
                seen.add(x[2])
                kept.append(x)
        rows = kept
    if sample > 0:
        seen, kept = set(), []
        for x in rows:
            b = x[0] // (sample * 1000)
            if b not in seen:
                seen.add(b)
                kept.append(x)
        rows = kept
    return rows


def returns(rows, max_gap):
    """(t ms, tick, r, dt s) of each two readings next to each other within `max_gap`; and how many gaps there were."""
    out, gaps = [], 0
    for (t0, p0, _), (t1, p1, k1) in zip(rows, rows[1:]):
        dt = (t1 - t0) / 1000.0
        if dt <= 0 or dt > max_gap:
            gaps += 1
            continue
        out.append((t1, k1, math.log(p1 / p0), dt))
    return out, gaps


def sigmas(sq, span):
    if span <= 0:
        return None
    v = sq / span
    return {"sigmaYear": round(math.sqrt(v * YEAR), 6), "sigmaDay": round(math.sqrt(v * 86_400), 6), "sigmaGrid": round(math.sqrt(v * GRID_S), 8)}


def windows(rets, rows, market, window, every, max_gap, after, how=None):
    """The lines of the windows that end at multiples of `every` seconds after `after` (ms), up to the last return; each
    with `how` (the sampling the lines say: `sample` and `grid`)."""
    if not rets:
        return []
    ms_w, ms_e = window * 1000, every * 1000
    end = max((rets[0][0] // ms_e + 1) * ms_e, (after // ms_e + 1) * ms_e)
    last = rets[-1][0]
    out = []
    i = j = 0
    sq = span = 0.0
    n = 0
    while end <= last:
        while j < len(rets) and rets[j][0] <= end:
            sq += rets[j][2] ** 2
            span += rets[j][3]
            n += 1
            j += 1
        while i < j and rets[i][0] <= end - ms_w:
            sq -= rets[i][2] ** 2
            span -= rets[i][3]
            n -= 1
            i += 1
        s = sigmas(sq, span)
        if s and n > 1:
            gaps = sum(1 for (a, _, _), (b, _, _) in zip(rows, rows[1:]) if end - ms_w < b <= end and (b - a) / 1000.0 > max_gap)
            line = {"market": market, "t": end, "tick": rets[j - 1][1], "window": window, "returns": n, "gaps": gaps, "span": round(span, 1), **s, **(how or {})}
            if span < window / 4:
                line["thin"] = True
            out.append(line)
        end += ms_e
    return out


def last_end(path):
    try:
        with open(path, encoding="utf-8") as f:
            ends = [json.loads(x)["t"] for x in f if x.strip()]
        return max(ends) if ends else 0
    except (OSError, ValueError, KeyError):
        return 0


def main():
    a = argparse.ArgumentParser()
    a.add_argument("--log", action="append", required=True, help="a feed's oracle.jsonl (more than one: read as one market's)")
    a.add_argument("--out", help="the log written (default: volatility.jsonl beside the first --log)")
    a.add_argument("--market", default="", help="the market's name, written in each line")
    a.add_argument("--window", type=int, default=86_400, help="the seconds a window spans (default a day)")
    a.add_argument("--every", type=int, default=3_600, help="a window ends at each multiple of this many seconds (default an hour)")
    a.add_argument("--grid", action="store_true", help="the readings at the grid's ticks alone, one a tick")
    a.add_argument("--sample", type=int, default=0, help="one reading of each stretch of this many seconds (0: every reading)")
    a.add_argument("--max-gap", type=float, default=600.0, help="two readings further apart (seconds) make no return (default 600)")
    a.add_argument("--follow", type=int, default=0, help="read the log again every this many seconds (0: once)")
    o = a.parse_args()
    if o.window <= 0 or o.every <= 0 or o.max_gap <= 0 or o.sample < 0:
        a.error("--window, --every and --max-gap are above nothing, --sample not below it")
    o.max_gap = max(o.max_gap, 2.0 * o.sample)
    out = o.out or os.path.join(os.path.dirname(os.path.abspath(o.log[0])), "volatility.jsonl")
    market = o.market or os.path.basename(os.path.dirname(os.path.abspath(o.log[0])))
    while True:
        rows = readings(o.log, o.grid, o.sample)
        rets, gaps = returns(rows, o.max_gap)
        new = windows(rets, rows, market, o.window, o.every, o.max_gap, last_end(out), {"sample": o.sample, "grid": o.grid})
        if new:
            with open(out, "a", encoding="utf-8") as f:
                for line in new:
                    f.write(json.dumps(line) + "\n")
        whole = sigmas(sum(r * r for _, _, r, _ in rets), sum(dt for _, _, _, dt in rets))
        if whole:
            first, lastt = rows[0][0], rows[-1][0]
            print(f"{market}: {len(rows)} readings{' of the grid' if o.grid else ''} over {(lastt - first) / 3_600_000:.1f} h, {len(rets)} returns, {gaps} gap(s) above {o.max_gap:g} s; "
                  f"the whole: {whole['sigmaYear'] * 100:.1f} % a year, {whole['sigmaDay'] * 100:.2f} % a day, {whole['sigmaGrid'] * 100:.4f} % a grid time")
            if new:
                l = new[-1]
                print(f"  {len(new)} window(s) of {o.window} s written to {out}; the last, ending {time.strftime('%Y-%m-%d %H:%M', time.gmtime(l['t'] / 1000))} UTC: "
                      f"{l['sigmaYear'] * 100:.1f} % a year from {l['returns']} returns{' (THIN)' if l.get('thin') else ''}")
            else:
                print(f"  no window ended since the last line of {out}")
        else:
            print(f"{market}: fewer than two readings within {o.max_gap:g} s of each other: no volatility", file=sys.stderr)
        if o.follow <= 0:
            return 0 if whole else 1
        time.sleep(max(o.follow, 10))


if __name__ == "__main__":
    sys.exit(main())
