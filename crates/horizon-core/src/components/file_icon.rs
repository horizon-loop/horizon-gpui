//! `FileIcon`: a file or folder icon by kind (web `icons/fileTypes.tsx`).
//!
//! Structural kinds (folders, module, image, plain file) are a tinted lucide glyph at `size`; language and data kinds
//! are a monogram badge: web `inline-grid place-items-center rounded-hz-chip font-hz-sans text-[7px] leading-none
//! font-bold text-hz-fg-on-accent shadow-hz-hi`, 15 x 15 px whatever the `size`, filled with the kind's `cat-N`.
//! The web's `tracking-[-0.02em]` (0.14px at 7px) is dropped: GPUI has no letter-spacing.

use crate::components::icon::{Icon, IconName};
use crate::components::tag::CatColor;
use crate::components::text::exact_line_with;
use crate::theme::{ActiveTheme, ThemeName};
use gpui::{App, BoxShadow, FontWeight, IntoElement, ParentElement, RenderOnce, Styled, Window, div, point, px};

/// File kinds (web `FileKind`, same order).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FileKind {
    Folder,
    FolderOpen,
    Module,
    SourceFolder,
    TestFolder,
    Resources,
    Ts,
    Tsx,
    Js,
    Jsx,
    Json,
    Css,
    Html,
    Md,
    Kotlin,
    Java,
    Go,
    Rust,
    Python,
    Swift,
    Yaml,
    Toml,
    Xml,
    Sql,
    Shell,
    Docker,
    Git,
    Lock,
    Image,
    Env,
    Config,
    #[default]
    File,
}

/// How a kind is drawn: a lucide glyph in a colour, or a two-letter monogram on a `cat-N` badge.
enum Look {
    Glyph(IconName, Option<CatColor>),
    Monogram(&'static str, CatColor),
}

impl FileKind {
    /// The web name (`"folder-open"`, `"ts"`, ..).
    pub fn name(self) -> &'static str {
        match self {
            FileKind::Folder => "folder",
            FileKind::FolderOpen => "folder-open",
            FileKind::Module => "module",
            FileKind::SourceFolder => "source-folder",
            FileKind::TestFolder => "test-folder",
            FileKind::Resources => "resources",
            FileKind::Ts => "ts",
            FileKind::Tsx => "tsx",
            FileKind::Js => "js",
            FileKind::Jsx => "jsx",
            FileKind::Json => "json",
            FileKind::Css => "css",
            FileKind::Html => "html",
            FileKind::Md => "md",
            FileKind::Kotlin => "kotlin",
            FileKind::Java => "java",
            FileKind::Go => "go",
            FileKind::Rust => "rust",
            FileKind::Python => "python",
            FileKind::Swift => "swift",
            FileKind::Yaml => "yaml",
            FileKind::Toml => "toml",
            FileKind::Xml => "xml",
            FileKind::Sql => "sql",
            FileKind::Shell => "shell",
            FileKind::Docker => "docker",
            FileKind::Git => "git",
            FileKind::Lock => "lock",
            FileKind::Image => "image",
            FileKind::Env => "env",
            FileKind::Config => "config",
            FileKind::File => "file",
        }
    }

