# Review of the compiler's size work (24 December 2026)

What was asked: does the vendored SilverScript compiler, with `CompileOptions::optimize_size`, ever make a script that
accepts what the source refuses, or refuses what the source accepts? The size work is changes 5 and 6 of
`vendor/silverscript/UPSTREAM.md` (commits 1a75cf78 and 11d86a27 are change 6). The reference is the same compiler
with the option off, whose bytes the size work does not change. The review changed no compiler or script source; the
fixes followed it.

## Answer

- **For KPF's scripts: no difference was found**, and none of the findings below touches one: no live script and no
  legacy one has a `bool`, a `temporal`, a byte flag, an array asked only for its length, or a number cast from bytes
  whose length is not already fixed by the slice it comes from.
- **For the language: yes, in six forms** (five from the review, the sixth from its generator once it wrote the form of
  the fourth). Each was a missing side condition in one place. **All six are fixed** (24 December 2026). 1, 2, 4, 5
  and 6 changed no pinned artifact by a byte; 3 changes the ones listed under "What the
  fixes cost". Each has a small contract, a witness and a test in
  `vendor/silverscript/silverscript-lang/tests/size_differential.rs`.

## What the engine reads, which every side condition rests on

- A number is up to eight bytes, in any encoding: `0x0500` is 5, and `0x80` is nothing. Nine bytes fail every opcode that
  reads a number. So "the VM reads no longer number" is right, and "a number has one encoding" is not.
- `VERIFY`, `IF` and `NOTIF` read truth from bytes of any length. `BOOLAND`, `BOOLOR`, `NOT` and `0NOTEQUAL` read a
  number, and write the VM's own 1 or nothing.
- The source cannot see an `int`'s encoding: the type checker refuses `byte[](x)` of an int, and `x as byte[N]`, a state
  and an array write the number again. It can see a `bool`'s, a `byte`'s and a `temporal`'s, by a cast to `byte[]`, and
  so an `int`'s after all by `byte[](temporal(x))` (the review first said it could not).

## Findings

What each says of the small script is what it did before the fix.

| | Severity | What | KPF scripts | Now |
|---|---|---|---|---|
| 1 | High for the language | A flag of type `byte` is joined by `BOOLOR` | none | fixed |
| 2 | Medium for the language | `true && b` and `false \|\| b` become `b` as the witness gave it | none | fixed |
| 3 | Low | `x * 0`, `x + 0`, `x - 0`, `x * 1` no longer read x | none | fixed |
| 4 | Low | A parameter in an array asked only for its length counts as read | none | fixed |
| 5 | Low | `MAX` and `MIN` write a `temporal` again in its shortest form | none | fixed |
| 6 | Low | A call in an array asked only for its length is not made (change 5) | none | fixed |

All six were reproduced in the engine.

**1. A byte flag.** `short_forms.rs`, `flags_of` and the `OR` case of `assigned`. The source `byte b = 0; if (a > 0) {
b = 1; }` keeps one byte, `0x00` or `0x01`. The small script joins `0x00` and the condition with `BOOLOR`, which leaves
the empty string where neither holds. With `require(b != byte(0))` and `a` of nothing, the source refuses and the small
script accepts; with `==` it is the other way about. A script that hashes or writes such a byte writes a state one byte
short. The first case in the same function (`#number`) asked for `int`; this one did not. Fixed: `flags_of` takes a
definition for a flag only where its type is `int`.

**2. A condition with a constant.** `fold_constants.rs`, the last `match` of `visit_expr`. The VM's `BOOLAND` writes 1 or
nothing; what is left in its place is `b` itself, and a `bool` parameter may be `0x02` or `0x80` (its size is held, its
value is not). `bool c = MODE == 1 && q; require(byte[](c) == byte[](0x02));` with MODE 1 and q `0x02`: the source
refuses, the small script accepts. A comparison of two booleans is not affected, as the compiler normalizes both sides.
Fixed: the other side stands alone only where it is the VM's own condition (a comparison, `&&`, `||`, `!`, a
signature check); otherwise the `BOOLAND` or `BOOLOR` is kept.

**3. Arithmetic that changes nothing.** `fold_constants.rs`, `same_number`. A number cast from bytes is not held to eight
bytes: `int(byte[8](d))` of a `byte[] d` is `d` whatever its length, as upstream has it. The arithmetic was what
refused it. `int x = int(byte[8](d)); require(x * 0 == 0);` with nine bytes: the source refuses, the small script
accepts. Nothing can be done with the nine bytes afterwards as a number, so what is lost is the refusal alone. A
parameter, a loop's index and a result of arithmetic are held elsewhere. The arithmetic also wrote the number in its
shortest form, which `byte[](temporal(x + 0))` shows. Fixed: the arithmetic is left out only where the other
side is a number the VM computed (arithmetic, a length, a literal), and `x * 0` of a name is computed again.

**4. An array asked for its length.** `compile/statement.rs`, `read_as_numbers`. `[p + 1, 2].length` is the constant 2 and
its elements are never compiled, but `p` is counted as read by every path, so its size is not held.
`require(int[2]{p + 1, 2}.length == 2);` with `p` of nine bytes: the source refuses, the small script accepts. As in 3,
wherever `p` is read it still fails. Fixed: the visitor passes over an array written out under `.length`.

**5. The greater of two temporals.** `short_forms.rs`, `MAX` and `MIN`. `if (m < e) { m = e; }` leaves the bytes of m or
e; `MAX` writes the number again. `byte[](m)` of a `temporal` given as `0x0500` is `0x0500` in the source and `0x05` in
the small script: it accepts one witness the source refuses and refuses one it accepts. An `int` cast to `temporal` afterwards
shows the same, and so does `ABS`; asking only that x be an `int`, as this review first proposed, would not have been
enough. Fixed: an entry that holds a `temporal`, defined or cast, keeps the `if`s.

