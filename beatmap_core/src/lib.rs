
pub mod spline;
pub mod math;
pub mod beatmap;
pub mod lightshow;
pub mod paths;

use std::fmt::{Debug, Formatter};
use std::ops::{Deref, DerefMut};
use beatmap_core_proc::hex;
use bs_mapping_data::BpmRegion;
use beatmap::{Arc, BombNote, ChainNote, ColorNote, Obstacle};
use glam::{Vec3, Vec4, FloatExt, UVec4, Mat4};
use tracks_rs::prelude::*;

use tracks_rs::animation::timeline_coroutine_manager::TimelineCoroutineManager;
use tracks_rs::animation::tracks_holder::{TrackKey, TracksHolder};

pub use tracks_rs;
use tracks_rs::base_value::BaseValue;
pub use beatmap_core_proc as proc;
use bs_mapping_data::animation::PlayerObjectTarget;
use tracks_rs::animation::track::Track;
use crate::beatmap::TrackList;
use crate::paths::{Now, Path, Point, TimeSpan, Timed};

pub struct BeatmapController<ObjectSource> {
    pub runtime_data: RuntimeData,
    pub color_notes: Vec<ColorNote<ObjectSource>>,
    pub bomb_notes: Vec<BombNote<ObjectSource>>,
    pub obstacles: Vec<Obstacle<ObjectSource>>,
    pub chain_notes: Vec<ChainNote<ObjectSource>>,
    pub arcs: Vec<Arc<ObjectSource>>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TrackParentPoint {
    pub parent: Option<TrackKey>,
    pub wp_stays: bool,
}
timed!(point TrackParentPoint: Option<TrackKey>);
impl Point for TrackParentPoint {
    fn interpolate(&self, _next: &Self, _span: TimeSpan, _runtime_data: &RuntimeData) -> Self::State {
        self.parent
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PlayerTrackParentPoint {
    pub parent: Option<TrackKey>,
}
timed!(point PlayerTrackParentPoint: Option<TrackKey>);
impl Point for PlayerTrackParentPoint {
    fn interpolate(&self, _next: &Self, _span: TimeSpan, _runtime_data: &RuntimeData) -> Self::State {
        self.parent
    }
}

/// Represents a concrete instant in time.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct SongTimeInstant {
    beat: Option<f32>,
    second: Option<f32>,
}

/// Represents a span of time in either beats oor seconds.
/// this can only be beats OR seconds because bpm regions
/// means the same length in seconds can be different
/// lengths in beats at different times in the song.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum SongTimeDelta {
    Beats(f32),
    Seconds(f32),
}

impl SongTimeInstant {
    pub fn from_beat(beat: f32) -> Self {
        Self {
            beat: Some(beat),
            second: None,
        }
    }
    pub fn from_second(second: f32) -> Self {
        Self {
            beat: None,
            second: Some(second),
        }
    }
    pub fn get_beat(&mut self, rt: &RuntimeData) -> f32 {
        if let Some(b) = self.beat {
            b
        } else {
            let b = self.beat.get_or_insert(0.);
            *b = rt.seconds_to_beat(self.second.unwrap());
            *b
        }
    }
    pub fn get_second(&mut self, rt: &RuntimeData) -> f32 {
        if let Some(s) = self.second {
            s
        } else {
            let s = self.second.get_or_insert(0.);
            *s = rt.beat_to_seconds(self.beat.unwrap());
            *s
        }
    }
    pub fn into_beat(self, rt: &RuntimeData) -> f32 {
        if let Some(b) = self.beat {
            b
        } else {
            rt.seconds_to_beat(self.second.unwrap())
        }
    }
    pub fn into_second(self, rt: &RuntimeData) -> f32 {
        if let Some(s) = self.second {
            s
        } else {
            rt.beat_to_seconds(self.beat.unwrap())
        }
    }
    pub fn beat(&self) -> Option<f32> {
        self.beat
    }
    pub fn second(&self) -> Option<f32> {
        self.second
    }
    pub fn offset(&self, delta: SongTimeDelta, rt: &RuntimeData) -> Self {
        match delta {
            SongTimeDelta::Beats(b) => {
                let beat = self.beat.unwrap_or_else(|| rt.seconds_to_beat(self.second.unwrap()));
                let new_beat = beat + b;
                Self {
                    beat: Some(new_beat),
                    second: None,
                }
            }
            SongTimeDelta::Seconds(s) => {
                let second = self.second.unwrap_or_else(|| rt.beat_to_seconds(self.beat.unwrap()));
                let new_second = second + s;
                Self {
                    beat: None,
                    second: Some(new_second),
                }
            }
        }
    }
}

impl AsMut<Self> for SongTimeInstant {
    fn as_mut(&mut self) -> &mut Self {
        self
    }
}

impl SongTimeDelta {
    pub fn from_beats(beats: f32) -> Self {
        Self::Beats(beats)
    }
    pub fn from_seconds(seconds: f32) -> Self {
        Self::Seconds(seconds)
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct NoteJumpTimings {
    pub njs: f32,
    pub hjd: f32,
    pub reaction_time: f32,
}

#[derive(Clone, Debug, Default)]
pub struct FastTracksHolder {
    names: ahash::HashMap<String, TrackKey>,
    inner: TracksHolder,
}

impl FastTracksHolder {
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }
    pub fn get_or_add_named(&mut self, name: &str) -> TrackKey {
        match self.get_track_key(name) {
            Some(k) => k,
            None => {
                let mut t = Track::default();
                t.name = name.to_string();
                self.add_track(t)
            }
        }
    }
    pub fn add_track(&mut self, track: Track) -> TrackKey {
        match self.names.get(&track.name) {
            Some(k) => *k,
            None => {
                let name = track.name.to_string();
                let k = self.inner.add_track(track);
                self.names.insert(name, k);
                k
            }
        }
    }
    pub fn get_track_key(&self, name: &str) -> Option<TrackKey> {
        self.names.get(name).copied()
    }
}

impl Deref for FastTracksHolder {
    type Target = TracksHolder;
    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}
impl DerefMut for FastTracksHolder {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

#[derive(Clone)]
pub struct RuntimeData {
    pub njs: f32,
    pub bpm: f32,
    pub spawn_offset: f32,
    pub color_scheme: ColorScheme,
    pub bpm_regions: Vec<BpmRegion>,
    pub sample_count: usize,
    pub sample_rate: u32,
    pub base_provider_context: BaseProviderContext,
    pub timeline_coroutine_manager: TimelineCoroutineManager,
    pub tracks_holder: FastTracksHolder,
    pub player_tracks: ahash::HashMap<PlayerObjectTarget, Path<Timed<PlayerTrackParentPoint>>>,
    pub track_parents: ahash::HashMap<TrackKey, Path<Timed<TrackParentPoint>>>
}
impl std::fmt::Debug for RuntimeData {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RuntimeData")
            .field("njs", &self.njs)
            .field("spawn_offset", &self.spawn_offset)
            .field("bpm", &self.bpm)
            .field("color_scheme", &self.color_scheme)
            .field("bpm_regions", &self.bpm_regions)
            .field("tracks_holder", &self.tracks_holder)
            .field("track_parents", &self.track_parents)
            .finish_non_exhaustive()

    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TimeUnit {
    Beat(f32),
    Seconds(f32),
    Sample(usize),
}

impl RuntimeData {
    pub fn new(
        njs: f32,
        bpm: f32,
        spawn_offset: f32,
        bpm_regions: Vec<BpmRegion>,
        sample_count: usize,
        sample_rate: u32,
    ) -> Self {
        Self {
            njs,
            bpm,
            spawn_offset,
            color_scheme: Default::default(),
            bpm_regions,
            sample_count,
            sample_rate,
            base_provider_context: BaseProviderContext::default(),
            timeline_coroutine_manager: TimelineCoroutineManager::new(),
            tracks_holder: FastTracksHolder::new(),
            player_tracks: Default::default(),
            track_parents: Default::default(),
        }
    }

