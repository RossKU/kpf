"""What a clearing party's quoting bot would have cost on the feed's log (XAG/KAS, a reading every ten seconds).

The bot, as KOB's mm-bot: a quote around the fair price, half a spread `s` each side; it is quoted again only when
the fair price has moved more than `th` since it was quoted, never on a timer. It sees a move one reading late
(ten seconds: its cycle and an acceptance). A quote is taken back by spending the coin it is signed over: one
small transaction (`CANCEL` KAS).

Counted over the log, a day of 8,640 readings:
- requotes a day, and their fees;
- "stale": readings where the fair price was beyond the quote's bid or ask before the bot moved it: a chooser
  that takes the quote then gains (|move| - s) of what it takes. `loss` is that, summed, for a quote of 1,000 KAS
  of worth taken whole every time (the worst a quote of that size loses);
- the spread earned on 1,000 KAS of honest flow a day, for the flow that pays for it.
"""
import json, sys, statistics

CANCEL = 0.00204  # KAS: a coin sent to oneself (318 bytes: live run 33)
rows = [json.loads(l) for l in open(sys.argv[1], encoding="utf-8") if l.strip()]
rows = [(r["t"], r["p"]) for r in rows if "p" in r]
# keep readings about ten seconds apart; a gap of more than a minute begins a new run
runs, cur = [], [rows[0]]
for a, b in zip(rows, rows[1:]):
    if b[0] - a[0] > 60_000:
        runs.append(cur); cur = []
    cur.append(b)
runs.append(cur)
n = sum(len(r) for r in runs)
days = n / 8640
print(f"readings {n} in {len(runs)} runs: {days:.2f} days; price {rows[0][1]:.4f} to {rows[-1][1]:.4f}")
moves = []
for r in runs:
    moves += [abs(b[1] / a[1] - 1) * 1e4 for a, b in zip(r, r[1:])]
moves.sort()
q = lambda x: moves[min(len(moves) - 1, int(x * len(moves)))]
print(f"a ten-second move, basis points: median {q(.5):.1f}, 90th {q(.9):.1f}, 99th {q(.99):.1f}, 99.9th {q(.999):.1f}, most {moves[-1]:.1f}")

def run(s, th):
    req = stale = 0
    loss = 0.0
    jumps = 0
    for r in runs:
        quoted = r[0][1]
        for i in range(1, len(r)):
            p = r[i][1]
            d = abs(p / quoted - 1) * 1e4
            if d > s:  # the quote's bid or ask is behind the fair price for this reading
                stale += 1
                loss += (d - s) / 1e4 * 1000.0
            if d > th:
                req += 1
                quoted = p
    return req / days, stale / n * 100, loss / days

print()
print("half-spread  requote when   requotes  cancel fees   stale    loss a day if a quote of     flow of 1,000 KAS")
print("   s (bp)    moved (bp)      a day     KAS a day    % time   1,000 KAS is taken each time    earns a day (KAS)")
for s, th in [(5, 5), (5, 10), (10, 5), (10, 10), (10, 25), (25, 10), (25, 25), (50, 25), (50, 50)]:
    req, st, loss = run(s, th)
    print(f"   {s:>3}         {th:>3}         {req:>7.0f}    {req * CANCEL:>7.2f}     {st:>5.2f}          {loss:>8.2f}                      {1000 * s / 1e4:>6.2f}")
