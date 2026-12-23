//! `kpf-artifacts write` regenerates `contracts/legacy/artifacts/`; `kpf-artifacts check` compares a fresh compile with it;
//! `kpf-artifacts size FILE.sil ...` says the bytes each source compiles to (a script whose one value is its version).

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("write") => {
            for f in kpf_artifacts::write() {
                println!("wrote contracts/{f}");
            }
        }
        Some("check") => {
            let d = kpf_artifacts::check();
            if d.is_empty() {
                println!("pinned artifacts match a fresh compile");
            } else {
                for l in d {
                    eprintln!("{l}");
                }
                eprintln!("regenerate with: cargo run -p kpf-artifacts -- write");
                std::process::exit(1);
            }
        }
        Some("size") => {
            for f in std::env::args().skip(2) {
                println!("{} {f}", kpf_artifacts::size_of(std::path::Path::new(&f)));
            }
        }
        Some("hex") => {
            for f in std::env::args().skip(2) {
                println!("{}", kpf_artifacts::hex_of(std::path::Path::new(&f)));
            }
        }
        _ => {
            eprintln!("usage: kpf-artifacts write | check | size FILE.sil ...");
            std::process::exit(2);
        }
    }
}
