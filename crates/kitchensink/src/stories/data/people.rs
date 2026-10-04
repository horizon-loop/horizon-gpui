//! Web preview stories `Avatar/*` and `AvatarStack/*` (`.design-sync/previews/Avatar.tsx`, `AvatarStack.tsx`).

use super::row;
use crate::registry::{Story, element_fn};
use gpui::{ParentElement, Styled};
use horizon_core::prelude::*;
use horizon_data::prelude::*;

const PEOPLE: [&str; 6] = ["Ada Lovelace", "Grace Hopper", "Alan Turing", "Edsger Dijkstra", "Barbara Liskov", "Donald Knuth"];

pub const AVATAR_SIZES: Story = Story {
    component: "Avatar",
    story: "Sizes",
    width: 212.,
    height: 72.,
    build: |_, _| {
        element_fn(|_, _| {
            row(12.).children(AvatarSize::ALL.into_iter().zip(PEOPLE).map(|(size, name)| {
                Avatar::new(name).size(size).presence(Presence::Online)
            }))
        })
    },
};

pub const AVATAR_INITIALS: Story = Story {
    component: "Avatar",
    story: "Initials",
    width: 284.,
    height: 64.,
    build: |_, _| element_fn(|_, _| row(12.).children(PEOPLE.map(|name| Avatar::new(name).size(AvatarSize::S32)))),
};

pub const AVATAR_PRESENCE: Story = Story {
    component: "Avatar",
    story: "Presence",
    width: 196.,
    height: 64.,
    build: |_, _| {
        element_fn(|_, _| {
            let avatar = |name: &'static str, presence| Avatar::new(name).size(AvatarSize::S32).presence(presence);
            row(12.)
                .child(avatar("Ada Lovelace", Presence::Online))
                .child(avatar("Alan Turing", Presence::Busy))
                .child(avatar("Grace Hopper", Presence::Away))
                .child(avatar("Donald Knuth", Presence::Offline))
        })
    },
};

pub const AVATAR_AGENT: Story = Story {
    component: "Avatar",
    story: "Agent",
    width: 152.,
    height: 72.,
    build: |_, _| {
        element_fn(|_, _| {
            let bot = |size| Avatar::new("Apollo").bot(true).size(size);
            row(12.)
                .child(bot(AvatarSize::S24))
                .child(bot(AvatarSize::S32).presence(Presence::Online))
                .child(bot(AvatarSize::S40).presence(Presence::Busy))
        })
    },
};

pub const AVATAR_DARK_THEME: Story = Story {
    component: "Avatar",
    story: "DarkTheme",
    width: 284.,
    height: 64.,
    build: |_, _| {
        element_fn(|_, cx| {
            row(12.)
                .bg(cx.theme().color.canvas)
                .children(PEOPLE[..4].iter().map(|name| Avatar::new(*name).size(AvatarSize::S32)))
                .child(Avatar::new("Alan Turing").size(AvatarSize::S32).presence(Presence::Busy))
                .child(Avatar::new("Apollo").bot(true).size(AvatarSize::S32).presence(Presence::Online))
        })
    },
};

fn stack(count: usize) -> AvatarStack {
    AvatarStack::new(PEOPLE[..count].iter().copied())
}

pub const STACK_DEFAULT: Story = Story {
    component: "AvatarStack",
    story: "Default",
    width: 116.,
    height: 64.,
    build: |_, _| element_fn(|_, _| row(24.).child(stack(3).size(AvatarSize::S32))),
};

pub const STACK_OVERFLOW: Story = Story {
    component: "AvatarStack",
    story: "Overflow",
    width: 252.,
    height: 64.,
    build: |_, _| {
        element_fn(|_, _| {
            row(24.).child(stack(6).max(4).size(AvatarSize::S32)).child(stack(6).max(2).size(AvatarSize::S24))
        })
    },
};

pub const STACK_SIZES: Story = Story {
    component: "AvatarStack",
    story: "Sizes",
    width: 404.,
    height: 72.,
    build: |_, _| {
        element_fn(|_, _| {
            row(24.).children(
                [AvatarSize::S20, AvatarSize::S24, AvatarSize::S32, AvatarSize::S40].map(|size| stack(3).size(size)),
            )
        })
    },
};

pub const STACK_DARK_THEME: Story = Story {
    component: "AvatarStack",
    story: "DarkTheme",
    width: 234.,
    height: 64.,
    build: |_, _| {
        element_fn(|_, cx| {
            row(24.)
                .bg(cx.theme().color.canvas)
                .child(stack(6).max(4).size(AvatarSize::S32))
                .child(stack(2).size(AvatarSize::S24))
        })
    },
};
