//! Play an event with optional theme and linear gain arguments.

use std::env;
use xdg_sound_theme::{Lookup, Player, Resolver};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let event = args.next().unwrap_or_else(|| "bell-terminal".into());
    let resolver = match args.next().as_deref() {
        None | Some("-") => Resolver::from_desktop()?,
        Some(theme) => Resolver::new(theme),
    };
    let volume = args.next().map(|v| v.parse()).transpose()?.unwrap_or(1.0);
    match resolver.lookup(&event)? {
        Lookup::Found(path) => {
            println!("{}", path.display());
            let player = Player::open()?;
            player.set_volume(volume)?;
            player.play_file(path)?.wait();
        }
        Lookup::Disabled => println!("{event} is disabled"),
        Lookup::NotFound => println!("No sound found for {event}"),
    }

    Ok(())
}