    pub fn base_jumps(&self) -> (f32, f32) {
        Self::calc_jumps(self.njs, self.bpm, self.spawn_offset)
    }

    pub fn jumps(&self, njs: f32, offset_override: Option<f32>) -> (f32, f32) {
        Self::calc_jumps(njs, self.bpm, offset_override.unwrap_or(self.spawn_offset))
    }
    
    pub fn timings(
        &self,
        custom_njs: Option<f32>,
        custom_njs_offset: Option<f32>,
    ) -> NoteJumpTimings {
        let mut njs = custom_njs.unwrap_or(self.njs);
        if njs == 0. { njs = 16. };
        let (_, jd) = self.jumps(njs, custom_njs_offset);

        let hjd = jd / 2.;
        let reaction_time = hjd / njs;

        NoteJumpTimings {
            njs,
            hjd,
            reaction_time,
        }
    }

    pub fn spawn_times_seconds(
        &self,
        mut obj_time: impl AsMut<SongTimeInstant>,
        duration: SongTimeDelta,
        reaction_time: f32,
    ) -> (f32, f32) {
        let obj_time = obj_time.as_mut();

        let obj_time_seconds = obj_time.get_second(self);
        let dur_seconds = match duration {
            SongTimeDelta::Seconds(s) => s,
            SongTimeDelta::Beats(_) => {
                let end_time = obj_time.offset(duration, self);
                end_time.into_second(self) - obj_time_seconds
            }
        };

        let spawn = obj_time_seconds - reaction_time;
        let despawn = obj_time_seconds + dur_seconds + reaction_time;

        (spawn, despawn)
    }

