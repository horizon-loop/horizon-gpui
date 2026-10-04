//! HorizonUI navigation: Accordion, ActionBar, Breadcrumbs, Collapsible, Pagination, Sidebar, Stepper, Tabs.

mod accordion;
mod action_bar;
mod breadcrumbs;
mod collapsible;
mod disclosure;
mod motion;
mod pagination;
mod sidebar;
mod stepper;
mod tabs;
mod text;

pub use accordion::{Accordion, AccordionItem, AccordionType, AccordionVariant, toggle_value};
pub use action_bar::{ActionBar, ActionBarAction};
pub use breadcrumbs::{BreadcrumbItem, Breadcrumbs, BreadcrumbsSize, hidden_range};
pub use collapsible::{Collapsible, CollapsibleVariant};
pub use pagination::{PageEntry, Pagination, page_entries};
pub use sidebar::{SIDEBAR_RAIL_WIDTH, SIDEBAR_WIDTH, Sidebar, SidebarItem, SidebarSection};
pub use stepper::{Stepper, StepperStep};
pub use tabs::{TabItem, TabPanel, Tabs, TabsSize, TabsVariant, next_enabled};

/// The public items of this crate; re-exported by `horizon::prelude`.
pub mod prelude {
    pub use crate::{
        Accordion, AccordionItem, AccordionType, AccordionVariant, ActionBar, ActionBarAction, BreadcrumbItem,
        Breadcrumbs, BreadcrumbsSize, Collapsible, CollapsibleVariant, Pagination, Sidebar, SidebarItem, SidebarSection, Stepper, StepperStep, TabItem,
        TabPanel, Tabs, TabsSize, TabsVariant,
    };
}
