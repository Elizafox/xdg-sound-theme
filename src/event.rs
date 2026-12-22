//! Standard event names and their contexts from the Sound Naming Specification.
//! Applications can also pass custom names directly to [`crate::Resolver::lookup`].

use std::{fmt, str::FromStr};

/// The five contexts in the Sound Naming Specification.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[non_exhaustive]
pub enum Context {
    /// Important conditions that require attention.
    Alert,
    /// Changes in system or application state.
    Notification,
    /// Feedback on user actions.
    Action,
    /// Direct feedback on input events.
    InputFeedback,
    /// Events in games.
    Game,
}

impl Context {
    /// Suggested directory name for theme authors. Does not constrain lookup.
    #[must_use]
    pub const fn directory(self) -> &'static str {
        match self {
            Self::Alert => "alert",
            Self::Notification => "notification",
            Self::Action | Self::InputFeedback => "action",
            Self::Game => "game",
        }
    }
}

/// The supplied name isn't in the standard event catalog.
///
/// Application-specific names can still be passed to [`crate::Resolver::lookup`].
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[error("unknown standard sound event")]
pub struct UnknownEvent;

macro_rules! events {
    ($($context:ident { $($variant:ident => $name:literal,)+ })+) => {
        /// A standard XDG event. Use strings for additional event names.
        #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
        #[non_exhaustive]
        pub enum Event {
            $($(
                #[doc = concat!("`", $name, "`")]
                $variant,
            )+)+
        }

        impl Event {
            /// All standard events in specification order.
            pub const ALL: &'static [Self] = &[$($(Self::$variant,)+)+];

            /// The exact name in the Sound Naming Specification.
            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self {
                    $($(Self::$variant => $name,)+)+
                }
            }

            /// The context assigned by the naming specification.
            #[must_use]
            pub const fn context(self) -> Context {
                match self {
                    $($(Self::$variant)|+ => Context::$context,)+
                }
            }
        }

        impl FromStr for Event {
            type Err = UnknownEvent;

            fn from_str(name: &str) -> Result<Self, Self::Err> {
                match name {
                    $($($name => Ok(Self::$variant),)+)+
                    _ => Err(UnknownEvent),
                }
            }
        }
    };
}