    pub fn seconds_to_beat(&self, seconds: f32) -> f32 {
        let sample = seconds as f64 * self.sample_rate as f64;
        for BpmRegion {
            start_sample,
            end_sample,
            start_beat,
            end_beat,
        } in self.bpm_regions.iter()
        {
            if (*start_sample..=*end_sample).contains(&(sample as usize)) {
                let x = f64::inverse_lerp(*start_sample as f64, *end_sample as f64, sample);
                return f64::lerp(*start_beat, *end_beat, x) as f32;
            }
        }
        (seconds as f64 / (60. / self.bpm as f64)) as f32
    }

    pub fn beat_to_seconds(&self, beat: f32) -> f32 {
        let sample = self.beat_to_sample(beat as f64);
        (sample as f64 / self.sample_rate as f64) as f32
    }

    fn beat_to_sample(&self, beat: f64) -> usize {
        for BpmRegion {
            start_sample,
            end_sample,
            start_beat,
            end_beat,
        } in self.bpm_regions.iter()
        {
            if (*start_beat..=*end_beat).contains(&beat) {
                let x = f64::inverse_lerp(*start_beat, *end_beat, beat);
                return f64::lerp(*start_sample as f64, *end_sample as f64, x) as usize;
            }
        }
        let s = beat * (60. / self.bpm as f64);
        (s * self.sample_rate as f64) as usize
    }

    pub fn bpm(&self, time: TimeUnit) -> f32 {
        let time_samples = match time {
            TimeUnit::Sample(s) => s,
            TimeUnit::Seconds(s) => (s * self.sample_rate as f32) as usize,
            TimeUnit::Beat(b) => self.beat_to_sample(b as f64),
        };

        for BpmRegion {
            start_sample,
            end_sample,
            start_beat,
            end_beat,
        } in self.bpm_regions.iter()
        {
            if (*start_sample..=*end_sample).contains(&time_samples) {
                let seconds = (*end_sample - *start_sample) as f32 / self.sample_rate as f32;
                let beats = *end_beat - *start_beat;
                return (beats / seconds as f64 * 60.) as f32;
            }
        }
        self.bpm
    }

