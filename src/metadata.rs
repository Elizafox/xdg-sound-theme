//! Read theme details from `index.theme` and individual sound labels from
//! `.sound` files. Both formats use the same rules for localized text.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::{fs, io, str::FromStr};

use crate::{Error, is_valid_sound_name, valid_theme_name};

/// A theme index or sound data file violates the metadata format.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct ParseError(String);

/// A default string and its locale-specific translations.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LocalizedString {
    /// Value of the key without a locale suffix.
    pub default: String,
    /// Values indexed by locale, e.g. `fr_CA`.
    pub translations: BTreeMap<String, String>,
}

impl LocalizedString {
    /// Selects text using the Desktop Entry locale rules, ignoring the encoding.
    #[must_use]
    pub fn get(&self, locale: &str) -> &str {
        let (base, modifier) = locale.split_once('@').unwrap_or((locale, ""));
        let base = base.split_once('.').map_or(base, |(base, _)| base);
        let language = base.split_once('_').map_or(base, |(lang, _)| lang);
        for key in [base, language] {
            if !modifier.is_empty()
                && let Some(value) = self.translations.get(&format!("{key}@{modifier}"))
            {
                return value;
            }

            if let Some(value) = self.translations.get(key) {
                return value;
            }
        }

        &self.default
    }
}

/// An entry in a theme's ordered directory list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Directory {
    /// Relative to the theme root. A single dot denotes the root itself.
    pub path: PathBuf,
    /// Descriptive grouping, independent of event lookup.
    pub context: Option<String>,
    /// Output profile, e.g. "stereo" or "5.1". Absent for unprofiled sounds.
    pub output_profile: Option<String>,
}

/// Metadata parsed from an `index.theme` file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Theme {
    /// Human-readable theme name.
    pub name: LocalizedString,
    /// Description. Some installed themes omit this required key.
    pub comment: Option<LocalizedString>,
    /// Explicitly listed parent themes, in search order.
    pub inherits: Vec<String>,
    /// Sound directories, in search order.
    pub directories: Vec<Directory>,
    /// Whether to omit the theme from selection menus.
    pub hidden: bool,
    /// Event suggested for previewing this theme.
    pub example: Option<String>,
}

/// Metadata parsed from a `.sound` sidecar.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SoundData {
    /// Human-readable label for this sound.
    pub display_name: Option<LocalizedString>,
}

impl SoundData {
    /// Reads the sidecar beside a resolved sound. A missing sidecar gives `None`.
    ///
    /// # Errors
    /// Returns an error if the sidecar cannot be read or parsed.
    pub fn for_sound(path: impl AsRef<Path>) -> Result<Option<Self>, Error> {
        read_metadata(&path.as_ref().with_extension("sound"))
    }
}

pub(crate) fn read_metadata<T: FromStr<Err = ParseError>>(path: &Path) -> Result<Option<T>, Error> {
    match fs::read_to_string(path) {
        Ok(text) => text
            .parse()
            .map(Some)
            .map_err(|e| Error::Metadata(path.into(), e)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::Io(path.into(), e)),
    }
}

type Group<'a> = BTreeMap<&'a str, String>;

fn localized(group: &Group<'_>, key: &str) -> Result<Option<LocalizedString>, ParseError> {
    let prefix = format!("{key}[");
    let translations: BTreeMap<_, _> = group
        .iter()
        .filter_map(|(k, v)| {
            let locale = k.strip_prefix(&prefix)?.strip_suffix(']')?;
            Some((locale.to_owned(), v.clone()))
        })
        .collect();
    match group.get(key) {
        Some(value) => Ok(Some(LocalizedString {
            default: value.clone(),
            translations,
        })),
        None if translations.is_empty() => Ok(None),
        None => Err(ParseError(format!("missing untranslated {key}"))),
    }
}

impl FromStr for SoundData {
    type Err = ParseError;

    fn from_str(text: &str) -> Result<Self, ParseError> {
        let groups = parse_groups(text, "Sound Data")?;
        Ok(Self {
            display_name: localized(&groups["Sound Data"], "DisplayName")?,
        })
    }
}

impl FromStr for Theme {
    type Err = ParseError;

