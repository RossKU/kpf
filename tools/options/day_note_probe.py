"""How soon a day's price note can be written on testnet-10 (docs/DESIGN-OPTIONS.md, step O0: S2 and section 13, "how
soon a day note is written on a node"), with the library's `KpfPriceWrite` standing in for the day table of step O1.

The members run `kpf member run --answer --post-days [--day-daa N] --submit ...`: each posts its kept signature of its
market's days unasked. This loop, for each day D of the market (days of the same --day-daa), in one `kpf shell` (one
connection to the node, kept between the commands):
  1. waits for the node to pass D (`node daa`, asked every few seconds while D is near);
  2. reads the members' posts of D every --poll seconds (`price posts`: waiting at the node and in the chain, each post's
     landing as the node says it) until they attest a price (a quorum of the epoch table's stake), or --give-up DAA
     pass after D;
  3. with --write, writes the note of D from them (`price write --from-chain`: the library's KpfPriceWrite, paid by
     --funder) and sends it.
A line a day goes to OUT/day-notes.jsonl, the shell's words to OUT/shell.log:
  {"day": D, "dayDaa": N, "passed": the node's DAA first read at or past D, "posts": [{"key": 16 hex digits, "price":
   KAS, "landed": DAA or null (waiting), "seen": the node's DAA when first read, "seenSecs": seconds after D was passed}],
   "quorum": the node's DAA when the posts first attested a price, "quorumSecs", "price": KAS, "members": n,
   "note": txid or null, "sent": the node's DAA after the send, "sentSecs", "error": text or null}
Seconds are this machine's from the first reading at or past D (a node goes seven to twelve DAA a second).

  python tools/options/day_note_probe.py --kpf PATH --node URL --market M.json --lib GENESIS-tx.json
      --epoch-table T.json --out DIR [--day-daa 864000] [--days 3] [--poll 5] [--give-up 3000]
      [--write --funder KEY.json] [--network testnet-10]

It reads no key: --funder is given to `kpf` as a path. The node is asked `node daa` and `price posts` every --poll
seconds from D until the quorum (keep --poll at 5 or more), and nothing between days but `node daa` as D nears.
"""
import argparse, json, os, re, subprocess, sys, time


class Shell:
    """One `kpf shell` with --node and --network given to every line; its lines kept in a log."""

    def __init__(self, kpf, node, network, log):
        self.cmd = [kpf, "shell", "--node", node, "--network", network]
        self.log = log
        self.p = None

    def start(self):
        self.p = subprocess.Popen(self.cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, bufsize=1, encoding="utf-8", errors="replace")

    def run(self, line):
        """The command's words and whether it ended `== ok`."""
        for _ in range(2):
            if self.p is None or self.p.poll() is not None:
                self.start()
            try:
                self.p.stdin.write(line + "\n")
                self.p.stdin.flush()
                out = []
                for l in self.p.stdout:
                    if l.startswith("== ok") or l.startswith("== error"):
                        text = "".join(out)
                        with open(self.log, "a", encoding="utf-8") as f:
                            f.write(f"> {line}\n{text}{l}")
                        return l.startswith("== ok"), text, l.strip()
                    out.append(l)
            except OSError as e:
                print(f"the shell: {e}", file=sys.stderr)
            self.p = None
        return False, "", "== error: the shell ended twice"


def node_daa(sh):
    ok, text, end = sh.run("node daa")
    m = re.search(r"virtual DAA score (\d+)", text)
    if not (ok and m):
        raise RuntimeError(f"node daa: {end}")
    return int(m.group(1))


def next_day(sh, market, frm, day_len):
    ok, text, end = sh.run(f'series days --market "{market}" --from {frm} --count 1 --day-daa {day_len}')
    m = re.search(r"^day (\d+)", text, re.M)
    if not (ok and m):
        raise RuntimeError(f"series days: {end} {text.strip()}")
    return int(m.group(1))


def posts(sh, o, d, chain):
    """The posts of D as `price posts` says them, and its attested price and members (None where there is none yet)."""
    ok, text, end = sh.run(f'price posts --market "{o.market}" --t0 {d} --epoch-table "{o.epoch_table}" --dir "{chain}"')
    if not ok:
        return [], None, end
    seen = []
    for l in text.splitlines():
        if "the signature verifies" not in l or "NOT A MEMBER" in l:
            continue
        w = l.split()
        landed = re.search(r"landed at DAA (\d+)", l)
        seen.append({"key": w[0], "price": w[1], "landed": int(landed.group(1)) if landed else None})
    m = re.search(r"^attested: ([\d.]+) KAS at DAA \d+, from (\d+) member", text, re.M)
    return seen, (m.group(1), int(m.group(2))) if m else None, None


