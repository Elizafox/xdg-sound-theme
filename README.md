# xdg-sound-theme

A rust library to resolve and play desktop event sounds using the
freedesktop.org
[Sound Theme](https://specifications.freedesktop.org/sound-theme/latest/) and
[Sound Naming](https://specifications.freedesktop.org/sound-naming/latest/)
specifications.

```rust
use xdg_sound_theme::{Event, Lookup, Player, Resolver};

fn main() -> Result<(), xdg_sound_theme::Error> {
    let resolver = Resolver::from_desktop()?;
    if !resolver.event_sounds_enabled() {
        return Ok(());
    }
    let player = Player::open()?;
    player.set_volume(0.5)?;
    if let Lookup::Found(sound) = player.play(&resolver, Event::BellTerminal)? {
        sound.wait();
    }

    Ok(())
}
```

Keep the player open across events. Each sound can finish independently.
Dropping its handle stops it. Call `detach()` to keep playing in the background
while the player lives.

## Volume

`Player::set_volume` affects current, detached and future sounds on that
player. `Playback::set_volume` adjusts a single playing sound. Both use
linear gain from `0.0` (mute) to `1.0` (the default). The gains multiply.
For a short alert, use `player.play_with_volume(&resolver, event, 0.25)?`
or `player.play_file_with_volume(path, 0.25)?` to set the level from the
first sample. Invalid values return `Error::InvalidVolume` and leave the
previous level unchanged.

Try `cargo run --example play -- dialog-error - 0.5` for the desktop theme
or replace `-` with a theme name such as `freedesktop`.

## Desktop settings

`Resolver::from_desktop()?` reads the active sound theme and event sound
preference once. Call it again after the desktop settings change.
`theme_name()` returns the selected directory name. When event sounds are
off, both lookup and event playback return `Lookup::Disabled`.

- KDE Plasma uses `[Sounds]` in `kdeglobals`, with Plasma 6's default `ocean`.
- GNOME and Unity query `org.gnome.desktop.sound` using the `gsettings`
  executable on `PATH`.
- Other sessions and systems missing the GNOME command or schema use
  `gtk-4.0/settings.ini`, then `gtk-3.0/settings.ini`, with `freedesktop`
  as the fallback.

Session detection uses `XDG_CURRENT_DESKTOP`. Files are checked in the user
XDG config directory first, then the system config directories.

## Lookup and metadata

`Resolver::default()` selects `freedesktop`. `Resolver::new("ocean")` selects
a specific theme. Both skip desktop settings. The resolver searches the user's
XDG data directory first, then the system directories. It follows parent
themes, tries `freedesktop` last, then checks unthemed files. It reads the
filesystem on each call and follows symlinks, so use trusted theme directories.

```rust
use xdg_sound_theme::{Lookup, Resolver, SoundData};

fn main() -> Result<(), xdg_sound_theme::Error> {
    let resolver = Resolver::new("ocean").with_locale("fr_CA");
    match resolver.lookup("message-new-email")? {
        Lookup::Found(path) => {
            println!("{}", path.display());
            if let Some(label) = SoundData::for_sound(&path)?.and_then(|d| d.display_name) {
                println!("{}", label.get("fr_CA"));
            }
        }
        Lookup::Disabled => {} // Respect the user's choice to silence the event.
        Lookup::NotFound => eprintln!("No sound installed"),
    }

    Ok(())
}
```

Both APIs accept standard events and custom names such as `x-myapp-chime`.
`Event::ALL` lists all 125 standard names. `Event::CompletionSuccess` uses
the published spelling `completion-sucess`. To request the spelling used by
some themes, pass `"completion-success"` directly.

`Resolver::theme()` reads the selected theme's first `index.theme`. You can
also parse UTF-8 strings into `Theme` and `SoundData`. The reader accepts
themes without a `Comment`, including the installed freedesktop theme.

## Building

The default `playback` feature uses rodio for PCM WAV and Ogg Vorbis playback.
On Linux, install pkg-config and the ALSA development headers. Set
`default-features = false` in your dependency declaration for lookup and
metadata alone. The tests use a software mixer and require no audio device.

## License

This project is released into the public domain under [the Unlicense](UNLICENSE).
