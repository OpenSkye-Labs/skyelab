//! A file row's icon by its type, from the kit's own icons (T3 shows one per type).

use crate::ui::SkyeIcon;

/// The icon for a file named `name` (no folder part).
pub(in crate::workspace) fn file_icon(name: &str) -> SkyeIcon {
    let lower = name.to_ascii_lowercase();
    if lower == ".gitignore" || lower == ".gitattributes" {
        return SkyeIcon::GitBranch;
    }
    let ext = lower.rsplit_once('.').map_or("", |(_, e)| e);
    match ext {
        "rs" | "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "py" | "go" | "c" | "h" | "cc"
        | "cpp" | "hpp" | "java" | "kt" | "swift" | "rb" | "php" | "cs" | "m" | "mm" | "scala"
        | "zig" | "lua" | "dart" | "ex" | "exs" | "vue" | "svelte" | "sql" => SkyeIcon::Code,
        "md" | "mdx" | "txt" | "rst" | "adoc" => SkyeIcon::FileText,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "ico" | "bmp" | "tiff" | "avif" => {
            SkyeIcon::Image
        }
        "sh" | "bash" | "zsh" | "fish" | "ps1" | "bat" | "cmd" => SkyeIcon::Terminal,
        "toml" | "yaml" | "yml" | "json" | "jsonc" | "ini" | "cfg" | "conf" | "env" | "xml"
        | "plist" => SkyeIcon::Settings,
        "lock" => SkyeIcon::Lock,
        "html" | "htm" => SkyeIcon::Globe,
        "css" | "scss" | "sass" | "less" => SkyeIcon::Palette,
        "diff" | "patch" => SkyeIcon::FileDiff,
        _ => SkyeIcon::File,
    }
}
