//! Play overlapping sounds through a shared audio output. A [`Player`] owns
//! the output, and each [`Playback`] handle controls one sound.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::{fmt, fs::File, path::Path, time::Duration};

use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Source, mixer::Mixer};

use crate::{Error, Lookup, Resolver};

/// A reusable connection to the audio output. Events can overlap.
///
/// ```no_run
/// use xdg_sound_theme::{Event, Lookup, Player, Resolver};
///
/// let resolver = Resolver::default();
/// let player = Player::open()?;
/// player.set_volume(0.5)?;
/// if let Lookup::Found(sound) = player.play(&resolver, Event::BellTerminal)? {
///     sound.wait();
/// }
/// # Ok::<(), xdg_sound_theme::Error>(())
/// ```
#[derive(Debug)]
pub struct Player {
    output: MixerDeviceSink,
    volume: MasterVolume,
}

// Each source retains the same gain, even after its handle is detached.
// No other state is published with the value, so relaxed access suffices.
#[derive(Clone, Debug)]
struct MasterVolume(Arc<AtomicU32>);

impl Default for MasterVolume {
    fn default() -> Self {
        Self(Arc::new(AtomicU32::new(1.0_f32.to_bits())))
    }
}

impl MasterVolume {
    fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }

    fn set(&self, volume: f32) -> Result<(), Error> {
        check_volume(volume)?;
        self.0.store(volume.to_bits(), Ordering::Relaxed);
        Ok(())
    }
}

fn check_volume(volume: f32) -> Result<(), Error> {
    if (0.0..=1.0).contains(&volume) {
        Ok(())
    } else {
        Err(Error::InvalidVolume(volume))
    }
}

impl Player {
    /// Opens the system's default audio output.
    ///
    /// # Errors
    /// Returns [`Error::Output`] if no audio stream can be opened.
    pub fn open() -> Result<Self, Error> {
        let mut output = DeviceSinkBuilder::open_default_sink()?;
        output.log_on_drop(false);
        Ok(Self {
            output,
            volume: MasterVolume::default(),
        })
    }

    /// Returns the player's linear gain, initially 1.0.
    #[must_use]
    pub fn volume(&self) -> f32 {
        self.volume.get()
    }

    /// Sets the linear gain for current, detached and future sounds on this
    /// player. 0.0 mutes the player and 1.0 preserves the original level.
    /// Already buffered audio may still play at the old level.
    ///
    /// # Errors
    /// Returns [`Error::InvalidVolume`] for values outside `0.0..=1.0` or NaN.
    pub fn set_volume(&self, volume: f32) -> Result<(), Error> {
        self.volume.set(volume)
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
        self.play_with_volume(resolver, name, 1.0)
    }

    /// Like [`Self::play`], with a per-sound gain applied from the first sample.
    /// The gain multiplies [`Self::volume`] without affecting overlapping sounds.
    ///
    /// # Errors
    /// Returns lookup errors. For a found sound, returns [`Error::InvalidVolume`]
    /// for values outside `0.0..=1.0` or NaN, or an error starting playback.
    pub fn play_with_volume(
        &self,
        resolver: &Resolver,
        name: impl AsRef<str>,
        volume: f32,
    ) -> Result<Lookup<Playback<'_>>, Error> {
        match resolver.lookup(name)? {
            Lookup::Found(path) => self.play_file_with_volume(path, volume).map(Lookup::Found),
            Lookup::Disabled => Ok(Lookup::Disabled),
            Lookup::NotFound => Ok(Lookup::NotFound),
        }
    }

    /// Plays a resolved WAV/PCM or Ogg/Vorbis file without a second lookup.
    ///
    /// # Errors
    /// Returns an error if the file cannot be opened or the decoder cannot start.
    pub fn play_file(&self, path: impl AsRef<Path>) -> Result<Playback<'_>, Error> {
        self.play_file_with_volume(path, 1.0)
    }

    /// Like [`Self::play_file`], with a per-sound gain applied from the first sample.
    ///
    /// # Errors
    /// Returns [`Error::InvalidVolume`] for values outside `0.0..=1.0` or NaN,
    /// or an error if the file cannot be opened or decoded.
    pub fn play_file_with_volume(
        &self,
        path: impl AsRef<Path>,
        volume: f32,
    ) -> Result<Playback<'_>, Error> {
        start(
            self.output.mixer(),
            path.as_ref(),
            self.volume.clone(),
            volume,
        )
    }
}

fn start<'a>(
    mixer: &'a Mixer,
    path: &Path,
    master: MasterVolume,
    volume: f32,
) -> Result<Playback<'a>, Error> {
    check_volume(volume)?;
    let file = File::open(path).map_err(|e| Error::Io(path.into(), e))?;
    let source = Decoder::try_from(file).map_err(|e| Error::Decode(path.into(), e))?;
    let track = rodio::Player::connect_new(mixer);
    track.set_volume(rodio::Float::from(volume));
    // Match rodio's control interval. Apply the initial gain before the
    // first sample, including for events shorter than one interval.
    track.append(
        source
            .amplify(rodio::Float::from(master.get()))
            .periodic_access(Duration::from_millis(5), move |amp| {
                amp.set_factor(rodio::Float::from(master.get()));
            }),
    );
    Ok(Playback {
        track,
        _output: mixer,
    })
}

