# Live run 20: the rest of the account family on testnet-10 (29 November 2026)

> Names in this record are of its day: see `docs/NAMING-AUDIT.md` section 2 (and `docs/GLOSSARY.md`) for today's.

On the library, the registry and the shard of live run 19, with a release build. Driven by a subagent from the
script `run/live20/run.sh` (not in the repository): six runs of the script, no defect of the tool found.

| Step | Commands | Result |
|---|---|---|
| A new account; a long of ten from 10; a long of three from 12 | `acct-open`, `acct-enter`, `stated-settle` | accepted: an account of two legs |
| A gain taken out of a leg that stays | `acct-mark`, `stated-settle`, `shard-note` | accepted |
| A leg leaves for an account of its own; the two are joined; the legs made one | `acct-split`, `acct-join`, `acct-merge` | accepted: one leg of thirteen units from 11.90769231 KAS |
| An option: a series listed, a held call entered, its day written "none", the leg ended | `shard-row`, `acct-enter --kind call`, `shard-day`, `acct-day-end` | accepted: the coins change by 0 KAS |
| A statement disputed at its end and answered | `acct-mark`, `stated-dispute --point 0`, `stated-answer` | accepted: "the point 0 is RIGHT" |

**What the run showed.**

- **An entry in time**: with the release build `acct-enter` takes three to five seconds (nine with the debug
  build of run 19). The entries landed in time but one, whose funder's coin the script saw 26 seconds after it
  landed. What is left of run 19's problem is the tool's: the user should not have to make a fresh coin and say
  its time by hand (`--t0` taken from the funder's newest coin, and a coin made where none is fresh).
- **Rules met on the way** (each refused as it should): a user's statement is of a time at least 400 DAA after
  its account's last statement; a leg that enters next to a leg of its market enters at that leg's price; a mark
  is refused where the leg gained too little.
- **Not run on the chain yet**: a call, tokens, `buy`, an answer of a price by a citation, the loop over more
  than one round with trades for the chart.
