//! Icon names: HorizonUI names (`GitBranch`, `Check`) map to themselves; the Basic Catalog's Material-style names
//! (`accountCircle`, `arrowBack`) map to the closest HorizonUI glyph.

use horizon_core::prelude::IconName;

/// The HorizonUI icon for an A2UI icon name, if any.
pub fn icon_for(name: &str) -> Option<IconName> {
    if let Some(icon) = IconName::ALL.iter().find(|icon| icon.name() == name) {
        return Some(*icon);
    }
    let icon = match name {
        "accountCircle" | "person" => IconName::User,
        "add" => IconName::Plus,
        "arrowBack" => IconName::ArrowLeft,
        "arrowForward" => IconName::ArrowRight,
        "attachFile" => IconName::Paperclip,
        "calendarToday" | "event" => IconName::Calendar,
        "call" | "phone" => IconName::Bell,
        "camera" | "photo" => IconName::Image,
        "check" => IconName::Check,
        "close" => IconName::Close,
        "delete" => IconName::Trash,
        "download" => IconName::Download,
        "edit" => IconName::Edit,
        "error" => IconName::Error,
        "fastForward" | "skipNext" => IconName::StepOver,
        "favorite" | "star" | "starHalf" => IconName::Star,
        "favoriteOff" | "starOff" => IconName::Bookmark,
        "folder" => IconName::Folder,
        "help" => IconName::Help,
        "home" => IconName::Home,
        "info" => IconName::Info,
        "locationOn" => IconName::Locate,
        "lock" => IconName::Lock,
        "lockOpen" => IconName::Unlock,
        "mail" => IconName::Mail,
        "menu" => IconName::Menu,
        "moreVert" => IconName::MoreVertical,
        "moreHoriz" => IconName::MoreHorizontal,
        "notifications" => IconName::Bell,
        "notificationsOff" => IconName::BellOff,
        "pause" => IconName::Pause,
        "payment" | "shoppingCart" => IconName::Tag,
        "play" => IconName::Play,
        "print" => IconName::FileText,
        "refresh" => IconName::Refresh,
        "rewind" | "skipPrevious" => IconName::Undo,
        "search" => IconName::Search,
        "send" => IconName::Send,
        "settings" => IconName::Settings,
        "share" => IconName::Share,
        "stop" => IconName::Stop,
        "upload" => IconName::Upload,
        "visibility" => IconName::Eye,
        "visibilityOff" => IconName::EyeOff,
        "volumeDown" | "volumeMute" | "volumeOff" | "volumeUp" => IconName::Mic,
        "warning" => IconName::Warning,
        _ => return None,
    };
    Some(icon)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_basic_and_horizon_names() {
        assert_eq!(icon_for("GitBranch"), Some(IconName::GitBranch));
        assert_eq!(icon_for("mail"), Some(IconName::Mail));
        assert_eq!(icon_for("nope"), None);
        let basic = crate::catalog::Catalog::basic();
        let names =
            basic.document.pointer("/components/Icon/properties/name/oneOf/0/enum").unwrap().as_array().unwrap();
        for name in names {
            assert!(icon_for(name.as_str().unwrap()).is_some(), "{name} has no icon");
        }
    }
}
