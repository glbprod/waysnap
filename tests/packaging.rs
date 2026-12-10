//! Garde-fous sur les métadonnées du paquet Debian (Cargo.toml).

const MANIFEST: &str = include_str!("../Cargo.toml");

fn deb_section() -> &'static str {
    let start = MANIFEST
        .find("[package.metadata.deb]")
        .expect("cargo-deb metadata");
    let rest = &MANIFEST[start + 1..];
    &MANIFEST[start..start + 1 + rest.find("\n[").unwrap_or(rest.len())]
}

#[test]
fn deb_depends_on_supported_labwc_and_resolves_libraries() {
    let deb = deb_section();
    assert!(deb.contains("depends = \"$auto, labwc (>= 0.20.2)\""));
}

#[test]
fn deb_installs_binary_and_docs_only() {
    let deb = deb_section();
    assert!(deb.contains(r#"["target/release/waysnap", "usr/bin/", "755"]"#));
    for line in deb.lines().filter(|l| l.trim_start().starts_with("[\"")) {
        assert!(
            line.contains("\"usr/bin/\"") || line.contains("\"usr/share/doc/waysnap/\""),
            "unexpected asset destination: {line}"
        );
    }
}

#[test]
fn gui_is_a_default_feature() {
    assert!(MANIFEST.contains("default = [\"gui\"]"));
    assert!(MANIFEST.contains("gui = [\"dep:gtk4\", \"dep:gtk4-layer-shell\"]"));
}

#[test]
fn license_stays_mit() {
    assert!(MANIFEST.contains("license = \"MIT\""));
}
