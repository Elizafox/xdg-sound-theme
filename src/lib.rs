//! Look up and play desktop event sounds using XDG sound themes.
//!
//! Start with [`Resolver::from_desktop`] to use the user's theme and respect
//! their preference for event sounds. To choose a different theme, use
//! [`Resolver::new`] with a theme name or [`Resolver::default`] for `freedesktop`.
//!
//! Pass a standard [`Event`] or a custom name to [`Resolver::lookup`] to find
//! the sound file. For example, you can look up the terminal bell and read
//! its display name in the same locale.
//!
//! ```
//! use xdg_sound_theme::{Event, Lookup, Resolver, SoundData};
//!
//! let resolver = Resolver::new("ocean").with_locale("fr_CA");
//! if let Lookup::Found(path) = resolver.lookup(Event::BellTerminal)? {
//!     println!("{}", path.display());
//!     if let Some(label) = SoundData::for_sound(&path)?.and_then(|d| d.display_name) {
//!         println!("{}", label.get("fr_CA"));
//!     }
//! }
//! # Ok::<(), xdg_sound_theme::Error>(())
//! ```
//!
//! If the user has silenced the event, lookup returns [`Lookup::Disabled`].
//! [`Lookup::NotFound`] means no matching sound was installed.
//!
//! To play an event directly, pass the resolver and event to `Player::play`.
//! The `playback` feature is enabled by default. Turn off default features
//! if you only need lookup and metadata.
//!
//! See the [Sound Theme](https://specifications.freedesktop.org/sound-theme/latest/)
//! and [Sound Naming](https://specifications.freedesktop.org/sound-naming/latest/)
//! specifications.

mod event;
mod metadata;
#[cfg(feature = "playback")]
mod playback;
mod resolver;

pub use event::{Context, Event, UnknownEvent, is_valid_sound_name};
pub use metadata::{Directory, LocalizedString, ParseError, SoundData, Theme};
#[cfg(feature = "playback")]
pub use playback::{Playback, Player};
pub use resolver::{Lookup, Resolver};

use std::{io, path::PathBuf};

/// Errors while reading settings or metadata, resolving sounds or playing audio.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The internal theme name is invalid.
    #[error("invalid theme name {0:?}")]
    InvalidTheme(String),
    /// The event name violates the sound naming rules.
    #[error("invalid sound name {0:?}")]
    InvalidName(String),
    /// A locale would produce an invalid directory component.
    #[error("invalid locale {0:?}")]
    InvalidLocale(String),
    /// Desktop sound settings could not be queried or interpreted.
    #[error("desktop sound settings: {0}")]
    Desktop(String),
    /// A filesystem operation failed.
    #[error("{path}: {1}", path = .0.display())]
    Io(PathBuf, #[source] io::Error),
    /// A theme index or sound data file was malformed.
    #[error("{path}: {1}", path = .0.display())]
    Metadata(PathBuf, #[source] ParseError),
    /// The requested linear gain is outside the finite range 0 to 1.
    #[cfg(feature = "playback")]
    #[error("volume must be between 0 and 1, got {0}")]
    InvalidVolume(f32),
    /// The audio output could not be opened.
    #[cfg(feature = "playback")]
    #[error("could not open audio output: {0}")]
    Output(#[from] rodio::DeviceSinkError),
    /// The sound file could not be decoded.
    #[cfg(feature = "playback")]
    #[error("could not decode {path}: {1}", path = .0.display())]
    Decode(PathBuf, #[source] rodio::decoder::DecoderError),
}

fn valid_theme_name(name: &str) -> bool {
    !matches!(name, "" | "." | "..")
        && name
            .bytes()
            .all(|b| b.is_ascii_graphic() && !matches!(b, b',' | b'/' | b'\\'))
}
