//! End-to-end resolution against isolated sound directories.

use std::{fs, io, path::Path};
use tempfile::tempdir;
use xdg_sound_theme::{Error, Event, Lookup, Resolver, SoundData};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn write(root: &Path, path: &str, data: &str) -> io::Result<()> {
    let path = root.join(path);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    fs::write(path, data)
}

fn index(root: &Path, name: &str, parents: &str) -> io::Result<()> {
    write(
        root,
        &format!("{name}/index.theme"),
        &format!(
            "[Sound Theme]\nName={name}\nInherits={parents}\nDirectories=stereo\n[stereo]\nOutputProfile=stereo\n"
        ),
    )
}

fn resolver(root: &Path) -> Resolver {
    Resolver::new("Forest")
        .with_search_paths([root])
        .with_locale("fr_CA@latin")
}

#[test]
fn first_index_governs_all_roots_and_root_order_precedes_specificity() -> TestResult {
    let temp = tempdir()?;
    let user = temp.path().join("user");
    let system = temp.path().join("system");
    let resolver = resolver(&user).with_search_paths([&user, &system]);
    index(&system, "Forest", "")?;
    write(&system, "Forest/stereo/bell-terminal.oga", "")?;
    write(&user, "Forest/stereo/bell.wav", "")?;
    assert_eq!(
        resolver.lookup(Event::BellTerminal)?,
        Lookup::Found(user.join("Forest/stereo/bell.wav"))
    );

    write(
        &user,
        "Forest/index.theme",
        "[Sound Theme]\nName=Override\nDirectories=nested/action\n[nested/action]",
    )?;
    write(&system, "Forest/nested/action/bell.ogg", "")?;
    assert_eq!(
        resolver.lookup(Event::BellTerminal)?,
        Lookup::Found(system.join("Forest/nested/action/bell.ogg"))
    );
    assert_eq!(
        resolver.theme()?.map(|theme| theme.name.default),
        Some("Override".into())
    );

    Ok(())
}

#[test]
fn inheritance_is_depth_first_cycle_safe_and_falls_back_only_once() -> TestResult {
    let temp = tempdir()?;
    let root = temp.path();
    let resolver = resolver(root);
    index(root, "Forest", "missing,freedesktop,First,Second")?;
    index(root, "First", "Forest,Leaf")?;
    index(root, "Leaf", "First")?;
    index(root, "Second", "")?;
    index(root, "freedesktop", "")?;
    let paths = [
        "Forest/stereo/message.wav",
        "Leaf/stereo/message-new-instant.oga",
        "Second/stereo/message-new.ogg",
        "freedesktop/stereo/message-new-instant.oga",
        "fr/message-new.wav",
    ];

    for path in paths {
        write(root, path, "")?;
    }

    for path in paths {
        assert_eq!(
            resolver.lookup(Event::MessageNewInstant)?,
            Lookup::Found(root.join(path))
        );
        fs::remove_file(root.join(path))?;
    }

    assert_eq!(resolver.lookup(Event::MessageNewInstant)?, Lookup::NotFound);

    Ok(())
}

#[test]
fn profile_precedes_directory_order_then_stereo_then_unprofiled() -> TestResult {
    let temp = tempdir()?;
    let root = temp.path();
    write(
        root,
        "Forest/index.theme",
        "[Sound Theme]
Name=Forest
Directories=plain, stereo, surround/action, surround/alert
[plain]
[stereo]
OutputProfile=stereo
[surround/action]
OutputProfile=5.1
Context=Action
[surround/alert]
OutputProfile=5.1
Context=Alert",
    )?;
    let resolver = resolver(root).with_output_profile("5.1");
    let paths = ["surround/action", "surround/alert", "stereo", "plain"]
        .map(|dir| format!("Forest/{dir}/dialog-error.wav"));
    for path in &paths {
        write(root, path, "")?;
    }

    for path in paths {
        assert_eq!(
            resolver.lookup(Event::DialogError)?,
            Lookup::Found(root.join(&path))
        );
        fs::remove_file(root.join(path))?;
    }

    Ok(())
}

