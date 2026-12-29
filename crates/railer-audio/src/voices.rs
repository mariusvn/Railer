//! Sounds being played, and the places they come from.

use std::time::Duration;

use glam::DVec3;
use kira::effect::filter::{FilterBuilder, FilterHandle};
use kira::listener::ListenerId;
use kira::sound::static_sound::{StaticSoundData, StaticSoundHandle};
use kira::track::{SpatialTrackBuilder, SpatialTrackHandle, TrackHandle};
use kira::{Easing, StartTime, Tween};

use super::acoustics::air_cutoff;
use super::sounds_file::SILENCE_DECIBELS;

/// Changes reach the ear over this time, longer than a frame: no click, no staircase.
pub const FOLLOW: Tween = Tween {
    start_time: StartTime::Immediate,
    duration: Duration::from_millis(30),
    easing: Easing::Linear,
};
const FADE_OUT: Tween = Tween {
    duration: Duration::from_millis(80),
    ..FOLLOW
};
const LARGEST_VOICE_COUNT: usize = 64;

/// What kira expects: it treats -60 dB as silence, and cannot interpolate from minus infinity.
pub fn decibels(amplitude: f64) -> f32 {
    (20.0 * amplitude.log10()).max(SILENCE_DECIBELS) as f32
}

/// A loop that only runs while it can be heard. It fades out when dropped.
#[derive(Default)]
pub struct LoopVoice {
    handle: Option<StaticSoundHandle>,
}

impl LoopVoice {
    /// `start_share` is where the loop starts, from 0 to 1: the same file played from several places
    /// at once must not be heard in unison.
    pub fn update(
        &mut self,
        sound: &StaticSoundData,
        amplitude: f64,
        pitch: f64,
        start_share: f64,
        play: impl FnOnce(StaticSoundData) -> Option<StaticSoundHandle>,
    ) {
        let volume = decibels(amplitude);
        if f64::from(volume) <= SILENCE_DECIBELS {
            self.fade_out();
            return;
        }
        if self.handle.is_none() {
            let start_seconds = start_share.fract() * sound.duration().as_secs_f64();
            self.handle = play(
                sound
                    .loop_region(0.0..)
                    .start_position(start_seconds)
                    .volume(SILENCE_DECIBELS as f32)
                    .playback_rate(pitch),
            );
        }
        if let Some(handle) = &mut self.handle {
            handle.set_volume(volume, FOLLOW);
            handle.set_playback_rate(pitch, FOLLOW);
        }
    }

    fn fade_out(&mut self) {
        if let Some(mut handle) = self.handle.take() {
            handle.stop(FADE_OUT);
        }
    }
}

impl Drop for LoopVoice {
    fn drop(&mut self) {
        self.fade_out();
    }
}

/// A place in space with its loops, one voice for each loop of the sound set.
pub struct Emitter {
    pub voices: Vec<LoopVoice>,
    pub track: SpatialTrackHandle,
    air_filter: FilterHandle,
    pub start_share: f64,
}

impl Emitter {
    pub fn new(
        parent: &mut TrackHandle,
        listener: ListenerId,
        relative_position: DVec3,
        loop_count: usize,
        start_share: f64,
    ) -> Option<Self> {
        let (track, air_filter) =
            add_spatial_track(parent, listener, relative_position, LARGEST_VOICE_COUNT)?;
        Some(Self {
            voices: std::iter::repeat_with(LoopVoice::default)
                .take(loop_count)
                .collect(),
            track,
            air_filter,
            start_share,
        })
    }

    pub fn move_to(&mut self, relative_position: DVec3) {
        self.track
            .set_position(relative_position.as_vec3().to_array(), FOLLOW);
        self.air_filter
            .set_cutoff(air_cutoff(relative_position.length()), FOLLOW);
    }
}

/// The track disappears by itself once the sound is over.
pub fn play_once(
    parent: &mut TrackHandle,
    listener: ListenerId,
    relative_position: DVec3,
    sound: StaticSoundData,
) {
    if let Some((mut track, _)) = add_spatial_track(parent, listener, relative_position, 1) {
        // The track is new and has room for one sound.
        let _ = track.play(sound);
    }
}

/// Missing when too many sounds are already playing. Kira only pans: the attenuation is ours.
fn add_spatial_track(
    parent: &mut TrackHandle,
    listener: ListenerId,
    relative_position: DVec3,
    sound_capacity: usize,
) -> Option<(SpatialTrackHandle, FilterHandle)> {
    let mut builder = SpatialTrackBuilder::new()
        .attenuation_function(None::<Easing>)
        .sub_track_capacity(1)
        .sound_capacity(sound_capacity)
        .persist_until_sounds_finish(true);
    let air_filter =
        builder.add_effect(FilterBuilder::new().cutoff(air_cutoff(relative_position.length())));
    let track = parent
        .add_spatial_sub_track(listener, relative_position.as_vec3().to_array(), builder)
        .ok()?;
    Some((track, air_filter))
}
