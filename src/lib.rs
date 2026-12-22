//! Resolve and play XDG event sounds.
//!
//! Pass a standard [`Event`] or a custom sound name to [`Resolver::lookup`].
//! The default theme is `freedesktop`. Use [`Resolver::from_desktop`] to read
//! the desktop's sound settings or [`Resolver::new`] to select a theme by name.
//!
//! ```
//! use xdg_sound_theme::{Event, Lookup, Resolver, SoundData};
//!
//! let resolver = Resolver::new("ocean").with_locale("fr_CA");
//! if let Lookup::Found(path) = resolver.lookup(Event::BellTerminal)? {
//!     println!("{}", path.display());
//!     if let Some(data) = SoundData::for_sound(&path)? {
//!         println!("{:?}", data.display_name);
//!     }
//! }
//! # Ok::<(), xdg_sound_theme::Error>(())
//! ```
//!
//! The default `playback` feature enables audio output. Disable default
//! features to use resolution and metadata without an audio backend.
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