/// Control over one playing sound. Dropping the handle stops this sound.
#[must_use = "dropping the handle stops playback; call wait or detach to let it finish"]
pub struct Playback<'a> {
    track: rodio::Player,
    _output: &'a Mixer,
}

impl fmt::Debug for Playback<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Playback")
            .field("finished", &self.is_finished())
            .finish_non_exhaustive()
    }
}

impl Playback<'_> {
    /// Returns this sound's linear gain before the player gain.
    #[must_use]
    pub fn volume(&self) -> rodio::Float {
        self.track.volume()
    }

    /// Changes only this sound's gain. It multiplies [`Player::volume`].
    /// Use [`Player::play_with_volume`] to set the initial gain.
    ///
    /// # Errors
    /// Returns [`Error::InvalidVolume`] for values outside `0.0..=1.0` or NaN.
    pub fn set_volume(&self, volume: f32) -> Result<(), Error> {
        check_volume(volume)?;
        self.track.set_volume(rodio::Float::from(volume));
        Ok(())
    }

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
            let track = start(&input, &fixtures.join(file), MasterVolume::default(), 1.0)?;
            let samples: Vec<_> = output.take(48_000).collect();

            assert!(track.is_finished(), "{file} did not finish");
            assert!(samples.iter().all(|s| s.is_finite()));
            assert!(samples.iter().any(|s| s.abs() > 0.05), "{file} was silent");
        }

        Ok(())
    }

    #[test]
    fn gains_multiply_and_detached_sounds_follow_the_player()
    -> Result<(), Box<dyn std::error::Error>> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mono.wav");
        let rate = SampleRate::try_from(8000)?;
        let (reference, original) = mixer(ChannelCount::MIN, rate);
        let _full = start(&reference, &path, MasterVolume::default(), 1.0)?;
        let (input, mut output) = mixer(ChannelCount::MIN, rate);
        let master = MasterVolume::default();
        master.set(0.5)?;
        let sound = start(&input, &path, master.clone(), 0.25)?;
        sound.detach();

        // Mute before the next control update at 5 ms (40 samples).
        let mut samples: Vec<_> = output.by_ref().take(32).collect();
        master.set(0.0)?;
        samples.extend(output.take(48));

        let expected: Vec<_> = original.take(40).map(|s| s * 0.125).collect();

        assert_eq!(samples.len(), 80);
        assert_eq!(samples[..40], expected);
        assert!(samples[40..].iter().all(|s| *s == 0.0));

        Ok(())
    }

    #[test]
    fn changing_one_gain_leaves_the_other_sound_audible() -> Result<(), Box<dyn std::error::Error>>
    {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mono.wav");
        let rate = SampleRate::try_from(8000)?;
        let (reference, original) = mixer(ChannelCount::MIN, rate);
        let _full = start(&reference, &path, MasterVolume::default(), 1.0)?;
        let (input, mut output) = mixer(ChannelCount::MIN, rate);
        let master = MasterVolume::default();
        let sound = start(&input, &path, master.clone(), 0.5)?;
        let _other = start(&input, &path, master, 0.5)?;
        let mut samples: Vec<_> = output.by_ref().take(32).collect();

        sound.set_volume(0.0)?;
        samples.extend(output.take(48));

        let expected: Vec<_> = original
            .take(80)
            .enumerate()
            .map(|(i, sample)| if i < 40 { sample } else { sample * 0.5 })
            .collect();

        assert_eq!(samples, expected);

        Ok(())
    }

    #[test]
    fn invalid_gains_leave_both_levels_unchanged() -> Result<(), Box<dyn std::error::Error>> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tone.oga");
        let (input, _output) = mixer(ChannelCount::MIN, SampleRate::try_from(8000)?);
        let master = MasterVolume::default();
        let sound = start(&input, &path, master.clone(), 1.0)?;
        for bad in [-0.01, 1.01, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(matches!(master.set(bad), Err(Error::InvalidVolume(_))));
            assert!(matches!(
                start(&input, &path, master.clone(), bad),
                Err(Error::InvalidVolume(_))
            ));
            assert!(matches!(
                sound.set_volume(bad),
                Err(Error::InvalidVolume(_))
            ));
        }

        assert_eq!(master.get().to_bits(), 1.0_f32.to_bits());
        assert_eq!(
            sound.volume().to_bits(),
            rodio::Float::from(1.0_f32).to_bits()
        );

        Ok(())
    }

    #[test]
    fn missing_and_corrupt_audio_have_distinct_errors() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("broken.wav");
        let (input, _output) = mixer(ChannelCount::MIN, SampleRate::try_from(8000)?);

        let volume = MasterVolume::default();
        assert!(
            matches!(start(&input, &path, volume.clone(), 1.0), Err(Error::Io(p, _)) if p == path)
        );

        std::fs::write(&path, "broken")?;

        assert!(matches!(start(&input, &path, volume, 1.0), Err(Error::Decode(p, _)) if p == path));

        Ok(())
    }
}