    /// Web `MONO`, `COLOR` and `GLYPH` in one table. A glyph without a category colour is `fg-subtle`.
    fn look(self) -> Look {
        use CatColor::*;
        use Look::{Glyph, Monogram};
        match self {
            FileKind::Folder => Glyph(IconName::Folder, None),
            FileKind::FolderOpen => Glyph(IconName::FolderOpen, None),
            FileKind::Module => Glyph(IconName::Box, Some(Cat1)),
            FileKind::SourceFolder => Glyph(IconName::Folder, Some(Cat1)),
            FileKind::File => Glyph(IconName::File, None),
            FileKind::TestFolder => Glyph(IconName::Folder, Some(Cat6)),
            FileKind::Resources => Glyph(IconName::Folder, Some(Cat5)),
            FileKind::Image => Glyph(IconName::Image, Some(Cat3)),
            FileKind::Ts => Monogram("TS", Cat1),
            FileKind::Tsx => Monogram("TX", Cat1),
            FileKind::Js => Monogram("JS", Cat1),
            FileKind::Jsx => Monogram("JX", Cat1),
            FileKind::Kotlin => Monogram("KT", Cat2),
            FileKind::Swift => Monogram("SW", Cat2),
            FileKind::Html => Monogram("<>", Cat3),
            FileKind::Css => Monogram("CS", Cat3),
            FileKind::Java => Monogram("JV", Cat4),
            FileKind::Rust => Monogram("RS", Cat4),
            FileKind::Json => Monogram("{}", Cat5),
            FileKind::Yaml => Monogram("YM", Cat5),
            FileKind::Toml => Monogram("TM", Cat5),
            FileKind::Env => Monogram("EV", Cat5),
            FileKind::Go => Monogram("GO", Cat6),
            FileKind::Python => Monogram("PY", Cat6),
            FileKind::Config => Monogram("CF", Cat6),
            FileKind::Shell => Monogram("SH", Cat6),
            FileKind::Xml => Monogram("XM", Cat7),
            FileKind::Sql => Monogram("SQ", Cat7),
            FileKind::Docker => Monogram("DK", Cat7),
            FileKind::Md => Monogram("MD", Cat8),
            FileKind::Lock => Monogram("LK", Cat8),
            FileKind::Git => Monogram("GT", Cat8),
        }
    }
}

/// Web `EXT`: the kind of a lower-case extension.
fn kind_from_extension(ext: &str) -> FileKind {
    match ext {
        "ts" | "mts" | "cts" => FileKind::Ts,
        "tsx" => FileKind::Tsx,
        "js" | "mjs" | "cjs" => FileKind::Js,
        "jsx" => FileKind::Jsx,
        "json" | "jsonc" => FileKind::Json,
        "css" | "scss" => FileKind::Css,
        "html" | "htm" => FileKind::Html,
        "md" | "mdx" => FileKind::Md,
        "kt" | "kts" => FileKind::Kotlin,
        "java" => FileKind::Java,
        "go" => FileKind::Go,
        "rs" => FileKind::Rust,
        "py" => FileKind::Python,
        "swift" => FileKind::Swift,
        "yaml" | "yml" => FileKind::Yaml,
        "toml" => FileKind::Toml,
        "xml" => FileKind::Xml,
        "sql" => FileKind::Sql,
        "sh" | "bash" | "zsh" => FileKind::Shell,
        "lock" => FileKind::Lock,
        "png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" => FileKind::Image,
        "env" => FileKind::Env,
        "config" | "conf" | "cfg" | "ini" => FileKind::Config,
        _ => FileKind::File,
    }
}

/// The kind of a file name or path (web `fileKindFromName`): Docker and lock files by name, `.git*` and `.env*`
/// dotfiles, then the extension; unknown names are [`FileKind::File`].
pub fn file_kind_from_name(name: &str) -> FileKind {
    let base = name.rsplit('/').next().unwrap_or(name);
    let lower = base.to_lowercase();
    let lower = lower.as_str();
    if lower == "dockerfile"
        || lower.starts_with("dockerfile.")
        || lower == "docker-compose.yml"
        || lower == "docker-compose.yaml"
    {
        return FileKind::Docker;
    }
    if matches!(lower, "package-lock.json" | "yarn.lock" | "pnpm-lock.yaml" | "cargo.lock" | "go.sum") {
        return FileKind::Lock;
    }
    if lower.starts_with(".git") {
        return FileKind::Git;
    }
    if lower == ".env" || lower.starts_with(".env.") {
        return FileKind::Env;
    }
    match lower.rfind('.') {
        Some(dot) if dot + 1 < lower.len() => kind_from_extension(&lower[dot + 1..]),
        _ => FileKind::File,
    }
}

/// Monogram badge edge length (web `width: 15, height: 15`), independent of `size`.
const BADGE: f32 = 15.;
/// Monogram text size (web `text-[7px] leading-none`).
const BADGE_TEXT: f32 = 7.;

#[derive(IntoElement)]
pub struct FileIcon {
    kind: FileKind,
    size: f32,
}

impl FileIcon {
    /// 16px (the web default size; monogram badges are always 15px).
    pub fn new(kind: FileKind) -> Self {
        FileIcon { kind, size: 16. }
    }

    /// Glyph edge length in px.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
}

