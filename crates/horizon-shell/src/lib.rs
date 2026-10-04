//! HorizonUI shell: the IDE frame. AppFrame, DockBar, DockPanel, EditorTabs, PathBar, ProblemsList, RunControl,
//! SettingsLayout, StatusBar, StatusBarItem, TitleBar (web `components/shell/`). The editor surfaces (CodeEditor,
//! Minimap, Terminal) live in `horizon-editor`.

mod app_frame;
mod dock_bar;
mod dock_panel;
mod editor_tabs;
mod path_bar;
mod problems_list;
mod run_control;
mod settings_layout;
mod status_bar;
mod title_bar;
mod util;

pub use app_frame::{AppFrame, BottomTool, FramePane, FrameSlot, PanelSlot};
pub use dock_bar::{DockBar, DockSide, StripeItem};
pub use dock_panel::{DockPanel, DockPanelTab};
pub use editor_tabs::{EditorTab, EditorTabs, EditorTabsEvent};
pub use path_bar::{PathBar, PathSegment};
pub use problems_list::{Problem, ProblemsList, ProblemsListEvent, Severity, summarize};
pub use run_control::{RunControl, RunStatus};
pub use settings_layout::{SettingsLayout, SettingsNode, default_settings_tree};
pub use status_bar::{StatusBar, StatusBarItem, StatusProgress};
pub use title_bar::{Platform, TitleBar};

/// The public items of this crate; re-exported by `horizon::prelude`.
pub mod prelude {
    pub use crate::{
        AppFrame, BottomTool, DockBar, DockPanel, DockPanelTab, DockSide, EditorTab, EditorTabs, EditorTabsEvent,
        FramePane, FrameSlot, PanelSlot, PathBar, PathSegment, Platform, Problem, ProblemsList, ProblemsListEvent,
        RunControl, RunStatus, SettingsLayout, SettingsNode, Severity, StatusBar, StatusBarItem, StatusProgress,
        StripeItem, TitleBar,
    };
}
