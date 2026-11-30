//! Acceptance (#97): file rows draw an icon for their type, from the kit's own icons.

use super::file_icons::file_icon;
use crate::ui::SkyeIcon;

#[test]
fn each_type_gets_its_icon() {
    let cases = [
        ("main.rs", SkyeIcon::Code),
        ("app.ts", SkyeIcon::Code),
        ("tool.py", SkyeIcon::Code),
        ("server.go", SkyeIcon::Code),
        ("README.md", SkyeIcon::FileText),
        ("notes.txt", SkyeIcon::FileText),
        ("shot.PNG", SkyeIcon::Image),
        ("logo.svg", SkyeIcon::Image),
        ("build.sh", SkyeIcon::Terminal),
        ("Cargo.toml", SkyeIcon::Settings),
        ("ci.yaml", SkyeIcon::Settings),
        ("package.json", SkyeIcon::Settings),
        ("Cargo.lock", SkyeIcon::Lock),
        ("yarn.lock", SkyeIcon::Lock),
        ("index.html", SkyeIcon::Globe),
        ("site.css", SkyeIcon::Palette),
        ("fix.patch", SkyeIcon::FileDiff),
        ("change.diff", SkyeIcon::FileDiff),
        (".gitignore", SkyeIcon::GitBranch),
        ("LICENSE", SkyeIcon::File),
        ("data.bin", SkyeIcon::File),
    ];
    for (name, icon) in cases {
        assert_eq!(file_icon(name), icon, "ICON: {name}");
    }
}