#[test]
fn name_then_locale_then_extension_and_sidecar() -> TestResult {
    let temp = tempdir()?;
    let root = temp.path();
    let resolver = resolver(root);
    index(root, "Forest", "")?;
    let paths = [
        "fr_CA@latin/x-tone.v1.oga",
        "fr_CA@latin/x-tone.v1.ogg",
        "fr_CA@latin/x-tone.v1.wav",
        "fr_CA/x-tone.v1.oga",
        "fr/x-tone.v1.wav",
        "C/x-tone.v1.wav",
        "x-tone.v1.ogg",
        "fr_CA@latin/x.oga",
    ];
    let dir = root.join("Forest/stereo");
    for path in paths {
        write(&dir, path, "")?;
    }
    write(
        &dir,
        "fr_CA@latin/x-tone.v1.sound",
        "[Sound Data]\nDisplayName=Tone\nDisplayName[fr]=Son",
    )?;
    for path in paths {
        let file = dir.join(path);
        assert_eq!(resolver.lookup("x-tone.v1")?, Lookup::Found(file.clone()));
        let label = SoundData::for_sound(&file)?.and_then(|data| data.display_name);
        let expected = path.starts_with("fr_CA@latin/x-tone.v1.").then_some("Son");
        assert_eq!(label.as_ref().map(|s| s.get("fr_CA")), expected);
        fs::remove_file(file)?;
    }

    Ok(())
}

#[test]
fn disabled_custom_override_stops_all_fallbacks() -> TestResult {
    let temp = tempdir()?;
    let root = temp.path();
    write(
        root,
        "__custom/index.theme",
        "[Sound Theme]\nName=Custom\nDirectories=.\nInherits=Forest\n[.]",
    )?;
    index(root, "Forest", "")?;
    write(root, "Forest/stereo/bell-terminal.oga", "")?;
    write(root, "__custom/bell.oga", "")?;
    write(root, "__custom/bell.disabled", "")?;
    let custom = Resolver::new("__custom").with_search_paths([root]);

    assert_eq!(custom.lookup(Event::BellTerminal)?, Lookup::Disabled);
    assert_eq!(custom.lookup(Event::GameOverLoser)?, Lookup::NotFound);

    Ok(())
}

#[test]
fn lookup_rejects_invalid_names_and_traversal() {
    for theme in ["", "bad name", "a,b", ".", "..", "a/b", "/tmp", "café"] {
        assert!(matches!(
            Resolver::new(theme).theme(),
            Err(Error::InvalidTheme(_))
        ));
    }
    for locale in ["../escape", "/tmp", "..@latin", ".._US"] {
        assert!(matches!(
            Resolver::default().with_locale(locale).lookup("bell"),
            Err(Error::InvalidLocale(_))
        ));
    }
    assert!(matches!(
        Resolver::default().lookup("../bell"),
        Err(Error::InvalidName(_))
    ));
}

#[test]
fn absent_theme_falls_back_but_a_broken_index_is_reported() -> TestResult {
    let temp = tempdir()?;
    let root = temp.path();
    let resolver = resolver(root);
    index(root, "freedesktop", "")?;
    write(root, "freedesktop/stereo/bell.oga", "")?;
    assert_eq!(
        resolver.lookup("bell")?,
        Lookup::Found(root.join("freedesktop/stereo/bell.oga"))
    );
    write(
        root,
        "Forest/index.theme",
        "[Sound Theme]\nName=MissingDirectories",
    )?;

    assert!(
        matches!(resolver.lookup("bell"), Err(Error::Metadata(path, _)) if path == root.join("Forest/index.theme"))
    );

    Ok(())
}

#[test]
fn non_directory_roots_and_non_file_candidates_are_skipped() -> TestResult {
    let temp = tempdir()?;
    let root = temp.path();
    let file = root.join("ordinary-file");
    fs::write(&file, "")?;
    let resolver = resolver(root).with_search_paths([file.as_path(), root]);
    index(root, "Forest", "")?;
    fs::create_dir_all(root.join("Forest/stereo/bell.disabled"))?;
    write(root, "Forest/stereo/bell.wav", "")?;
    assert_eq!(
        resolver.lookup("bell")?,
        Lookup::Found(root.join("Forest/stereo/bell.wav"))
    );

    Ok(())
}
