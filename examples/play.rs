//! Play one event from an installed theme.

use std::env;
use xdg_sound_theme::{Error, Lookup, Player, Resolver};

fn main() -> Result<(), Error> {
    let mut args = env::args().skip(1);
    let event = args.next().unwrap_or_else(|| "bell-terminal".into());
    let theme = args.next().unwrap_or_else(|| "freedesktop".into());
    match Resolver::new(theme).lookup(&event)? {
        Lookup::Found(path) => {
            println!("{}", path.display());
            let player = Player::open()?;
            player.play_file(path)?.wait();
        }
        Lookup::Disabled => println!("{event} is disabled"),
        Lookup::NotFound => println!("No sound found for {event}"),
    }

    Ok(())
}
