//! Penjaga sandbox: crate agen tidak boleh punya kode jaringan.
//!
//! Ini pemeriksaan teks, bukan jaminan formal. Bukti yang lebih kuat adalah
//! `scripts/agent-sandbox.sh`, yang menjalankan seluruh alur di dalam
//! `unshare -rn` setelah probe keluar gagal.

use std::path::Path;

const BANNED: [&str; 8] = [
    "TcpStream",
    "TcpListener",
    "UdpSocket",
    "std::net",
    "to_socket_addrs",
    "reqwest",
    "hyper",
    "tokio",
];

#[test]
fn agent_sources_do_not_use_the_network() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut checked = 0;
    for entry in std::fs::read_dir(dir.join("src")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|value| value.to_str()) != Some("rs") {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        for token in BANNED {
            assert!(
                !source.contains(token),
                "`{}` memakai `{token}`; crate agen tidak boleh punya kode jaringan",
                path.display()
            );
        }
        checked += 1;
    }
    assert!(checked >= 5, "expected the agent modules in src/");
}

#[test]
fn manifest_pulls_no_network_crate() {
    let manifest =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")).unwrap();
    for token in ["reqwest", "hyper", "tokio", "ureq"] {
        assert!(!manifest.contains(token), "Cargo.toml memuat `{token}`");
    }
}