def main():
    a = argparse.ArgumentParser()
    a.add_argument("--kpf", required=True, help="the kpf program (target/release/kpf)")
    a.add_argument("--node", required=True)
    a.add_argument("--network", default="testnet-10")
    a.add_argument("--market", required=True, help="the market's file (M.json)")
    a.add_argument("--lib", required=True, help="the library's genesis (GENESIS-tx.json): its KpfPriceWrite writes the note")
    a.add_argument("--epoch-table", required=True, help="an epoch table of the committee (T.json): the tables of D are found from it")
    a.add_argument("--out", required=True)
    a.add_argument("--day-daa", type=int, default=864_000, help="the day's length: 864,000, or the shorter day the members post at (a multiple of 2,400)")
    a.add_argument("--days", type=int, default=3)
    a.add_argument("--poll", type=float, default=5.0)
    a.add_argument("--give-up", type=int, default=3_000, help="DAA after D without a quorum: the day is written as not attested")
    a.add_argument("--write", action="store_true", help="write and send the note of D once the posts attest it")
    a.add_argument("--funder", help="the key file that pays the note (with --write; read by kpf alone)")
    o = a.parse_args()
    if o.write and not o.funder:
        a.error("--write asks --funder KEY.json")
    if o.day_daa < 2_400 or o.day_daa % 2_400:
        a.error("--day-daa is a multiple of 2,400 DAA")
    o.poll = max(o.poll, 5.0)
    os.makedirs(o.out, exist_ok=True)
    chain, notes = os.path.join(o.out, "chain"), os.path.join(o.out, "notes")
    sh = Shell(o.kpf, o.node, o.network, os.path.join(o.out, "shell.log"))
    lines = os.path.join(o.out, "day-notes.jsonl")
    now = node_daa(sh)
    d = next_day(sh, o.market, now + 1, o.day_daa)
    for _ in range(o.days):
        print(f"day {d}: the node at {now}, {(d - now) / 10:.0f} s to go")
        while now < d:
            time.sleep(min(max((d - now) / 10.0 - 3, 1.0), 60.0))
            now = node_daa(sh)
        start = time.time()
        rec = {"day": d, "dayDaa": o.day_daa, "passed": now, "posts": [], "quorum": None, "quorumSecs": None, "price": None, "members": None, "note": None, "sent": None, "sentSecs": None, "error": None}
        keys = {}
        while True:
            seen, att, err = posts(sh, o, d, chain)
            now = node_daa(sh)
            secs = round(time.time() - start, 1)
            for p in seen:
                k = keys.setdefault(p["key"], {**p, "seen": now, "seenSecs": secs})
                if k["landed"] is None and p["landed"] is not None:
                    k["landed"] = p["landed"]
            if err:
                rec["error"] = err
            if att:
                rec.update(quorum=now, quorumSecs=secs, price=att[0], members=att[1], error=None)
                break
            if now > d + o.give_up:
                rec["error"] = rec["error"] or f"no quorum of posts within {o.give_up} DAA of the day"
                break
            time.sleep(o.poll)
        rec["posts"] = list(keys.values())
        if o.write and rec["quorum"] is not None:
            ok, text, end = sh.run(f'price write --from-chain --market "{o.market}" --lib "{o.lib}" --t0 {d} --epoch-table "{o.epoch_table}" --dir "{chain}" --funder "{o.funder}" --submit --out-dir "{notes}"')
            now = node_daa(sh)
            tx = re.search(r"txid ([0-9a-f]{64})", text)
            rec.update(note=tx.group(1) if tx and ok else None, sent=now, sentSecs=round(time.time() - start, 1))
            if not ok:
                rec["error"] = end
        with open(lines, "a", encoding="utf-8") as f:
            f.write(json.dumps(rec) + "\n")
        print(f"day {d}: {len(rec['posts'])} post(s) read; "
              + (f"a quorum ({rec['members']} member(s), {rec['price']} KAS) at DAA {rec['quorum']}, {rec['quorum'] - d} DAA and {rec['quorumSecs']} s after the day" if rec["quorum"] else f"NO QUORUM: {rec['error']}")
              + (f"; the note sent at DAA {rec['sent']}, {rec['sentSecs']} s after ({rec['note'] or rec['error']})" if rec["sent"] else ""))
        d += o.day_daa
    return 0


if __name__ == "__main__":
    sys.exit(main())
