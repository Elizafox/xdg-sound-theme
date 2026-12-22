# xdg-sound-theme

`xdg-sound-theme` is a Rust library for looking up and playing desktop event
sounds.

Give it an event like `bell-terminal` or `message-new-email`, and it finds the
matching sound in the user's theme.

The library follows the freedesktop.org
[Sound Theme](https://specifications.freedesktop.org/sound-theme/latest/) and
[Sound Naming](https://specifications.freedesktop.org/sound-naming/latest/)
specifications.

## Playing a sound

This example plays the terminal bell at half gain. It checks the user's
sound preferences before opening the audio device.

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

In a long-running application, keep the `Player` open so sounds can overlap.
Each call that starts a sound returns a `Playback` handle. Dropping the handle
stops the associated sound. If you want it to finish in the background, call
`sound.detach()` and keep the player alive.

You can try the same bell from the repository root with the bundled example.

```sh
cargo run --example play -- bell-terminal - 0.5
```

The `-` selects the desktop's theme. Replace it with a theme name such as
`freedesktop` to try a different one.

### Volume

Use `Player::set_volume` to adjust all sounds on a player, including detached
sounds and those you start later. Use `Playback::set_volume` to adjust just
one sound.

Both settings use linear gain from `0.0` (mute) to `1.0` (the default).
The gains multiply, so a player and a sound each set to `0.5` give a combined
gain of `0.25`. Invalid values return `Error::InvalidVolume` and leave the
previous setting unchanged.

For short alerts, you can set the gain from the first sample with
`player.play_with_volume(&resolver, event, 0.25)?` or, if you already have
the file path, `player.play_file_with_volume(path, 0.25)?`.

## Choosing a theme

`Resolver::from_desktop()` reads the active theme and whether the user has
enabled event sounds. Call it again to pick up changes. When event sounds
are off, both `Resolver::lookup` and `Player::play` return `Lookup::Disabled`.

To choose a theme independently of the desktop settings, use
`Resolver::new("ocean")` for a named theme or `Resolver::default()` for
`freedesktop`. You can check the selected theme's directory name with
`resolver.theme_name()`.

### Desktop settings

The resolver uses `XDG_CURRENT_DESKTOP` to decide where to look for settings.

- On KDE Plasma, it reads the `[Sounds]` section of `kdeglobals` and uses
  Plasma 6's default theme, `ocean`, if none is set.
- On GNOME and Unity, it runs `gsettings` from `PATH` to query
  `org.gnome.desktop.sound`.
- On other desktops, or if the GNOME command or schema is missing, it checks
  `gtk-4.0/settings.ini` and then `gtk-3.0/settings.ini`. If neither specifies
  a theme, it uses `freedesktop`.

For file-based settings, the resolver checks the user's XDG config directory
before the system config directories.

## Lookup and metadata

Use `Resolver::lookup` to find a sound without playing it. This example looks
up the new mail sound in the `ocean` theme and prints its path. If the sound
has a label, it prints the best match for Canadian French (`fr_CA`).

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

The resolver searches the selected theme, its parents, and finally
`freedesktop` before trying unthemed files. It checks the user's XDG data
directory before the system data directories. Each lookup reads the
filesystem and follows symlinks, so use trusted sound directories.

`SoundData::for_sound` reads the `.sound` file alongside a sound, if present.
For details about the theme itself, `resolver.theme()` reads the first
`index.theme` it finds for the selected theme. You can also parse UTF-8
strings into `Theme` and `SoundData`. The parser accepts themes that omit
`Comment`, as the freedesktop theme does.

### Event names

Both `Resolver::lookup` and `Player::play` accept an `Event` or a string,
including custom names like `x-myapp-chime`. `Event::ALL` lists all 125
standard events.

`Event::CompletionSuccess` uses the specification's spelling,
`completion-sucess`. For themes that use `completion-success`, pass
`"completion-success"` directly.

## Building

The default `playback` feature uses rodio to play PCM WAV and Ogg Vorbis
files. On Linux, you'll need pkg-config and the ALSA development headers.
The tests use a software mixer, so you can run them without an audio device.

If you only need lookup and metadata, set `default-features = false` in
your dependency declaration to build without the audio backend.

## License

This project is released into the public domain under [the Unlicense](UNLICENSE).