    fn calc_jumps(njs: f32, bpm: f32, spawn_offset: f32) -> (f32, f32) {
        let mut hjd = 4.;
        let spb = 60. / bpm;

        let n2 = njs * spb;
        let mut n3 = n2 * hjd;
        while n3 > 17.999 {
            hjd /= 2.;
            n3 = n2 * hjd;
        }

        hjd += spawn_offset;
        if hjd < 0.25 {
            hjd = 0.25;
        }

        let jd = hjd * 2. * spb * njs;

        (hjd, jd)
    }

    pub fn beat_to_pos_simple(&self, current_beat: f32, target_beat: f32) -> f32 {
        let bps = self.bpm / 60.;
        let delta_b = target_beat - current_beat;
        let delta_s = delta_b / bps;
        delta_s * self.njs
    }

    pub fn get_player_track_matrix(&self, now: Now, part: &PlayerObjectTarget) -> Option<Mat4> {
        let parent_path = self.player_tracks.get(part)?;
        let track_id = parent_path.animate(now, self)?;
        let track = self.tracks_holder.get_track(track_id)?;
        let mut m = Mat4::IDENTITY;
        if let Some(BaseValue::Vector3(pos)) = track.properties.position.get_value() {
            m *= Mat4::from_translation(pos);
        }
        if let Some(BaseValue::Quaternion(rot)) = track.properties.rotation.get_value() {
            m *= Mat4::from_quat(rot);
        }
        if let Some(BaseValue::Vector3(pos)) = track.properties.offset_position.get_value() {
            m *= Mat4::from_translation(pos)
        }
        if let Some(BaseValue::Quaternion(rot)) = track.properties.local_rotation.get_value() {
            m *= Mat4::from_quat(rot);
        }
        if let Some(BaseValue::Vector3(pos)) = track.properties.local_position.get_value() {
            m *= Mat4::from_translation(pos)
        }
        if let Some(BaseValue::Vector3(scale)) = track.properties.scale.get_value() {
            m *= Mat4::from_scale(scale);
        }

        Some(m)
    }

