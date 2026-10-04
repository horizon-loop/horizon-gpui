//! `Icon`: a monochrome lucide glyph tinted with one colour (port of GPUIX `foundations/Icon.tsx`).
//!
//! [`IconName`] is the web icon set (`horizon-ui/src/icons/index.ts`, 170 names) under the web names. The SVGs in
//! `lucide/` are rendered from the web's own lucide-react (1.49.0, ISC, `lucide/LICENSE`) at HorizonUI's stroke 1.6
//! (web `icons/Icon.tsx` draws every icon at `strokeWidth={1.6}`), so every glyph is the web's. They are compiled into
//! the binary and served by [`crate::Assets`], which the app registers with `with_assets`; GPUI rasterizes each
//! (path, size) once into its sprite atlas.
//!
//! An icon has no listeners, so it takes no hitbox and never eats its parent's click.

use gpui::{App, Hsla, IntoElement, Pixels, RenderOnce, Styled, Svg, Window, px, svg};

macro_rules! icons {
    ($($name:ident = $file:literal),* $(,)?) => {
        /// HorizonUI icon names (the web `Icons.*` names) and the lucide glyph each one draws.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum IconName { $($name,)* }

        impl IconName {
            pub const ALL: &'static [IconName] = &[$(IconName::$name,)*];

            /// The web name (`Icons.<name>`).
            pub fn name(self) -> &'static str {
                match self { $(IconName::$name => stringify!($name),)* }
            }

            /// Asset path served by [`crate::Assets`].
            pub fn path(self) -> &'static str {
                match self { $(IconName::$name => concat!("icons/", $file, ".svg"),)* }
            }

            /// The SVG source.
            pub fn svg(self) -> &'static [u8] {
                match self { $(IconName::$name => include_bytes!(concat!("lucide/", $file, ".svg")),)* }
            }
        }
    };
}

