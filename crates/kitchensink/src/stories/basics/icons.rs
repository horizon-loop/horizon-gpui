//! Web preview stories `Icons/*` and `FileIcon/*` (`horizon-ui/.design-sync/previews/Icons.tsx`,
//! `FileIcon.tsx`).

use crate::registry::{Story, element_fn};
use gpui::{App, Div, IntoElement, ParentElement, SharedString, Styled, Window, div, px};
use horizon_core::components::text::exact_line_with;
use horizon_core::prelude::*;

/// Web grid: `display: grid; gap: 4; grid-template-columns: repeat(6, <column>px); padding: 16`. Rows of six cells
/// (each row a flex row), so the column count never depends on float rounding.
fn grid(column: f32, cells: Vec<Div>) -> Div {
    let mut rows = Vec::with_capacity(cells.len().div_ceil(6));
    let mut cells = cells.into_iter().peekable();
    while cells.peek().is_some() {
        rows.push(div().flex().gap(px(4.)).children(cells.by_ref().take(6).map(|cell| cell.w(px(column)))));
    }
    div().flex().flex_col().gap(px(4.)).p(px(16.)).children(rows)
}

/// Web cell: `flex flex-col items-center gap-2 py-2`; glyph box `h-6 flex items-center text-hz-fg-muted`; label
/// `font-hz-mono text-hz-xs text-hz-fg-subtle truncate`.
fn cell(glyph: impl IntoElement, label: &'static str, window: &mut Window, cx: &App) -> Div {
    let theme = cx.theme();
    let xs = theme.text.xs;
    let mono = theme.font.mono.clone();
    let (muted, subtle) = (theme.color.fg_muted, theme.color.fg_subtle);
    let label = exact_line_with(SharedString::from(label), xs.size, Some(mono), None, window);
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(8.))
        .py(px(8.))
        .min_w_0()
        .child(div().h(px(24.)).flex().items_center().text_color(muted).child(glyph))
        .child(
            div()
                .max_w_full()
                .overflow_hidden()
                .text_size(px(xs.size))
                .line_height(px(xs.line_height))
                .text_color(subtle)
                .child(label),
        )
}

fn icon_grid(names: &[IconName], window: &mut Window, cx: &App) -> Div {
    let cells = names.iter().map(|&name| cell(Icon::new(name).size(px(18.)), name.name(), window, cx)).collect();
    grid(96., cells)
}

const COMMON: [IconName; 24] = [
    IconName::Search,
    IconName::Plus,
    IconName::Close,
    IconName::Check,
    IconName::Settings,
    IconName::Filter,
    IconName::Copy,
    IconName::Trash,
    IconName::Edit,
    IconName::Save,
    IconName::Download,
    IconName::Upload,
    IconName::Refresh,
    IconName::MoreHorizontal,
    IconName::ExternalLink,
    IconName::Link,
    IconName::Eye,
    IconName::Lock,
    IconName::Pin,
    IconName::Bell,
    IconName::User,
    IconName::Home,
    IconName::Calendar,
    IconName::Clock,
];

const DEV: [IconName; 24] = [
    IconName::Play,
    IconName::Pause,
    IconName::Stop,
    IconName::Debug,
    IconName::Rerun,
    IconName::Breakpoint,
    IconName::Terminal,
    IconName::Build,
    IconName::Rocket,
    IconName::Test,
    IconName::Coverage,
    IconName::Profiler,
    IconName::FileCode,
    IconName::Folder,
    IconName::Package,
    IconName::GitBranch,
    IconName::GitCommit,
    IconName::GitMerge,
    IconName::GitPullRequest,
    IconName::Diff,
    IconName::History,
    IconName::Database,
    IconName::Server,
    IconName::Api,
];

const AI: [IconName; 12] = [
    IconName::Sparkles,
    IconName::Sparkle,
    IconName::Bot,
    IconName::Agent,
    IconName::Brain,
    IconName::Wand,
    IconName::Chat,
    IconName::Send,
    IconName::Thinking,
    IconName::Context,
    IconName::Token,
    IconName::Tool,
];

const STATUS: [IconName; 12] = [
    IconName::Info,
    IconName::Warning,
    IconName::Error,
    IconName::Success,
    IconName::Help,
    IconName::Loader,
    IconName::Ban,
    IconName::ShieldCheck,
    IconName::Synced,
    IconName::Offline,
    IconName::Flag,
    IconName::Star,
];

pub const ICONS_COMMON: Story = Story {
    component: "Icons",
    story: "Common",
    width: 628.,
    height: 292.,
    build: |_, _| element_fn(|window, cx| icon_grid(&COMMON, window, cx)),
};

pub const ICONS_DEVELOPMENT: Story = Story {
    component: "Icons",
    story: "Development",
    width: 628.,
    height: 292.,
    build: |_, _| element_fn(|window, cx| icon_grid(&DEV, window, cx)),
};

