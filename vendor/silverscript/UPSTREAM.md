# Vendored SilverScript

| | |
|---|---|
| Upstream | SilverScript (Kaspa developers), ISC license, see `LICENSE` and `CREDITS.md` |
| Version | v1.0.0 |
| Commit | `3ed973335b59269293564805cc2c58a14595ec03` ("Prepare SilverScript 1.0 and clarify ABI artifact validation (#248)") |
| Crates kept | `silverscript-lang` (`src/`, `std/`, `Cargo.toml`), `silverscript-abi` |
| Dropped | tests, debugger crates, debug-artifact crate, editor extensions, tree-sitter grammar, docs |

The first commit that added this directory is byte-identical to the upstream blobs at the
commit above (line endings LF). Everything below was changed afterwards and is visible as a
normal git diff of `vendor/silverscript`.

## Why the fork exists

Upstream v1.0.0 pins rusty-kaspa to git revision `a41a333b`. KOB targets the Toccata
mainnet node v2.1.0 (tx v1, covenants, compute budget), and upstream v1.0.0 does not build
against it (upstream issue #256). Until that is fixed upstream, KOB keeps this small fork and
uses a single rusty-kaspa version across the whole workspace: `tag = "v2.1.0"` (see the root
`Cargo.toml`). This directory can be dropped, and the root `silverscript-*` dependencies
switched to upstream, once upstream releases a version that builds against rusty-kaspa v2.1.0.

## Changes

1. **rusty-kaspa v2.1.0 API renames** (`patches/0001-rusty-kaspa-v2.1.0-api.patch`, 7 files,
   +20/-20 lines, source only):
   - `max_ops_per_script(true)`, `max_scripts_size(true)`, `max_script_element_size(true)`
     became the constants `MAX_OPS_PER_SCRIPT`, `MAX_SCRIPTS_SIZE`, `MAX_SCRIPT_ELEMENT_SIZE`.
   - `EngineFlags { covenants_enabled }` was removed; covenants are always on, so
     `ScriptBuilder::with_flags(..)` became `ScriptBuilder::new()` and `EngineFlags::default()`.
   - `deserialize_i64(bytes, bool)` lost its second argument.
   - `MAINNET_PARAMS.new_max_signature_script_len` became `max_signature_script_len`.
   - The patch was derived from the working v2.1.0 port of upstream v1.0.0; only the hunks
     under `silverscript-lang/src` and `silverscript-abi/src` are kept. Patch hunks for tests
     and the debugger are not vendored. One import was tidied and the result rustfmt-formatted.
2. **Cargo wiring.** The crates now live in the KOB workspace: dependencies on rusty-kaspa and
   shared crates come from the root `[workspace.dependencies]`; package metadata (version,
   edition 2024, license, rust-version 1.94.0) is written out explicitly because the KOB
   crates use edition 2021. Dev-dependencies that only served the dropped `tests/` directory
   (`kaspa-consensus`, `kaspa-addresses`, `kaspa-muhash`, `borsh`, `risc0-zkvm`, `sha2`,
   `tokio`) were removed.
3. **wasm32 randomness.** Both crates declare, under
   `[target.wasm32-unknown-unknown.dependencies]`, the `getrandom` 0.3 (`wasm_js`) and 0.2
   (`js`) backends. getrandom 0.3 additionally needs the cfg flag
   `--cfg getrandom_backend="wasm_js"`, set once for the whole workspace in
   `.cargo/config.toml`. With this, `silverscript-lang`, `silverscript-abi` and `kob-wasm`
   build for `wasm32-unknown-unknown`. This block is a KOB addition, not part of upstream.

## Updating

Re-import the two crates from a newer upstream commit, re-apply the changes above (or drop the
ones upstream already contains), then run `cargo test --workspace` and
`scripts/build-contracts.sh --check`; the contract artifacts must stay byte-identical unless
the change is intentional.

## In KPF (17 December 2026)

Copied from KOB's `vendor/silverscript` at KOB `ed161480` into KPF's own tree, so that KPF builds without
the KOB clone. The two crates are members of KPF's workspace. Changes after the copy:

4. **rusty-kaspa v2.3.0.** The workspace pins `tag = "v2.3.0"` and Rust 1.95. v2.3.0 removed the ZK SDK
   (`kaspa-txscript-zk-sdk`, rusty-kaspa #1196): the dependency is gone, and `r0.g16.verify` is refused by
   the compiler as unsupported (its opcode is deprecated in v2.3.0). No KPF script uses it. The script
   engine of v2.3.0 runs the same opcodes as v2.1.0.
5. **Shorter code of the same effect, `CompileOptions::optimize_size`** (off by default, so that what was
   compiled without it keeps its bytes; KPF's library is compiled with it: `kpf_artifacts::LIBRARY_OPTIONS`,
   docs/SIZE-V23.md). Where debug infos are recorded the rewrites that move byte offsets do not apply.
   - `compile/statement.rs`: an `if` joins its two paths in the cheaper of the two layouts (an `if`
     without `else` gets an `else` that lifts the assigned variables, where that is shorter than sinking
     them on the other path); the else branch is compiled ahead into a scratch builder to learn its layout.
   - `stack_bindings.rs`: a reordering by `ROLL` alone where shorter than through the altstack; a block's
     locals dropped in one sweep (the bindings kept above parked on the altstack, the dropped two at a
     time with `2DROP`) where shorter than one by one.
   - `inline_functions.rs`: a call of a function whose body is one `return e` becomes `e`, its parameters
     replaced by the arguments (cast to the parameter's type) where an argument is a literal or a name, or
     read once; other arguments are bound as before. A call that returns nothing is inlined in a block.
   - `fold_constants.rs` (new): `+ - * / %` of integer constants computed at compile time where the VM
     would compute it without failing.
   - `compile/expression.rs`, `compile/statement.rs`: the last read of a binding owned by the block (at an
     entry's top level, its parameters too) moves it (`ROLL`) instead of copying it (`PICK`), found by a
     counting pass over the expression; only in a definition, a `require`, an assignment and an `if`'s
     condition, never in a ternary. `x = f(x)` moves the old x at its last read in `f(x)` and binds the new
     value on top, with nothing to drop.
   - `compile/peephole.rs` (new): copies re-emitted with `2DUP`, `3DUP`, `2OVER`, `DUP`; `DROP DROP` as
     `2DROP`; `EQUAL VERIFY`, `NUMEQUAL VERIFY`, `CHECKSIG VERIFY` fused; `SWAP DROP` as `NIP`; `1 ADD`,
     `1 SUB`, `0..2 ROLL`, `TOALTSTACK FROMALTSTACK` and `SIZE [NIP] 1 DIV` shortened; two pushes joined by
     `CAT` pushed as one.
   - Tests: `compile/peephole.rs`, `fold_constants.rs`, `stack_bindings.rs` and `size_tests.rs` (contracts
     compiled both ways and run in the engine on random inputs: each accepts what the other accepts).
6. **More of the same, `CompileOptions::optimize_size` alone** (December 2026, docs/SIZE-V23.md, "The compiler again").
   - `fold_constants.rs`: comparisons of integer constants, `!`, `true && e` and `false || e` settled at compile time; an
     `if` on a constant keeps the branch it takes, so a script compiled with a constant of its constructor holds only
     what it runs (`false && e` stays: the VM computes `e` and fails where it fails); a local integer of a constant value
     that nothing assigns is read as that constant and holds no place on the stack; a value assigned over before
     anything reads it is never made; `x + 0`, `x * 1` and nothing times a name are the number they are; `require(true)`
     asks nothing. Settled four times over, as a branch settled away may have held a local's one assignment.
   - `for.rs`: a loop from a constant to a value read at entry has each iteration's index known: iteration `t` is held to
     the end by its own number, and no counter is kept. Its range is still required within the loop's most.
   - `short_forms.rs` (new): `int x = 0; if (c) { x = 1; }` is the number of `c`; `if (x < e) { x = e; }` is `MAX`, with
     `>` `MIN`; `if (x < 0) { x = 0 - x; }` is `ABS`; a flag only ever 0 or 1 set by `if (c)` is `BOOLOR`; an address is
     its constant head and the hash after it.
   - `compile/statement.rs`: a block moves out what the blocks around it read last in it; a variable whose first value
     nothing reads is bound where it is first assigned; the parameters' sizes are checked in one round of the stack, each
     brought to the top once, where that is shorter; the length of a `byte[]` is no longer held to a multiple of one, and
     an integer parameter that every path through the entry reads as a number is not first held to eight bytes, as the VM
     reads no longer number (`a_parameter_of_nine_bytes_is_refused`).
   - `compile/peephole.rs`: two bounds of one item in one `WITHIN`, and none before a `WITHIN` that holds as much; a pushed
     number times one as that number; `0 NUMEQUAL` as `NOT`, `0 NUMNOTEQUAL` as
     `0NOTEQUAL`, `NUMEQUAL NOT` as `NUMNOTEQUAL`, `0 x SUB` as `x NEGATE`, `c NOT IF` as `c NOTIF`, `SWAP NIP` as `DROP`.
   - Tests: `size_tests.rs` (`what_a_constant_settles_accepts_the_same`, `short_forms_accept_the_same`, each against a
     reference in Rust and the plain compile) and `compile/peephole.rs`.
   - Review (docs/REVIEW-COMPILER-6.md, `tests/size_differential.rs`): no KPF script differed from its plain compile; six
     forms no KPF source has did. Five are closed, without a byte changed in what is pinned: a flag is joined by `BOOLOR`
     only where it is an `int`; `true && e` is `e` only where e is the VM's own true or false; a parameter in an array
     written out whose length alone is asked is not taken for read, and a call in one is made (change 5); an entry that
     holds a `temporal` has no `MAX`, `MIN` or `ABS`, as its bytes would show the number written again. One stands, to
     be kept out of the sources until it is fixed: `x * 0`, `x + 0` and `x * 1` no longer read x where it is a cast of
     more than eight bytes.