icons! {
    ChevronRight = "chevron-right",
    ChevronDown = "chevron-down",
    ChevronUp = "chevron-up",
    ChevronLeft = "chevron-left",
    ChevronsUpDown = "chevrons-up-down",
    ArrowRight = "arrow-right",
    ArrowLeft = "arrow-left",
    ArrowUp = "arrow-up",
    ArrowDown = "arrow-down",
    ArrowUpRight = "arrow-up-right",
    Menu = "menu",
    PanelLeft = "panel-left",
    PanelRight = "panel-right",
    PanelBottom = "panel-bottom",
    Layout = "layout-dashboard",
    Grid = "layout-grid",
    List = "list",
    Tree = "list-tree",
    FolderTree = "folder-tree",
    Plus = "plus",
    Minus = "minus",
    Close = "x",
    Check = "check",
    Search = "search",
    Filter = "list-filter",
    SortAsc = "arrow-up-narrow-wide",
    SortDesc = "arrow-down-wide-narrow",
    Refresh = "rotate-cw",
    Undo = "undo-2",
    Redo = "redo-2",
    Copy = "copy",
    CopyPlus = "copy-plus",
    Clipboard = "clipboard",
    Cut = "scissors",
    Trash = "trash",
    Edit = "pencil",
    PenLine = "pen-line",
    Save = "save",
    Download = "download",
    Upload = "upload",
    Share = "share",
    Link = "link",
    ExternalLink = "external-link",
    MoreHorizontal = "ellipsis",
    MoreVertical = "ellipsis-vertical",
    Settings = "settings",
    Sliders = "sliders-horizontal",
    Pin = "pin",
    PinOff = "pin-off",
    Eye = "eye",
    EyeOff = "eye-off",
    Lock = "lock",
    Unlock = "lock-open",
    Maximize = "maximize-2",
    Minimize = "minimize-2",
    Expand = "chevrons-up-down",
    Collapse = "chevrons-down-up",
    Locate = "locate-fixed",
    Drag = "grip-vertical",
    Scan = "scan",
    ZoomIn = "zoom-in",
    ZoomOut = "zoom-out",
    Pointer = "mouse-pointer-2",
    Type = "type",
    StickyNote = "sticky-note",
    Image = "image",
    Play = "play",
    Pause = "pause",
    Stop = "square",
    Debug = "bug",
    Rerun = "rotate-ccw",
    StepOver = "redo-dot",
    StepInto = "arrow-down-to-dot",
    StepOut = "arrow-up-from-dot",
    Breakpoint = "circle-dot",
    Terminal = "square-terminal",
    Build = "hammer",
    Rocket = "rocket",
    Test = "flask-conical",
    Coverage = "shield-check",
    Profiler = "activity",
    File = "file",
    FileText = "file-text",
    FileCode = "file-code-corner",
    Folder = "folder",
    FolderOpen = "folder-open",
    Package = "package",
    GitBranch = "git-branch",
    GitCommit = "git-commit-horizontal",
    GitMerge = "git-merge",
    GitPullRequest = "git-pull-request",
    Diff = "diff",
    History = "rotate-ccw-clock",
    Database = "database",
    Table = "table-2",
    Server = "server",
    Cloud = "cloud",
    Globe = "globe",
    Api = "webhook",
    Key = "key-round",
    Info = "info",
    Warning = "triangle-alert",
    Error = "circle-alert",
    Success = "circle-check",
    Help = "circle-question-mark",
    Bell = "bell",
    BellOff = "bell-off",
    Circle = "circle",
    Clock = "clock",
    Loader = "loader-circle",
    Ban = "ban",
    Shield = "shield",
    ShieldCheck = "shield-check",
    Flag = "flag",
    Star = "star",
    Bookmark = "bookmark",
    Tag = "tag",
    Inbox = "inbox",
    Synced = "refresh-cw",
    Offline = "cloud-off",
    User = "user",
    Users = "users",
    Bot = "bot",
    Chat = "message-square",
    Send = "send",
    Mic = "mic",
    Paperclip = "paperclip",
    At = "at-sign",
    Hash = "hash",
    Slash = "square-slash",
    Command = "command",
    Keyboard = "keyboard",
    Mail = "mail",
    Sparkle = "sparkle",
    Sparkles = "sparkles",
    Wand = "wand-sparkles",
    Brain = "brain",
    Lightbulb = "lightbulb",
    Zap = "zap",
    Agent = "bot-message-square",
    Tool = "wrench",
    ThumbsUp = "thumbs-up",
    ThumbsDown = "thumbs-down",
    Plug = "plug",
    Cpu = "cpu",
    Token = "coins",
    Context = "layers",
    Thinking = "brain-circuit",
    Sun = "sun",
    Moon = "moon",
    Monitor = "monitor",
    Palette = "palette",
    Chart = "chart-line",
    BarChart = "chart-column",
    PieChart = "chart-pie",
    Layers = "layers",
    Box = "box",
    Puzzle = "puzzle",
    Target = "target",
    Compass = "compass",
    Calendar = "calendar",
    Home = "house",
    LogOut = "log-out",
    WindowMinimize = "minus",
    WindowMaximize = "square",
    WindowClose = "x",
    Group = "group",
    Ungroup = "ungroup",
    TextCursor = "text-cursor-input",
    ListChecks = "list-checks",
    // Not in the web set: priority glyphs of the kitchensink board bench.
    SignalHigh = "signal-high",
    SignalLow = "signal-low",
    SignalMedium = "signal-medium",
}

#[derive(IntoElement)]
pub struct Icon {
    name: IconName,
    size: Pixels,
    color: Option<Hsla>,
}

impl Icon {
    /// 16px, tinted with the inherited text colour.
    pub fn new(name: IconName) -> Self {
        Icon { name, size: px(16.), color: None }
    }

    pub fn size(mut self, size: impl Into<Pixels>) -> Self {
        self.size = size.into();
        self
    }

    /// Default: the inherited text colour (CSS `currentColor`), which is `fg` at the window root.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

/// The bare svg element for `name`: callers that need hover or group styles on the glyph itself (the Tag's remove
/// button) start from this.
pub fn icon_svg(name: IconName, size: Pixels) -> Svg {
    svg().path(name.path()).size(size).flex_none()
}

impl RenderOnce for Icon {
    fn render(self, window: &mut Window, _cx: &mut App) -> impl IntoElement {
        // A RenderOnce renders during its parent's layout, inside the parent's text style, so the cascaded text
        // colour is the parent's foreground. GPUI's svg paints with its own `text_color` only (gpui `svg.rs`), so
        // the inherited colour is resolved here.
        let color = self.color.unwrap_or_else(|| window.text_style().color);
        icon_svg(self.name, self.size).text_color(color)
    }
}
