//! Find the sound for an event in the selected theme and its fallbacks.
//! A `.disabled` marker ends the search so a fallback cannot undo the user's
//! choice to silence an event.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::{env, fs, io, iter};

use crate::{Error, Theme, is_valid_sound_name, metadata::read_metadata, valid_theme_name};

mod desktop;

const FALLBACK: &str = "freedesktop";

/// Result of resolving an event. A disabled sound must remain silent.
#[derive(Clone, Debug, Eq, PartialEq)]
#[must_use]
pub enum Lookup<T = PathBuf> {
    /// The first matching sound, or its playback handle.
    Found(T),
    /// A `.disabled` marker or desktop event sound setting silenced this event.
    Disabled,
    /// No matching sound was installed.
    NotFound,
}

/// Theme selection, search paths and preferences for event sound lookups.
///
/// Each lookup reads the current filesystem, so changes take effect immediately.
/// Paths are checked for traversal, but installed themes may use symbolic links.
/// Use trusted sound directories.
#[derive(Clone, Debug)]
pub struct Resolver {
    theme: String,
    enabled: bool,
    roots: Vec<PathBuf>,
    locale: String,
    profile: String,
}

impl Default for Resolver {
    fn default() -> Self {
        Self::new(FALLBACK)
    }
}

impl Resolver {
    /// Uses the given case-sensitive theme name, XDG data directories, the
    /// environment's message locale (`LC_ALL`, `LC_MESSAGES`, `LANG`) and stereo.
    #[must_use]
    pub fn new(theme: impl Into<String>) -> Self {
        let roots = sound_dirs(
            env::var_os("XDG_DATA_HOME").as_deref(),
            env::home_dir().as_deref(),
            env::var_os("XDG_DATA_DIRS").as_deref(),
        );
        let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .find_map(|key| env::var(key).ok().filter(|v| !v.is_empty()))
            .unwrap_or_else(|| "C".into());
        Self {
            theme: theme.into(),
            enabled: true,
            roots,
            locale,
            profile: "stereo".into(),
        }
    }

    /// Takes a snapshot of the desktop's sound theme and event sound preference.
    ///
    /// Uses `XDG_CURRENT_DESKTOP` to select KDE Plasma's `kdeglobals` or
    /// GNOME's `gsettings` command. Other desktops and systems without
    /// `GSettings` use GTK 4 and 3 settings files, then `freedesktop`.
    /// If event sounds are off, [`Self::lookup`] returns [`Lookup::Disabled`].
    /// Call this again to pick up changes.
    ///
    /// # Errors
    /// Returns an error for invalid settings, read failures or a failed
    /// desktop query.
    pub fn from_desktop() -> Result<Self, Error> {
        desktop::read()
    }

    /// Whether event sounds are enabled globally. Individual events may
    /// still be silenced by a `.disabled` marker.
    #[must_use]
    pub fn event_sounds_enabled(&self) -> bool {
        self.enabled
    }

    /// Returns the selected theme's directory name, even if it is not installed.
    #[must_use]
    pub fn theme_name(&self) -> &str {
        &self.theme
    }

    /// Replaces all search paths with ordered sound directories, each of
    /// which contains theme directories (e.g. `/usr/share/sounds`).
    #[must_use]
    pub fn with_search_paths(
        mut self,
        paths: impl IntoIterator<Item = impl Into<PathBuf>>,
    ) -> Self {
        self.roots = paths.into_iter().map(Into::into).collect();
        self
    }

    /// Overrides the locale for localized audio files.
    #[must_use]
    pub fn with_locale(mut self, locale: impl Into<String>) -> Self {
        self.locale = locale.into();
        self
    }

    /// Requests a profile such as `5.1` before stereo and unprofiled sounds.
    #[must_use]
    pub fn with_output_profile(mut self, profile: impl Into<String>) -> Self {
        self.profile = profile.into();
        self
    }

    /// Reads the first index for the selected theme, or `None` if absent.
    ///
    /// # Errors
    /// Returns an error for invalid theme names, I/O failures or malformed indexes.
    pub fn theme(&self) -> Result<Option<Theme>, Error> {
        self.read_theme(&self.theme)
    }

    fn read_theme(&self, name: &str) -> Result<Option<Theme>, Error> {
        if !valid_theme_name(name) {
            return Err(Error::InvalidTheme(name.into()));
        }

        for root in &self.roots {
            match read_metadata(&root.join(name).join("index.theme")) {
                Ok(None) => {}
                Err(Error::Io(_, e)) if unavailable(e.kind()) => {}
                result => return result,
            }
        }

        Ok(None)
    }