    fn from_str(text: &str) -> Result<Self, ParseError> {
        let groups = parse_groups(text, "Sound Theme")?;
        let theme = &groups["Sound Theme"];
        let name = localized(theme, "Name")?
            .filter(|n| !n.default.is_empty())
            .ok_or_else(|| ParseError("missing theme Name".into()))?;
        let mut inherits = Vec::new();
        if let Some(parents) = theme.get("Inherits").filter(|v| !v.is_empty()) {
            for parent in parents.split(',').map(str::trim) {
                if !valid_theme_name(parent) {
                    return Err(ParseError(format!("invalid parent theme {parent:?}")));
                }
                inherits.push(parent.to_owned());
            }
        }

        let paths = theme
            .get("Directories")
            .ok_or_else(|| ParseError("missing Directories".into()))?;
        let mut directories = Vec::new();
        for path in paths.split(',').map(str::trim) {
            if path.is_empty()
                || path.contains('\\')
                || !Path::new(path)
                    .components()
                    .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
            {
                return Err(ParseError(format!("invalid theme directory {path:?}")));
            }
            let group = groups
                .get(path)
                .ok_or_else(|| ParseError(format!("missing [{path}]")))?;
            directories.push(Directory {
                path: path.into(),
                context: group.get("Context").cloned(),
                output_profile: group
                    .get("OutputProfile")
                    .filter(|p| !p.is_empty())
                    .cloned(),
            });
        }

        let hidden = match theme.get("Hidden").map(String::as_str) {
            Some("true") => true,
            None | Some("false") => false,
            Some(value) => return Err(ParseError(format!("invalid Hidden value {value:?}"))),
        };
        let example = theme.get("Example").cloned();
        if let Some(event) = &example
            && !is_valid_sound_name(event)
        {
            return Err(ParseError(format!("invalid Example {event:?}")));
        }

        Ok(Self {
            name,
            comment: localized(theme, "Comment")?,
            inherits,
            directories,
            hidden,
            example,
        })
    }
}

fn parse_groups<'a>(
    text: &'a str,
    first: &str,
) -> Result<BTreeMap<&'a str, Group<'a>>, ParseError> {
    let mut groups = BTreeMap::new();
    let mut current = None;
    for (i, line) in text.lines().enumerate() {
        let line = line.trim_ascii();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let invalid = |reason: &str| ParseError(format!("line {}: {reason}", i + 1));
        if let Some(header) = line.strip_prefix('[') {
            let name = header
                .strip_suffix(']')
                .ok_or_else(|| invalid("unclosed group"))?;
            if name.is_empty()
                || name.contains(['[', ']'])
                || !name.is_ascii()
                || name.bytes().any(|b| b.is_ascii_control())
            {
                return Err(invalid("invalid group name"));
            }

            if groups.is_empty() && name != first {
                return Err(invalid(&format!("expected [{first}] first")));
            }

            let std::collections::btree_map::Entry::Vacant(entry) = groups.entry(name) else {
                return Err(invalid("duplicate group"));
            };

            current = Some(entry.insert(Group::new()));
        } else {
            let group = current
                .as_mut()
                .ok_or_else(|| invalid("key outside group"))?;
            let (key, value) = line
                .split_once('=')
                .ok_or_else(|| invalid("expected key=value"))?;
            let key = key.trim_ascii_end();
            let base = if let Some((base, suffix)) = key.split_once('[') {
                let locale = suffix
                    .strip_suffix(']')
                    .ok_or_else(|| invalid("invalid locale suffix"))?;
                if locale.is_empty() || locale.contains(['[', ']']) {
                    return Err(invalid("invalid locale suffix"));
                }
                base
            } else {
                key
            };

            if base.is_empty() || !base.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
                return Err(invalid("invalid key"));
            }

            let value =
                unescape(value.trim_ascii_start()).ok_or_else(|| invalid("invalid escape"))?;
            if group.insert(key, value).is_some() {
                return Err(invalid("duplicate key"));
            }
        }
    }

    if groups.is_empty() {
        return Err(ParseError(format!("missing [{first}]")));
    }

    Ok(groups)
}

fn unescape(value: &str) -> Option<String> {
    let mut result = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        result.push(if c == '\\' {
            match chars.next()? {
                's' => ' ',
                'n' => '\n',
                't' => '\t',
                'r' => '\r',
                '\\' => '\\',
                _ => return None,
            }
        } else {
            c
        });
    }

    Some(result)
}
