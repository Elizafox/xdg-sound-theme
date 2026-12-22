//! Parsing and locale selection for XDG metadata files.

use xdg_sound_theme::{ParseError, SoundData, Theme};

#[test]
fn translated_theme_and_directory_fields() -> Result<(), ParseError> {
    let theme: Theme = r"# keys and group names are case sensitive
[Sound Theme]
Name = Forest
Name[sr] = Шума
Name[sr@latin] = Šuma
Name[sr_RS] = Regional
Name[sr_RS@latin] = Regional Latin
Comment = A\sforest\nwith trees\\birds
Hidden=true
Example=x-app.chime
Inherits=First, Second
Directories=stereo/notifications,.
[stereo/notifications]
OutputProfile=stereo
Context=Notification
[.]
[X-Desktop]
Extra=value=1
"
    .parse()?;

    assert_eq!(theme.name.get("sr_RS.UTF-8@latin"), "Regional Latin");
    assert_eq!(theme.name.get("sr_RS@other"), "Regional");
    assert_eq!(theme.name.get("sr_ME@latin"), "Šuma");
    assert_eq!(theme.name.get("sr_ME"), "Шума");
    assert_eq!(theme.name.get("fr"), "Forest");
    assert_eq!(
        theme.comment.as_ref().map(|s| s.get("en")),
        Some("A forest\nwith trees\\birds")
    );
    assert!(theme.hidden);
    assert_eq!(theme.inherits, ["First", "Second"]);
    assert_eq!(theme.example.as_deref(), Some("x-app.chime"));
    assert_eq!(theme.directories.len(), 2);

    let first = &theme.directories[0];
    let second = &theme.directories[1];

    assert_eq!(first.context.as_deref(), Some("Notification"));
    assert_eq!(first.output_profile.as_deref(), Some("stereo"));
    assert_eq!(second.output_profile, None);

    Ok(())
}

#[test]
fn default_theme_can_omit_comment() -> Result<(), ParseError> {
    let theme: Theme =
        "[Sound Theme]\nName=Default\nDirectories=stereo\n[stereo]\nOutputProfile=stereo"
            .parse()?;
    assert_eq!(theme.comment, None);
    assert!(!theme.hidden);
    assert_eq!(theme.inherits, Vec::<String>::new());
    Ok(())
}

#[test]
fn rejects_invalid_indexes() {
    for text in [
        "",
        "Name=Outside",
        "[stereo]\n[Sound Theme]\nName=T\nDirectories=stereo",
        "[Sound Theme]\nDirectories=.\n[.]",
        "[Sound Theme]\nName=T\nDirectories=missing",
        "[Sound Theme]\nName=T\nDirectories=../escape\n[../escape]",
        "[Sound Theme]\nName=T\nDirectories=/tmp\n[/tmp]",
        "[Sound Theme]\nName=T\nDirectories=.\nInherits=../tmp\n[.]",
        "[Sound Theme]\nName=T\nDirectories=.\nHidden=yes\n[.]",
        "[Sound Theme]\nName=T\nDirectories=.\nName=Again\n[.]",
        "[Sound Theme]\nName=T\nDirectories=.\n[.]\n[.]",
        "[Sound Theme]\nName=T\nDirectories=.\nExample=Invalid\n[.]",
    ] {
        assert!(text.parse::<Theme>().is_err(), "{text:?}");
    }
}

#[test]
fn sound_data_allows_extensions_and_requires_a_base_for_translations() -> Result<(), ParseError> {
    let data: SoundData = "[Sound Data]\r\nX-Vendor=value\r\n".parse()?;
    assert_eq!(data.display_name, None);
    for text in [
        "[Sound Data]\nDisplayName[fr]=Son",
        "[Sound Data]\nDisplayName=bad\\escape",
        "[Sound Data]\nDisplayName[fr=oops",
        "[Sound Data]\nmissing equals",
    ] {
        assert!(text.parse::<SoundData>().is_err(), "{text:?}");
    }

    Ok(())
}