    /// Resolves a standard [`crate::Event`] or a custom name without its extension.
    ///
    /// Searches the requested theme, its parents depth-first, `freedesktop`,
    /// then the unthemed files in each search path. A generic event in the
    /// selected theme takes precedence over a specific event in a parent.
    ///
    /// # Errors
    /// Returns an error for invalid inputs, malformed indexes or I/O failures.
    pub fn lookup(&self, name: impl AsRef<str>) -> Result<Lookup, Error> {
        let name = name.as_ref();
        if !is_valid_sound_name(name) {
            return Err(Error::InvalidName(name.into()));
        }
        if !self.enabled {
            return Ok(Lookup::Disabled);
        }
        let locales = sound_locales(&self.locale)?;
        let profiles: &[Option<&str>] = match self.profile.as_str() {
            "" | "stereo" => &[Some("stereo"), None],
            requested => &[Some(requested), Some("stereo"), None],
        };
        let mut visited = HashSet::new();
        // Reserve the default theme for last even if a parent lists it explicitly.
        let mut pending = vec![FALLBACK.to_owned()];
        if self.theme != FALLBACK {
            pending.push(self.theme.clone());
        }

        while let Some(id) = pending.pop() {
            if !visited.insert(id.clone()) {
                continue;
            }
            let Some(theme) = self.read_theme(&id)? else {
                continue;
            };
            for &profile in profiles {
                for dir in &theme.directories {
                    if dir.output_profile.as_deref() != profile {
                        continue;
                    }

                    let path = Path::new(&id).join(&dir.path);
                    let result = self.search(&path, name, &locales)?;
                    if result != Lookup::NotFound {
                        return Ok(result);
                    }
                }
            }

            pending.extend(theme.inherits.into_iter().rev().filter(|id| id != FALLBACK));
        }

        self.search(Path::new(""), name, &locales)
    }

    fn search(&self, subdir: &Path, name: &str, locales: &[&str]) -> Result<Lookup, Error> {
        for root in &self.roots {
            let base = root.join(subdir);
            if !probe(&base)?.is_some_and(|m| m.is_dir()) {
                continue;
            }
            let names = iter::successors(Some(name), |n| {
                n.rsplit_once('-')
                    .map(|(prefix, _)| prefix)
                    .filter(|s| !s.is_empty())
            });
            for candidate in names {
                for locale in locales {
                    let directory = base.join(locale);
                    if !locale.is_empty() && !probe(&directory)?.is_some_and(|m| m.is_dir()) {
                        continue;
                    }

                    let result = find_file(&directory, candidate)?;
                    if result != Lookup::NotFound {
                        return Ok(result);
                    }
                }
            }
        }

        Ok(Lookup::NotFound)
    }
}

fn find_file(directory: &Path, name: &str) -> Result<Lookup, Error> {
    for ext in ["disabled", "oga", "ogg", "wav"] {
        let path = directory.join(format!("{name}.{ext}"));
        if probe(&path)?.is_some_and(|m| m.is_file()) {
            return Ok(if ext == "disabled" {
                Lookup::Disabled
            } else {
                Lookup::Found(path)
            });
        }
    }

    Ok(Lookup::NotFound)
}

// The XDG Base Directory specification skips inaccessible search locations.
fn unavailable(kind: io::ErrorKind) -> bool {
    matches!(
        kind,
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory | io::ErrorKind::PermissionDenied
    )
}

fn probe(path: &Path) -> Result<Option<fs::Metadata>, Error> {
    match fs::metadata(path) {
        Ok(meta) => Ok(Some(meta)),
        Err(e) if unavailable(e.kind()) => Ok(None),
        Err(e) => Err(Error::Io(path.into(), e)),
    }
}

fn sound_dirs(
    data_home: Option<&OsStr>,
    home: Option<&Path>,
    dirs: Option<&OsStr>,
) -> Vec<PathBuf> {
    xdg_dirs(
        data_home,
        home,
        ".local/share",
        dirs,
        "/usr/local/share:/usr/share",
    )
    .map(|p| p.join("sounds"))
    .collect()
}

fn xdg_dirs<'a>(
    user_dir: Option<&OsStr>,
    home: Option<&Path>,
    user_default: &str,
    dirs: Option<&'a OsStr>,
    system_default: &'a str,
) -> impl Iterator<Item = PathBuf> + use<'a> {
    let user = user_dir
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            home.filter(|p| p.is_absolute())
                .map(|p| p.join(user_default))
        });
    let system = dirs
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| OsStr::new(system_default));
    user.into_iter()
        .chain(env::split_paths(system).filter(|p| p.is_absolute()))
}

fn sound_locales(locale: &str) -> Result<Vec<&str>, Error> {
    let base = locale.split_once('@').map_or(locale, |(base, _)| base);
    let region = base.split_once('.').map_or(base, |(region, _)| region);
    let language = region.split_once('_').map_or(region, |(lang, _)| lang);
    let mut locales = Vec::new();
    for part in [locale, base, region, language, "C"] {
        if part.starts_with('.')
            || part.contains(['/', '\\', ':'])
            || part.chars().any(char::is_control)
        {
            return Err(Error::InvalidLocale(locale.into()));
        }

        if !part.is_empty() && !locales.contains(&part) {
            locales.push(part);
        }
    }

    locales.push("");
    Ok(locales)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xdg_search_order_and_defaults() {
        let home = Some(Path::new("/home/me"));
        assert_eq!(
            sound_dirs(Some(OsStr::new("relative")), home, Some(OsStr::new(""))),
            [
                "/home/me/.local/share/sounds",
                "/usr/local/share/sounds",
                "/usr/share/sounds"
            ]
            .map(PathBuf::from)
        );
        assert_eq!(
            sound_dirs(
                Some(OsStr::new("/mine")),
                home,
                Some(OsStr::new("/first:ignored::/last"))
            ),
            ["/mine/sounds", "/first/sounds", "/last/sounds"].map(PathBuf::from)
        );
    }
}
