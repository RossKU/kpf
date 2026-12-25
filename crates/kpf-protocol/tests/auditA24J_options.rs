//! Review A24J (docs/audit/REVIEW-A24J-options-tokens.md): the options on 183 bytes attacked at the engine, on the world of
//! `auditO2_merge.rs`. What a statement writes is counted here in 128 bits from the scripts' text, apart from the builders.
#![allow(non_snake_case, dead_code, unused_imports)]

mod stack;

include!("a24j/world.rs");
include!("a24j/deadend.rs");
include!("a24j/lies.rs");
include!("a24j/risk.rs");
