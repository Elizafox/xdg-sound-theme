use std::{fmt, fs::File, path::Path};

use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, mixer::Mixer};

use crate::{Error, Lookup, Resolver};

/// A reusable connection to the audio output. Events can overlap.
///
/// ```no_run
/// use xdg_sound_theme::{Event, Lookup, Player, Resolver};
///
/// let resolver = Resolver::default();
/// let player = Player::open()?;
/// if let Lookup::Found(sound) = player.play(&resolver, Event::BellTerminal)? {
///     sound.wait();
/// }
/// # Ok::<(), xdg_sound_theme::Error>(())
/// ```
#[derive(Debug)]
pub struct Player {
    output: MixerDeviceSink,
}

impl Player {
    /// Opens the system's default audio output.
    ///
    /// # Errors
    /// Returns [`Error::Output`] if no audio stream can be opened.
    pub fn open() -> Result<Self, Error> {
        let mut output = DeviceSinkBuilder::open_default_sink()?;
        output.log_on_drop(false);
        Ok(Self { output })
    }

    /// Resolves an event and starts playing it in the background if found.
    /// Keep the handle or call [`Playback::detach`] to let the sound finish.
    ///
    /// # Errors
    /// Returns lookup errors and errors opening or initializing the decoder.
    pub fn play(
        &self,
        resolver: &Resolver,
        name: impl AsRef<str>,
    ) -> Result<Lookup<Playback<'_>>, Error> {
        match resolver.lookup(name)? {
            Lookup::Found(path) => self.play_file(path).map(Lookup::Found),
            Lookup::Disabled => Ok(Lookup::Disabled),
            Lookup::NotFound => Ok(Lookup::NotFound),
        }
    }

    /// Plays a resolved WAV/PCM or Ogg/Vorbis file without a second lookup.
    ///
    /// # Errors
    /// Returns an error if the file cannot be opened or the decoder cannot start.
    pub fn play_file(&self, path: impl AsRef<Path>) -> Result<Playback<'_>, Error> {
        Ok(Playback {
            track: start(self.output.mixer(), path.as_ref())?,
            _output: self,
        })
    }
}

fn start(mixer: &Mixer, path: &Path) -> Result<rodio::Player, Error> {
    let file = File::open(path).map_err(|e| Error::Io(path.into(), e))?;
    let source = Decoder::try_from(file).map_err(|e| Error::Decode(path.into(), e))?;
    let track = rodio::Player::connect_new(mixer);
    track.append(source);
    Ok(track)
}

/// Control over one playing sound. Dropping the handle stops this sound.
#[must_use = "dropping the handle stops playback; call wait or detach to let it finish"]
pub struct Playback<'a> {
    track: rodio::Player,
    _output: &'a Player,
}

impl fmt::Debug for Playback<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Playback")
            .field("finished", &self.is_finished())
            .finish_non_exhaustive()
    }
}

impl Playback<'_> {
    /// Blocks until the audio mixer has consumed the sound.
    pub fn wait(self) {
        self.track.sleep_until_end();
    }

    /// Releases the handle and continues playing while the [`Player`] lives.
    pub fn detach(self) {
        self.track.detach();
    }

    /// Returns whether the sound has finished playing.
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.track.empty()
    }
}

#[cfg(test)]
mod tests {
    use rodio::{ChannelCount, SampleRate, mixer::mixer};

    use super::*;

    #[test]
    fn mixer_renders_pcm_and_vorbis_without_an_output_device()
    -> Result<(), Box<dyn std::error::Error>> {
        // Synthetic 440 Hz sine waves. WAV fixtures cover 8-bit mono at 8 kHz
        // and 16-bit stereo at 48 kHz. Vorbis is mono at 8 kHz.
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        for file in ["mono.wav", "stereo.wav", "tone.oga"] {
            let (input, output) = mixer(ChannelCount::try_from(2)?, SampleRate::try_from(48_000)?);
            let track = start(&input, &fixtures.join(file))?;
            let samples: Vec<_> = output.take(48_000).collect();

            assert!(track.empty(), "{file} did not finish");
            assert!(samples.iter().all(|s| s.is_finite()));
            assert!(samples.iter().any(|s| s.abs() > 0.05), "{file} was silent");
        }

        Ok(())
    }

    #[test]
    fn missing_and_corrupt_audio_have_distinct_errors() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("broken.wav");
        let (input, _output) = mixer(ChannelCount::MIN, SampleRate::try_from(8000)?);

        assert!(matches!(start(&input, &path), Err(Error::Io(p, _)) if p == path));

        std::fs::write(&path, "broken")?;

        assert!(matches!(start(&input, &path), Err(Error::Decode(p, _)) if p == path));

        Ok(())
    }
}