pub const ICONS_AI_AND_AGENTS: Story = Story {
    component: "Icons",
    story: "AiAndAgents",
    width: 628.,
    height: 160.,
    build: |_, _| element_fn(|window, cx| icon_grid(&AI, window, cx)),
};

pub const ICONS_STATUS: Story = Story {
    component: "Icons",
    story: "Status",
    width: 628.,
    height: 160.,
    build: |_, _| element_fn(|window, cx| icon_grid(&STATUS, window, cx)),
};

pub const ICONS_DARK_THEME: Story = Story {
    component: "Icons",
    story: "DarkTheme",
    width: 628.,
    height: 226.,
    build: |_, _| {
        element_fn(|window, cx| {
            let names: Vec<IconName> = [&COMMON[..6], &DEV[..6], &AI[..6]].concat();
            icon_grid(&names, window, cx).bg(cx.theme().color.canvas)
        })
    },
};

fn file_grid(kinds: &[FileKind], window: &mut Window, cx: &App) -> Div {
    let cells = kinds.iter().map(|&kind| cell(FileIcon::new(kind).size(18.), kind.name(), window, cx)).collect();
    grid(88., cells)
}

const FOLDERS: [FileKind; 6] = [
    FileKind::Folder,
    FileKind::FolderOpen,
    FileKind::Module,
    FileKind::SourceFolder,
    FileKind::TestFolder,
    FileKind::Resources,
];

const LANGS: [FileKind; 12] = [
    FileKind::Kotlin,
    FileKind::Java,
    FileKind::Go,
    FileKind::Rust,
    FileKind::Python,
    FileKind::Swift,
    FileKind::Ts,
    FileKind::Tsx,
    FileKind::Js,
    FileKind::Jsx,
    FileKind::Html,
    FileKind::Css,
];

const DATA: [FileKind; 14] = [
    FileKind::Json,
    FileKind::Yaml,
    FileKind::Toml,
    FileKind::Xml,
    FileKind::Sql,
    FileKind::Md,
    FileKind::Shell,
    FileKind::Docker,
    FileKind::Git,
    FileKind::Lock,
    FileKind::Image,
    FileKind::Env,
    FileKind::Config,
    FileKind::File,
];

pub const FILE_ICON_FOLDERS: Story = Story {
    component: "FileIcon",
    story: "Folders",
    width: 580.,
    height: 94.,
    build: |_, _| element_fn(|window, cx| file_grid(&FOLDERS, window, cx)),
};

pub const FILE_ICON_LANGUAGES: Story = Story {
    component: "FileIcon",
    story: "Languages",
    width: 580.,
    height: 160.,
    build: |_, _| element_fn(|window, cx| file_grid(&LANGS, window, cx)),
};

pub const FILE_ICON_DATA_AND_CONFIG: Story = Story {
    component: "FileIcon",
    story: "DataAndConfig",
    width: 580.,
    height: 226.,
    build: |_, _| element_fn(|window, cx| file_grid(&DATA, window, cx)),
};

/// Web: `padding: 16; width: 280`; rows `flex items-center gap-2 py-0.5 text-hz-sm text-hz-fg`, indented 16px a
/// level, icons 16px.
pub const FILE_ICON_IN_FILE_LIST: Story = Story {
    component: "FileIcon",
    story: "InFileList",
    width: 280.,
    height: 152.,
    build: |_, _| {
        element_fn(|_, cx| {
            const ROWS: [(FileKind, &str, u8); 6] = [
                (FileKind::FolderOpen, "billing", 0),
                (FileKind::Kotlin, "InvoiceService.kt", 1),
                (FileKind::Kotlin, "RateTable.kt", 1),
                (FileKind::TestFolder, "test", 0),
                (FileKind::Yaml, "service.yaml", 0),
                (FileKind::Md, "README.md", 0),
            ];
            let theme = cx.theme();
            let sm = theme.text.sm;
            div()
                .w(px(280.))
                .p(px(16.))
                .flex()
                .flex_col()
                .text_size(px(sm.size))
                .line_height(px(sm.line_height))
                .text_color(theme.color.fg)
                .children(ROWS.map(|(kind, name, depth)| {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .py(px(2.))
                        .pl(px(depth as f32 * 16.))
                        .child(FileIcon::new(kind).size(16.))
                        .child(name)
                }))
        })
    },
};

pub const FILE_ICON_DARK_THEME: Story = Story {
    component: "FileIcon",
    story: "DarkTheme",
    width: 580.,
    height: 160.,
    build: |_, _| {
        element_fn(|window, cx| {
            let kinds: Vec<FileKind> = [
                &FOLDERS[..3],
                &[
                    FileKind::Kotlin,
                    FileKind::Ts,
                    FileKind::Go,
                    FileKind::Json,
                    FileKind::Yaml,
                    FileKind::Md,
                    FileKind::Docker,
                    FileKind::Git,
                    FileKind::Image,
                ],
            ]
            .concat();
            file_grid(&kinds, window, cx).bg(cx.theme().color.canvas)
        })
    },
};