events! {
    Alert {
        NetworkConnectivityLost => "network-connectivity-lost",
        NetworkConnectivityError => "network-connectivity-error",
        DialogError => "dialog-error",
        BatteryLow => "battery-low",
        SuspendError => "suspend-error",
        SoftwareUpdateUrgent => "software-update-urgent",
        PowerUnplugBatteryLow => "power-unplug-battery-low",
    }
    Notification {
        MessageNewInstant => "message-new-instant",
        MessageNewEmail => "message-new-email",
        CompleteMediaBurn => "complete-media-burn",
        CompleteMediaRip => "complete-media-rip",
        CompleteDownload => "complete-download",
        CompleteCopy => "complete-copy",
        CompleteScan => "complete-scan",
        PhoneIncomingCall => "phone-incoming-call",
        PhoneOutgoingBusy => "phone-outgoing-busy",
        PhoneHangup => "phone-hangup",
        PhoneFailure => "phone-failure",
        NetworkConnectivityEstablished => "network-connectivity-established",
        SystemBootup => "system-bootup",
        SystemReady => "system-ready",
        SystemShutdown => "system-shutdown",
        SearchResults => "search-results",
        SearchResultsEmpty => "search-results-empty",
        DesktopLogin => "desktop-login",
        DesktopLogout => "desktop-logout",
        DesktopScreenLock => "desktop-screen-lock",
        ServiceLogin => "service-login",
        ServiceLogout => "service-logout",
        BatteryCaution => "battery-caution",
        BatteryFull => "battery-full",
        DialogWarning => "dialog-warning",
        DialogInformation => "dialog-information",
        DialogQuestion => "dialog-question",
        SoftwareUpdateAvailable => "software-update-available",
        DeviceAdded => "device-added",
        DeviceRemoved => "device-removed",
        WindowNew => "window-new",
        PowerPlug => "power-plug",
        PowerUnplug => "power-unplug",
        SuspendStart => "suspend-start",
        SuspendResume => "suspend-resume",
        LidOpen => "lid-open",
        LidClose => "lid-close",
        AlarmClockElapsed => "alarm-clock-elapsed",
        WindowAttentionActive => "window-attention-active",
        WindowAttentionInactive => "window-attention-inactive",
    }
    Action {
        PhoneOutgoingCalling => "phone-outgoing-calling",
        MessageSentInstant => "message-sent-instant",
        MessageSentEmail => "message-sent-email",
        BellTerminal => "bell-terminal",
        BellWindowSystem => "bell-window-system",
        TrashEmpty => "trash-empty",
        ItemDeleted => "item-deleted",
        FileTrash => "file-trash",
        CameraShutter => "camera-shutter",
        CameraFocus => "camera-focus",
        ScreenCapture => "screen-capture",
        CountDown => "count-down",
        CompletionSuccess => "completion-sucess",
        CompletionFail => "completion-fail",
        CompletionPartial => "completion-partial",
        CompletionRotation => "completion-rotation",
        AudioVolumeChange => "audio-volume-change",
        AudioChannelLeft => "audio-channel-left",
        AudioChannelRight => "audio-channel-right",
        AudioChannelFrontLeft => "audio-channel-front-left",
        AudioChannelFrontRight => "audio-channel-front-right",
        AudioChannelFrontCenter => "audio-channel-front-center",
        AudioChannelRearLeft => "audio-channel-rear-left",
        AudioChannelRearRight => "audio-channel-rear-right",
        AudioChannelRearCenter => "audio-channel-rear-center",
        AudioChannelLfe => "audio-channel-lfe",
        AudioChannelSideLeft => "audio-channel-side-left",
        AudioChannelSideRight => "audio-channel-side-right",
        AudioTestSignal => "audio-test-signal",
    }
    InputFeedback {
        WindowClose => "window-close",
        WindowSlideIn => "window-slide-in",
        WindowSlideOut => "window-slide-out",
        WindowMinimized => "window-minimized",
        WindowUnminimized => "window-unminimized",
        WindowMaximized => "window-maximized",
        WindowUnmaximized => "window-unmaximized",
        WindowInactiveClick => "window-inactive-click",
        WindowMoveStart => "window-move-start",
        WindowMoveEnd => "window-move-end",
        WindowResizeStart => "window-resize-start",
        WindowResizeEnd => "window-resize-end",
        DesktopSwitchLeft => "desktop-switch-left",
        DesktopSwitchRight => "desktop-switch-right",
        WindowSwitch => "window-switch",
        NotebookTabChanged => "notebook-tab-changed",
        ScrollUp => "scroll-up",
        ScrollDown => "scroll-down",
        ScrollLeft => "scroll-left",
        ScrollRight => "scroll-right",
        ScrollUpEnd => "scroll-up-end",
        ScrollDownEnd => "scroll-down-end",
        ScrollLeftEnd => "scroll-left-end",
        ScrollRightEnd => "scroll-right-end",
        DialogOk => "dialog-ok",
        DialogCancel => "dialog-cancel",
        DragStart => "drag-start",
        DragAccept => "drag-accept",
        DragFail => "drag-fail",
        LinkPressed => "link-pressed",
        LinkReleased => "link-released",
        ButtonPressed => "button-pressed",
        ButtonReleased => "button-released",
        MenuClick => "menu-click",
        ButtonToggleOn => "button-toggle-on",
        ButtonToggleOff => "button-toggle-off",
        ExpanderToggleOn => "expander-toggle-on",
        ExpanderToggleOff => "expander-toggle-off",
        MenuPopup => "menu-popup",
        MenuPopdown => "menu-popdown",
        MenuReplace => "menu-replace",
        TooltipPopup => "tooltip-popup",
        TooltipPopdown => "tooltip-popdown",
        ItemSelected => "item-selected",
    }
    Game {
        GameOverWinner => "game-over-winner",
        GameOverLoser => "game-over-loser",
        GameCardShuffle => "game-card-shuffle",
        GameHumanMove => "game-human-move",
        GameComputerMove => "game-computer-move",
    }
}

impl fmt::Display for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl AsRef<str> for Event {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

/// Checks the character rules for both standard and custom event names.
#[must_use]
pub fn is_valid_sound_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_names_are_unique_and_round_trip() {
        assert_eq!(Event::ALL.len(), 125);
        for event in Event::ALL {
            assert!(is_valid_sound_name(event.as_str()));
            assert_eq!(event.to_string().parse(), Ok(*event));
        }
        assert_eq!(Event::CompletionSuccess.as_str(), "completion-sucess");
        assert_eq!(Event::ButtonPressed.context(), Context::InputFeedback);
        assert_eq!(Event::BellTerminal.context(), Context::Action);
        assert_eq!("x-custom".parse::<Event>(), Err(UnknownEvent));
    }

    #[test]
    fn custom_names_obey_the_same_character_rules() {
        assert!(is_valid_sound_name("x-my_app.v2"));
        for name in ["", "Foo", "a b", "a:b", "a/b", "a\\b", "café", "a\0"] {
            assert!(!is_valid_sound_name(name));
        }
    }
}
