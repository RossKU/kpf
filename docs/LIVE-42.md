# Live run 42: O0 on a node, the members' day posts and a day note's time (testnet-10, 12 December 2026)

Step O0 of docs/DESIGN-OPTIONS.md: BTCUSDT's four members (`member run --answer --post-days --day-daa 7200`) post
their kept signature of each day of the market unasked, a short day of 7,200 DAA (twelve minutes) standing in for
864,000; the probe (`tools/options/day_note_probe.py --write`) reads the posts at the node, times the quorum, and
writes the day's note with the library's `KpfPriceWrite` standing in for the day table of O1. Ten days.

## The result

| day (DAA) | posts read | quorum after the day | note sent after the day | price (KAS) |
|---|---|---|---|---|
| 646,832,700 | 3 | 249.8 s | 263.2 s | 46.655 |
| 646,839,900 | 3 | 294.4 s | 308.7 s | 46.59635 |
| 646,847,100 | 3 | 205.8 s | 219.8 s | 46.49075 |
| 646,854,300 | 3 | 75.1 s | 88.5 s | 46.48925 |
| 646,861,500 | 2 | none | none | |
| 646,868,700 | 0 | none (the members restarted over it) | none | |
| 646,875,900 | 3 (4 sent) | 78.0 s | 92.1 s | 46.49135 |
| 646,883,100 | 3 | 69.9 s | 83.9 s | 46.7395 |
| 646,890,300 | 3 | 70.6 s | 84.9 s | 46.68185 |
| 646,897,500 | 3 | 74.6 s | 88.9 s | 46.65965 |

After the fix below: the quorum 70 to 78 s after the day, the note 84 to 92 s after; every member's post accepted.
The first post lands about 50 s after the day: a member signs the time 20 DAA after it (`--lag`) and posts in its next
round of answers. The feed's log over 48.1 hours: 62.5 % a year (3.27 % a day); the last whole day, 58.6 %.

## What the run found

1. Two of the four members' posts were refused every round as orphans: each spent a change it kept from its own
   earlier send, which the node had dropped. On the fifth day two posts were too few for a quorum. Fixed in `7ef4f63`:
   a send refused as an orphan lets the kept change go, and the next round spends a coin the node lists.
2. A member restarted across a day has no kept signature of it and never signs a past time anew: that day has no note
   from it. A day needs three of four members running through it.
3. The first probe was given an epoch table written before its transaction was accepted (no DAA in it) and read
   nothing; a table read again with the node (`node status --update`) serves.
4. Not run here: the day table and day note of O1 (the stand-in is the library's price note), a day of 864,000 DAA.
