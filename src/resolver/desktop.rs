//! Read the desktop's sound theme and event sound preference when creating
//! a resolver. Later lookups reuse these settings without querying the desktop.

use std::path::PathBuf;
use std::{env, fs, io, process::Command};

use super::{FALLBACK, Resolver, unavailable, xdg_dirs};
use crate::{Error, valid_theme_name};

pub(super) fn read() -> Result<Resolver, Error> {
    let desktop = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let config_dirs = env::var_os("XDG_CONFIG_DIRS");
    let dirs = xdg_dirs(
        env::var_os("XDG_CONFIG_HOME").as_deref(),
        env::home_dir().as_deref(),
        ".config",
        config_dirs.as_deref(),
        "/etc/xdg",
    );
    detect(&desktop, dirs, gsettings)
}

fn detect(
    desktop: &str,
    dirs: impl Iterator<Item = PathBuf>,
    query_gnome: impl FnOnce() -> Result<Option<Resolver>, Error>,
) -> Result<Resolver, Error> {
    for name in desktop.split(':') {
        if name.eq_ignore_ascii_case("KDE") {
            return from_files(dirs.map(|d| d.join("kdeglobals")), true);
        }
        if name.eq_ignore_ascii_case("GNOME") || name.eq_ignore_ascii_case("Unity") {
            if let Some(resolver) = query_gnome()? {
                return Ok(resolver);
            }
            break;
        }
    }

    let files =
        dirs.flat_map(|d| ["gtk-4.0/settings.ini", "gtk-3.0/settings.ini"].map(|p| d.join(p)));
    from_files(files, false)
}

fn from_files(files: impl Iterator<Item = PathBuf>, kde: bool) -> Result<Resolver, Error> {
    let (group, theme_key, enabled_key) = if kde {
        ("[Sounds]", "Theme", "Enable")
    } else {
        (
            "[Settings]",
            "gtk-sound-theme-name",
            "gtk-enable-event-sounds",
        )
    };
    let mut theme = None;
    let mut enabled = None;
    for path in files {
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if unavailable(e.kind()) => continue,
            Err(e) => return Err(Error::Io(path, e)),
        };

        // These are general desktop configuration files. Unrelated keys and
        // groups need not obey the stricter index.theme syntax.
        let mut active = false;
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                active = line == group;
            } else if active && let Some((key, value)) = line.split_once('=') {
                let value = value.trim();
                match key.trim() {
                    k if k == theme_key && theme.is_none() && !value.is_empty() => {
                        theme = Some(value.to_owned());
                    }
                    k if k == enabled_key && enabled.is_none() => {
                        enabled = Some(parse_enabled(value).ok_or_else(|| {
                            Error::Desktop(format!("{}: invalid {k}={value:?}", path.display()))
                        })?);
                    }
                    _ => {}
                }
            }
        }

        if theme.is_some() && enabled.is_some() {
            break;
        }
    }

    // Plasma 6 uses Ocean when the user has left the theme at its default.
    resolver(
        theme.or_else(|| kde.then(|| "ocean".into())),
        enabled.unwrap_or(true),
    )
}

fn parse_enabled(value: &str) -> Option<bool> {
    match value.to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn resolver(theme: Option<String>, enabled: bool) -> Result<Resolver, Error> {
    let theme = theme.unwrap_or_else(|| FALLBACK.to_owned());
    if !valid_theme_name(&theme) {
        return Err(Error::InvalidTheme(theme));
    }
    Ok(Resolver {
        enabled,
        ..Resolver::new(theme)
    })
}

fn gsettings() -> Result<Option<Resolver>, Error> {
    // Query the whole schema in one process. No shell or user-supplied arguments.
    let output = match Command::new("gsettings")
        .args(["list-recursively", "org.gnome.desktop.sound"])
        .env("LC_ALL", "C")
        .output()
    {
        Ok(output) => output,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(Error::Io("gsettings".into(), e)),
    };
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr);
        if message.starts_with("No such schema") {
            return Ok(None);
        }
        return Err(Error::Desktop(format!(
            "gsettings {}: {}",
            output.status,
            message.trim()
        )));
    }
    let text = std::str::from_utf8(&output.stdout)
        .map_err(|e| Error::Desktop(format!("gsettings: {e}")))?;
    parse_gsettings(text).map(Some)
}