impl RenderOnce for FileIcon {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        match self.kind.look() {
            Look::Glyph(icon, cat) => {
                let color = match cat {
                    Some(cat) => cat.color(cx),
                    None => cx.theme().color.fg_subtle,
                };
                Icon::new(icon).size(px(self.size)).color(color).into_any_element()
            }
            Look::Monogram(text, cat) => {
                let sans = cx.theme().font.sans.clone();
                let label = exact_line_with(text.into(), BADGE_TEXT, Some(sans), Some(FontWeight::BOLD), window);
                let theme = cx.theme();
                // `shadow-hz-hi`: `inset 0 1px 0` white at 16% (light) / 25% (dark).
                let hi = gpui::white().opacity(if theme.name == ThemeName::Light { 0.16 } else { 0.25 });
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(BADGE))
                    .rounded(px(theme.radius.chip))
                    .bg(cat.color(cx))
                    .shadow(vec![BoxShadow {
                        color: hi,
                        offset: point(px(0.), px(1.)),
                        blur_radius: px(0.),
                        spread_radius: px(0.),
                        inset: true,
                    }])
                    .text_size(px(BADGE_TEXT))
                    .line_height(px(BADGE_TEXT))
                    .text_color(theme.color.fg_on_accent)
                    .child(label)
                    .into_any_element()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{FileKind, file_kind_from_name};

    #[test]
    fn extensions_map_to_kinds() {
        assert_eq!(file_kind_from_name("InvoiceService.kt"), FileKind::Kotlin);
        assert_eq!(file_kind_from_name("build.gradle.kts"), FileKind::Kotlin);
        assert_eq!(file_kind_from_name("index.mts"), FileKind::Ts);
        assert_eq!(file_kind_from_name("App.TSX"), FileKind::Tsx);
        assert_eq!(file_kind_from_name("server.cjs"), FileKind::Js);
        assert_eq!(file_kind_from_name("tsconfig.jsonc"), FileKind::Json);
        assert_eq!(file_kind_from_name("theme.scss"), FileKind::Css);
        assert_eq!(file_kind_from_name("docs/README.mdx"), FileKind::Md);
        assert_eq!(file_kind_from_name("src/main.rs"), FileKind::Rust);
        assert_eq!(file_kind_from_name("service.yml"), FileKind::Yaml);
        assert_eq!(file_kind_from_name("deploy.zsh"), FileKind::Shell);
        assert_eq!(file_kind_from_name("logo.webp"), FileKind::Image);
        assert_eq!(file_kind_from_name("app.ini"), FileKind::Config);
        assert_eq!(file_kind_from_name("prod.env"), FileKind::Env);
        assert_eq!(file_kind_from_name("deps.lock"), FileKind::Lock);
    }

    #[test]
    fn special_names_win_over_extensions() {
        assert_eq!(file_kind_from_name("Dockerfile"), FileKind::Docker);
        assert_eq!(file_kind_from_name("dockerfile.dev"), FileKind::Docker);
        assert_eq!(file_kind_from_name("infra/docker-compose.yaml"), FileKind::Docker);
        assert_eq!(file_kind_from_name("docker-compose.yml"), FileKind::Docker);
        assert_eq!(file_kind_from_name("package-lock.json"), FileKind::Lock);
        assert_eq!(file_kind_from_name("pnpm-lock.yaml"), FileKind::Lock);
        assert_eq!(file_kind_from_name("Cargo.lock"), FileKind::Lock);
        assert_eq!(file_kind_from_name("yarn.lock"), FileKind::Lock);
        assert_eq!(file_kind_from_name("go.sum"), FileKind::Lock);
        assert_eq!(file_kind_from_name(".gitignore"), FileKind::Git);
        assert_eq!(file_kind_from_name(".github"), FileKind::Git);
        assert_eq!(file_kind_from_name(".env"), FileKind::Env);
        assert_eq!(file_kind_from_name(".env.local"), FileKind::Env);
    }

    #[test]
    fn unknown_names_are_files() {
        assert_eq!(file_kind_from_name("Makefile"), FileKind::File);
        assert_eq!(file_kind_from_name("notes."), FileKind::File);
        assert_eq!(file_kind_from_name("archive.tar.gz"), FileKind::File);
        assert_eq!(file_kind_from_name(".envrc"), FileKind::File);
        assert_eq!(file_kind_from_name(""), FileKind::File);
        assert_eq!(file_kind_from_name("dir/"), FileKind::File);
    }
}
