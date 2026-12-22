# xdg-sound-theme

A rust library to resolve and play desktop event sounds using the
freedesktop.org
[Sound Theme](https://specifications.freedesktop.org/sound-theme/latest/) and
[Sound Naming](https://specifications.freedesktop.org/sound-naming/latest/)
specifications.

```rust
use xdg_sound_theme::{Event, Lookup, Player, Resolver};

fn main() -> Result<(), xdg_sound_theme::Error> {
    let resolver = Resolver::default();
    let player = Player::open()?;
    if let Lookup::Found(sound) = player.play(&resolver, Event::BellTerminal)? {
        sound.wait();
    }

    Ok(())
}
```

Keep the player open across events. Each sound can finish independently.
Dropping its handle stops it. Call `detach()` to keep playing in the background
while the player lives. For a quick test with an installed theme, run
`cargo run --example play -- dialog-error freedesktop`.

## Lookup and metadata

`Resolver::default()` selects `freedesktop`. Pass the desktop's selected theme
to `Resolver::new("ocean")` to override it. The resolver searches the user's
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