**6. A call in an array asked for its length.** `inline_functions.rs`, of change 5. A call of a function of one `return` was
put in place as an expression, on the ground that an expression computes each of its parts; in `[f(x), 2].length`
nothing is computed. With `f(n)` returning `10 / n` and x of nothing, the source refuses (the call is bound before) and
the small script accepted. An argument read once in such an array of the function called went the same way. What is lost is
a refusal alone. Fixed: such a call, and such an argument, is bound before, as without the option.

**What the fixes cost.** 1, 2, 4, 5 and 6: 0 bytes, every pinned artifact as it was. 3: 71 bytes over the library's 132 scripts (336,816 to 336,887).
Eleven scripts were pinned anew:

| Script | Before | After |
|---|---|---|
| `KpfBiStateTicketCut` | 2,183 | 2,202 |
| `KpfLibCopy` | 802 | 814 |
| `KpfBiStateTicketOption` | 2,425 | 2,434 |
| `KpfStmtApplyVault` | 1,025 | 1,033 |
| `KpfBiStateWithdraw` | 1,247 | 1,254 |
| `KpfStmtApplyPaid` | 735 | 741 |
| `KpfBiStateTicketLegsBehind` | 2,821 | 2,825 |
| `KpfBiStateWithdrawOption` | 1,749 | 1,753 |
| `KpfBiRiskOptionSearch` | 4,578 | 4,580 |
| `KpfBiAnswerCloseOption`, `KpfBiAnswerCloseOptionBehind` | 1,921; 1,831 | the same, the address of `KpfBiRiskOptionSearch` in them |

Two more things, not findings:

- About 5 in 1,000 random contracts compile without the option and are refused with it: a constant the size work brings
  to light is one the compiler refuses (a loop's range past its most, a division by zero in an array of constants). The
  refusal is at compile time, so no script is made. The other way about happens where such a constant stands in a branch
  no constant takes.
- 191 of 3 million accepted runs of random contracts cost more script units with the option. No KPF script did on a
  transaction of the tests. The committed budget is measured on the script as compiled, so nothing depends on it.

## What was looked at and held

- **A parameter not held to eight bytes first.** Every form counted as a read (an operand of arithmetic or of a
  comparison, a bound of a slice, an index, an argument of an `Op...` call, `as byte[N]`) ends in an opcode that refuses
  nine bytes, on every path (finding 4 was the one exception). `x as byte[N]` is `NUM2BIN`, which reads a number. A boolean's size is
  always held.
- **A bound a WITHIN holds left out.** Both read the same item (the same depth, a copy that leaves the stack as it was),
  both read it as a number, and the constants are canonical pushes. `x > 2^63 - 1` is not rewritten, as the bound has no
  successor.
- **Constants.** A result the VM could not write (an overflow, a division by zero, -2^63) is not folded. `false && e` is
  computed. Names bound in the entry are never read as constants.
- **Loops.** Zero turns, a negative or a too large end, a start below zero: the range is required first, and iteration t
  runs only where t is below the end, as before. The source may not assign a loop's index.
- **Values moved out.** A binding dies only where nothing later in its block reads or assigns it, never in a ternary or in
  one branch of an `if`; both branches end with the same bindings.
- **A value never made.** Only a constant is left out, and only where every path assigns it before any reads it.
- **Peephole.** `0 x SUB` as `NEGATE`, `NOT IF` as `NOTIF`, `0 NUMEQUAL` as `NOT` and the rest read the same operands as
  numbers and fail on the same ones.

## How it was tested

- **Random contracts** (`size_differential.rs`): a generator of contracts with helper functions, nested branches, loops of
  constant, read and zero turns, flags, bounds, variables assigned over, slices, splits, arrays, casts and
  introspection, on witnesses of any encoding and wrong lengths. The two scripts must agree on the verdict and on the
  stack an entry returns. The last wide run: **186,688 contracts, 9,334,400 witnesses, 3,057,524 accepted, 0
  differences** outside the five forms. With those forms written too, 74 of 16,000 contracts differed, each holding
  one of them, which also shows that the comparison finds a fault of this kind. With the fixes of 1, 2 and 4, 6 of
  24,000 differed, all of them finding 3; with that of 3 as well, none did. The bounded run in the repository takes
  400 contracts and some seconds.
- **After the fixes** the generator writes every one of these forms always, times too. With 1, 2, 4, 5 and 6 fixed:
  150,281 contracts, 7,514,050 witnesses, 2,662,522 accepted, 0 differences (the run before it had found finding 6).
  With 3 fixed as well: 75,267 contracts, 3,763,350 witnesses, 1,317,889 accepted, 0 differences.
- **Real scripts**: every input of the transactions of `kpf-protocol`'s tests that runs a library script was run again, in
  the same transaction, by the script the same source compiles to without the option, as given and with 24 mutations of
  its arguments (numbers moved, negated, padded to 8 and 9 bytes, negative zeros, bytes flipped, cut and added,
  arguments exchanged). **7,130,900 runs of 140 scripts** (131,002 accepted as given and 301,610 when mutated), and
  **2,922,521 runs of `KpfObject`** in a second pass (825,446 accepted when mutated): **0 differences**.
  `KpfBiStateTicketOption` was only ever refused in those tests, so for it only refusals were compared. One test
  (`auditO2_merge`) was stopped part way, its searches too slow with 50 runs in place of one. The hook was in
  `verify::run_raw` and is not kept.

Not covered: the compiler without the option against the language's documents (upstream's own correctness); signature
opcodes and covenant opcodes in random contracts (the real scripts have them); structs and state calls
(`readInputState`, `validateOutputState`), which no KPF library script uses; a machine-checked proof of any rewrite.
