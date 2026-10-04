//! HorizonUI data: Avatar, AvatarStack, Counter, DeltaPill, StatusDot, StatusPill, ResourceChip, Stat, Sparkline.

mod avatar;
mod counter;
mod delta_pill;
mod paint;
mod resource_chip;
mod sparkline;
mod stat;
mod status_dot;
mod status_pill;
mod text;

pub use avatar::{Avatar, AvatarSize, AvatarStack, Person, Presence};
pub use counter::Counter;
pub use paint::{cat_for_name, initials};
pub use delta_pill::DeltaPill;
pub use resource_chip::ResourceChip;
pub use sparkline::Sparkline;
pub use stat::Stat;
pub use status_dot::{DotStatus, StatusDot};
pub use status_pill::{PillStatus, StatusPill};

/// The public items of this crate; re-exported by `horizon::prelude`.
pub mod prelude {
    pub use crate::{
        Avatar, AvatarSize, AvatarStack, Counter, DeltaPill, DotStatus, Person, PillStatus, Presence, ResourceChip,
        Sparkline, Stat, StatusDot, StatusPill,
    };
}