    pub fn get_parent_track_matrix(&self, now: Now, lifetime: f32, this_id: TrackKey) -> Option<Mat4> {
        let parent_path = self.track_parents.get(&this_id)?;
        let parent_id = parent_path.animate(now, self)?;
        let mut m = self.get_parent_track_matrix(now, lifetime, parent_id).unwrap_or_default();
        let parent_track = self.tracks_holder.get_track(parent_id)?;
        let track = TrackList::from_tracks(vec![parent_track]);

        if let Some(pos) = track.get_position(lifetime, &self.base_provider_context) {
            m *= Mat4::from_translation(pos);
        }
        if let Some(rotation) = track.get_rotation(lifetime, &self.base_provider_context) {
            m *= Mat4::from_quat(rotation);
        }
        if let Some(pos) = track.get_offset_position(lifetime, &self.base_provider_context) {
            m *= Mat4::from_translation(pos);
        }
        if let Some(local_rotation) = track.get_local_rotation(lifetime, &self.base_provider_context) {
            m *= Mat4::from_quat(local_rotation);
        }
        if let Some(local_position) = track.get_local_position(lifetime, &self.base_provider_context) {
            m *= Mat4::from_translation(local_position);
        }
        if let Some(scale) = track.get_scale(lifetime, &self.base_provider_context) {
            m *= Mat4::from_scale(scale);
        }

        Some(m)
    }

}

pub const HEAD_POS: Vec3 = Vec3::new(0., 1.62, 0.);

#[derive(Clone, Debug, PartialEq)]
pub struct LightColors {
    pub primary: Vec4,
    pub secondary: Vec4,
    pub white: Vec4,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ColorScheme {
    pub left_note: Vec4,
    pub right_note: Vec4,
    pub obstacle: Vec4,
    pub lights: LightColors,
    pub boost: LightColors,
}

impl Default for ColorScheme {
    fn default() -> Self {
        Self {
            left_note: hex!(#BF2F2F),
            right_note: hex!(#1F63A7),
            obstacle: hex!(#FF2F2F),
            lights: LightColors {
                primary: hex!(#BF2F2F),
                secondary: hex!(#1F63A7),
                white: hex!(#FFFFFF),
            },
            boost: LightColors {
                primary: hex!(#BF2F2F),
                secondary: hex!(#1F63A7),
                white: hex!(#FFFFFF),
            },
        }
    }
}


pub trait UnityRandomType {
    fn next(u: &mut UnityRandom) -> Self;
    fn range(u: &mut UnityRandom, a: Self, b: Self) -> Self;
}

/// Cloning this will not reset the random state, both UnityRandoms will produce identical values
#[derive(Clone, Debug)]
pub struct UnityRandom {
    state: UVec4,
}

impl UnityRandom {
    pub fn new(seed: u32) -> Self {
        let state = UVec4::new(
            seed,
            362436069,
            521288629,
            88675123,
        );
        let mut s = Self { state };

        for _ in 0..16 {
            s.next::<u32>();
        }

        s
    }

    #[allow(clippy::should_implement_trait)]
    pub fn next<T: UnityRandomType>(&mut self) -> T {
        T::next(self)
    }

    pub fn range<T: UnityRandomType>(&mut self, a: T, b: T) -> T {
        T::range(self, a, b)
    }

    pub fn shuffle<T>(&mut self, mut list: Vec<T>) -> Vec<T> {
        let mut out = Vec::with_capacity(list.len());
        for _ in 0..list.len() {
            let next = self.range(0, list.len() as u32);
            out.push(list.remove(next as usize));
        }
        out
    }

}

impl UnityRandomType for u32 {
    fn next(u: &mut UnityRandom) -> Self {
        let [x, y, z, w] = u.state.to_array();
        let t = x ^ (x << 11);
        u.state = UVec4::new(
            y,
            z,
            w,
            w ^ (w >> 19) ^ t ^ (t >> 8),
        );
        u.state.w
    }

    fn range(u: &mut UnityRandom, a: Self, b: Self) -> Self {
        if a >= b { return a };
        let t = Self::next(u);
        let range = b - a;
        a + (t % range)
    }
}

impl UnityRandomType for f32 {
    fn next(u: &mut UnityRandom) -> Self {
        (u.next::<u32>() & 0xFFFFFF) as f32 / 0x1_000_000 as f32
    }

    fn range(u: &mut UnityRandom, a: Self, b: Self) -> Self {
        a + (b - a) * Self::next(u)
    }
}

pub trait PseudoRandomType {
    fn rand(self) -> u32;
}

pub fn pseudo_random(r: impl PseudoRandomType) -> f32 {
    (r.rand() & 0xFFFFFF) as f32 / 0x1000000 as f32
}

fn mix(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846ca68b);
    x ^= x >> 16;
    x
}

impl PseudoRandomType for u32 {
    fn rand(self) -> u32 {
        mix(self)
    }
}
impl PseudoRandomType for f32 {
    fn rand(self) -> u32 {
        let u = self.to_bits();
        u.rand()
    }
}

macro_rules! pseudo_tuple {
    ($($v:tt, $n:tt),*) => {
        impl<$($v: PseudoRandomType),*> PseudoRandomType for ($($v),*) {
            fn rand(self) -> u32 {
                let mut h = 0x9E3779B9u32;
                $( h = mix(h.rotate_left(5) ^ self.$n.rand()); )*
                h
            }
        }
    };
}

pseudo_tuple!(A, 0, B, 1);
pseudo_tuple!(A, 0, B, 1, C, 2);
pseudo_tuple!(A, 0, B, 1, C, 2, D, 3);
pseudo_tuple!(A, 0, B, 1, C, 2, D, 3, E, 4);