fn parse_gsettings(text: &str) -> Result<Resolver, Error> {
    let value = |key: &str| {
        text.lines().find_map(|line| {
            let rest = line.strip_prefix("org.gnome.desktop.sound ")?;
            rest.strip_prefix(key)?.strip_prefix(' ')
        })
    };
    // GVariant prints strings in single or double quotes. Escaped path
    // separators are invalid in a theme name, just like literal separators.
    let theme = value("theme-name")
        .and_then(|v| v.strip_prefix('\'')?.strip_suffix('\''))
        .or_else(|| value("theme-name")?.strip_prefix('"')?.strip_suffix('"'))
        .ok_or_else(|| Error::Desktop("missing or malformed GSettings theme-name".into()))?;
    let enabled = value("event-sounds")
        .and_then(parse_enabled)
        .ok_or_else(|| Error::Desktop("missing or malformed GSettings event-sounds".into()))?;
    resolver((!theme.is_empty()).then(|| theme.to_owned()), enabled)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Lookup;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn kde_reads_each_key_from_the_first_config_that_sets_it() -> TestResult {
        let temp = tempfile::tempdir()?;
        let user = temp.path().join("user");
        let system = temp.path().join("system");
        fs::create_dir(&user)?;
        fs::create_dir(&system)?;
        fs::write(
            user.join("kdeglobals"),
            "[Icons]\nTheme=Icons\n[Sounds]\nTheme = Forest\n[Other]\nEnable=true",
        )?;
        fs::write(
            system.join("kdeglobals"),
            "[Sounds]\nTheme=System\nEnable=false",
        )?;
        let resolver = detect("KDE:GNOME", [user, system].into_iter(), || {
            Err(Error::Desktop("unexpected GNOME query".into()))
        })?;

        assert_eq!(resolver.theme_name(), "Forest");
        assert!(!resolver.event_sounds_enabled());
        assert_eq!(resolver.lookup("bell")?, Lookup::Disabled);
        assert!(matches!(
            resolver.lookup("../bell"),
            Err(Error::InvalidName(_))
        ));

        Ok(())
    }

    #[test]
    fn gnome_uses_the_sound_schema_and_respects_disabled_events() -> TestResult {
        let output = "org.gnome.desktop.sound input-feedback-sounds true
org.gnome.desktop.sound event-sounds false
org.gnome.desktop.sound theme-name '__custom'";
        let resolver = detect("ubuntu:gnome", std::iter::empty(), || {
            parse_gsettings(output).map(Some)
        })?;

        assert_eq!(resolver.theme_name(), "__custom");
        assert_eq!(resolver.lookup("bell")?, Lookup::Disabled);
        assert!(matches!(
            parse_gsettings(&output.replace("__custom", "../bad")),
            Err(Error::InvalidTheme(_))
        ));
        assert!(matches!(parse_gsettings(""), Err(Error::Desktop(_))));

        Ok(())
    }

    #[test]
    fn gtk_fallback_resolves_the_selected_theme_and_snapshots_preferences() -> TestResult {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        fs::create_dir(root.join("gtk-3.0"))?;
        fs::create_dir(root.join("gtk-4.0"))?;
        fs::write(
            root.join("gtk-3.0/settings.ini"),
            "[Settings]\ngtk-sound-theme-name=Legacy\ngtk-enable-event-sounds=1",
        )?;
        let gtk = root.join("gtk-4.0/settings.ini");
        fs::write(&gtk, "[Settings]\ngtk-sound-theme-name=Forest")?;
        fs::create_dir(root.join("Forest"))?;
        fs::write(
            root.join("Forest/index.theme"),
            "[Sound Theme]\nName=Forest\nDirectories=.\n[.]",
        )?;
        let bell = root.join("Forest/bell.wav");
        fs::write(&bell, "")?;
        let read = || detect("GNOME", std::iter::once(root.to_owned()), || Ok(None));
        let resolver = read()?.with_search_paths([root]).with_locale("C");
        fs::write(&gtk, "[Settings]\ngtk-enable-event-sounds=0")?;

        assert_eq!(resolver.lookup("bell")?, Lookup::Found(bell));

        let updated = read()?;

        assert_eq!(updated.theme_name(), "Legacy");
        assert_eq!(updated.lookup("bell")?, Lookup::Disabled);

        fs::write(&gtk, "[Settings]\ngtk-enable-event-sounds=maybe")?;

        assert!(matches!(read(), Err(Error::Desktop(_))));

        fs::write(&gtk, "[Settings]\ngtk-sound-theme-name=/tmp")?;

        assert!(matches!(read(), Err(Error::InvalidTheme(_))));

        Ok(())
    }

    #[test]
    fn desktop_defaults_leave_explicit_selection_alone() -> TestResult {
        for (session, expected) in [
            ("kde", "ocean"),
            ("", "freedesktop"),
            ("sway", "freedesktop"),
        ] {
            let resolver = detect(session, std::iter::empty(), || Ok(None))?;
            assert_eq!(resolver.theme_name(), expected);
            assert!(resolver.event_sounds_enabled());
        }

        assert_eq!(Resolver::default().theme_name(), "freedesktop");
        assert_eq!(Resolver::new("Forest").theme_name(), "Forest");

        Ok(())
    }
}
