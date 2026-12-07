use std::collections::Bound;
use std::marker::PhantomData;
use std::ops::RangeBounds;
use crate::beatmap::{GameObject, PrecomputedData, PRE_ROLL_SECONDS, POST_ROLL_SECONDS};
use crate::{NoteJumpTimings, RuntimeData, SongTimeDelta, SongTimeInstant};

trait SpawnTimed<T> {
    fn spawn(&self) -> f32;
    fn despawn(&self) -> f32;
    fn obj(self) -> T;
}

fn pick_threshold<T>(entries: &[impl SpawnTimed<T>]) -> f32 {
    if entries.is_empty() {
        return f32::INFINITY;
    }
    let mut lifetimes: Vec<f32> = entries.iter().map(|e| e.despawn() - e.spawn()).collect();
    let idx = ((lifetimes.len() - 1) as f32 * 0.95) as usize;
    let (_, p95, _) = lifetimes.select_nth_unstable_by(idx, |a, b| a.total_cmp(b));
    *p95 * 1.25
}

#[derive(Copy, Clone, Debug)]
struct Entry<T> {
    obj: T,
    /// spawn time in seconds.
    spawn: f32,
    /// despawn time in seconds.
    despawn: f32,
    max_despawn: f32,
}
impl<T> SpawnTimed<T> for Entry<T> {
    #[inline]
    fn spawn(&self) -> f32 {
        self.spawn
    }
    #[inline]
    fn despawn(&self) -> f32 {
        self.despawn
    }
    #[inline]
    fn obj(self) -> T {
        self.obj
    }
}

pub struct TimedObject<T> {
    pub obj: T,
    /// spawn time in seconds.
    pub spawn: f32,
    /// despawn time in seconds.
    pub despawn: f32,
}
impl<T> SpawnTimed<T> for TimedObject<T> {
    #[inline]
    fn spawn(&self) -> f32 {
        self.spawn
    }
    #[inline]
    fn despawn(&self) -> f32 {
        self.despawn
    }
    #[inline]
    fn obj(self) -> T {
        self.obj
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Debug, Hash)]
pub enum ObjectId {
    Normal(u32),
    Outlier(u32),
    Auxiliary(u32),
}
impl ObjectId {
    pub fn as_usize(self) -> usize {
        match self {
            Self::Normal(u) => u as usize,
            Self::Outlier(u) => 1usize.rotate_right(2) | (u as usize),
            Self::Auxiliary(u) => 1usize.rotate_right(1) | (u as usize),
        }
    }
}

/// Time-sorted list of objects,
/// stores the spawn and despawn times to know the iteration window
/// which skips iterating most of the actual list, which is good
/// when there are thousands of objects.
///
/// It also stores a list for long-living objects
/// so that the main list can stay fast, by default the 95th
/// percentile is moved to the outliers list.
#[derive(Clone, Debug)]
pub struct Timeline<T> {
    objects: Vec<Entry<T>>,
    outliers: Vec<Entry<T>>,
}

pub struct PrecomputedGameObject<O: GameObject<S>, S> {
    obj: O,
    precomputed_data: PrecomputedData,
    _s: PhantomData<fn() -> S>,
}

impl<G: GameObject<S>, S> PrecomputedGameObject<G, S> {
    pub fn obj(&self) -> &G {
        &self.obj
    }
    pub fn obj_mut(&mut self) -> &mut G {
        &mut self.obj
    }
    pub fn data(&self) -> PrecomputedData {
        self.precomputed_data
    }
    pub fn data_mut(&mut self) -> &mut PrecomputedData { &mut self.precomputed_data }
    pub fn obj_data_mut(&mut self) -> (&mut G, Option<&mut PrecomputedData>) {
        (&mut self.obj, Some(&mut self.precomputed_data))
    }
}

impl<T> Timeline<T> {
    fn from_timed_inner(objs: Vec<impl SpawnTimed<T>>) -> Self {
        let mut outliers = Vec::new();
        let threshold = pick_threshold(&objs);
        let mut setup: Vec<_> = objs
            .into_iter()
            .filter_map(|e| {
                let spawn = e.spawn();
                let despawn = e.despawn();
                if despawn - spawn > threshold {
                    outliers.push(Entry { obj: e.obj(), spawn, despawn, max_despawn: 0. });
                    return None
                }
                Some(Entry { obj: e.obj(), spawn, despawn, max_despawn: 0. })
            })
            .collect();

        setup.sort_by(|a, b| a.spawn.total_cmp(&b.spawn));
        outliers.sort_by(|a, b| a.spawn.total_cmp(&b.spawn));

        let mut max = f32::NEG_INFINITY;
        for o in setup.iter_mut() {
            max = max.max(o.despawn);
            o.max_despawn = max;
        }

        Self {
            objects: setup,
            outliers,
        }
    }
    pub fn from_timed(objs: Vec<TimedObject<T>>) -> Self {
        Self::from_timed_inner(objs)
    }

    /// Creates a timeline from a list of GameObjects.
    pub fn from_game_objects<S>(objs: Vec<T>, rt: &RuntimeData) -> Self
    where
        T: GameObject<S>
    {
        let setup: Vec<_> = objs
            .into_iter()
            .map(|o| {
                let NoteJumpTimings {
                    reaction_time,
                    ..
                } = rt.timings(o.custom_njs(), o.custom_njs_offset());

                let (spawn, despawn) = rt.spawn_times_seconds(
                    SongTimeInstant::from_beat(o.beat()),
                    SongTimeDelta::Beats(o.duration()),
                    reaction_time,
                );
                let wd = (o.window_duration() - o.duration()).max(0.);
                Entry {
                    obj: o,
                    spawn: spawn - PRE_ROLL_SECONDS,
                    despawn: SongTimeInstant::from_second(despawn + POST_ROLL_SECONDS)
                        .offset(SongTimeDelta::Beats(wd), rt)
                        .get_second(rt),
                    max_despawn: 0.
                }
            })
            .collect();
        Self::from_timed_inner(setup)
    }

    /// Iterates short-lived elements and then any outlier elements.
    ///
    /// the object's index is also provided, but may not represent the exact
    /// ordering of elements due to outliers.
    ///
    /// the range ignores whether endpoints are inclusive/exclusive
    /// since that only has a minor difference.
    pub fn window(&self, range: impl RangeBounds<f32>) -> impl Iterator<Item = (ObjectId, &T)> + '_ {
        let start_bound = match range.start_bound() {
            Bound::Included(i) => *i,
            Bound::Excluded(e) => *e,
            Bound::Unbounded => 0.
        };
        let end_bound = match range.end_bound() {
            Bound::Included(i) => *i,
            Bound::Excluded(e) => *e,
            Bound::Unbounded => f32::INFINITY
        };

        let end = self.objects.partition_point(|e| e.spawn <= end_bound);
        let start = self.objects[..end].partition_point(|e| e.max_despawn <= start_bound);
        let long_end = self.outliers.partition_point(|e| e.spawn <= end_bound);

        let short = self.objects[start..end]
            .iter()
            .enumerate()
            .filter(move |(_, e)| e.despawn > start_bound)
            .map(move |(i, e)| (ObjectId::Normal((i + start) as u32), e));
        let long = self.outliers[..long_end]
            .iter()
            .enumerate()
            .filter(move |(_, e)| e.spawn <= end_bound && e.despawn > start_bound)
            .map(move |(i, e)| (ObjectId::Outlier(i as u32), e));

        short.chain(long).map(|(i, e)| (i, &e.obj))
    }

    /// Iterates short-lived elements and then any outlier elements.
    /// provides mutable access in case elements need to be mutated
    /// i.e. for caching values.
    ///
    /// the object's index is also provided, but may not represent the exact
    /// ordering of elements due to outliers.
    pub fn window_mut(&mut self, range: impl RangeBounds<f32>) ->impl Iterator<Item = (ObjectId, &mut T)> + '_ {
        let start_bound = match range.start_bound() {
            Bound::Included(i) => *i,
            Bound::Excluded(e) => *e,
            Bound::Unbounded => 0.
        };
        let end_bound = match range.end_bound() {
            Bound::Included(i) => *i,
            Bound::Excluded(e) => *e,
            Bound::Unbounded => f32::INFINITY
        };

        let end = self.objects.partition_point(|e| e.spawn <= end_bound);
        let start = self.objects[..end].partition_point(|e| e.max_despawn <= start_bound);
        let long_end = self.outliers.partition_point(|e| e.spawn <= end_bound);

        let short = self.objects[start..end]
            .iter_mut()
            .enumerate()
            .map(move |(i, e)| (ObjectId::Normal((i + start) as u32), e))
            .filter(move |(_, e)| e.despawn > start_bound);
        let long = self.outliers[..long_end]
            .iter_mut()
            .enumerate()
            .map(move |(i, e)| (ObjectId::Outlier(i as u32), e))
            .filter(move |(_, e)| e.spawn <= end_bound && e.despawn > start_bound);

        short.chain(long).map(|(i, e)| (i, &mut e.obj))

    }

    pub fn get(&self, id: ObjectId) -> Option<&T> {
        match id {
            ObjectId::Normal(i) => self.objects.get(i as usize).map(|o| &o.obj),
            ObjectId::Outlier(i) => self.outliers.get(i as usize).map(|o| &o.obj),
            ObjectId::Auxiliary(_) => None,
        }
    }

    pub fn get_mut(&mut self, id: ObjectId) -> Option<&mut T> {
        match id {
            ObjectId::Normal(i) => self.objects.get_mut(i as usize).map(|o| &mut o.obj),
            ObjectId::Outlier(i) => self.outliers.get_mut(i as usize).map(|o| &mut o.obj),
            ObjectId::Auxiliary(_) => None,
        }
    }

}

impl<G, S> Timeline<PrecomputedGameObject<G, S>>
where
    G: GameObject<S>,
{
    /// Creates a timeline from a list of GameObjects,
    /// pre-calculating the spawn and despawn times,
    /// and caching them for use when iterating.
    pub fn from_game_objects_precomputing(objs: Vec<G>, rt: &RuntimeData) -> Self {
        let setup: Vec<_> = objs
            .into_iter()
            .map(|o| {
                let timings = rt.timings(o.custom_njs(), o.custom_njs_offset());
                let mut obj_time = SongTimeInstant::from_beat(o.beat());
                let (spawn, despawn) = rt.spawn_times_seconds(
                    &mut obj_time,
                    SongTimeDelta::Beats(o.duration()),
                    timings.reaction_time,
                );
                let s_ext = SongTimeInstant::from_second(spawn - PRE_ROLL_SECONDS);
                let d_ext = SongTimeInstant::from_second(despawn + POST_ROLL_SECONDS);
                let wd = (o.window_duration() - o.duration()).max(0.);
                Entry {
                    obj: PrecomputedGameObject {
                        obj: o,
                        precomputed_data: PrecomputedData {
                            timings: Some(timings),
                            spawns: Some((SongTimeInstant::from_second(spawn), SongTimeInstant::from_second(despawn))),
                            object_time: Some(obj_time),
                            extents: Some((s_ext, d_ext))
                        },
                        _s: Default::default(),
                    },
                    spawn: spawn - PRE_ROLL_SECONDS,
                    despawn: d_ext.offset(SongTimeDelta::Beats(wd), rt).get_second(rt),
                    max_despawn: 0.0,
                }
            })
            .collect();
        Self::from_timed_inner(setup)
    }

    #[deprecated(note = "switch to window or window_mut, or iterating from the BeatmapController")]
    /// provided for partial backwards-compatibility with the beatcraft editor
    pub fn iterate(&self) -> impl Iterator<Item = &G> + '_ {
        self.objects
            .iter()
            .map(|e| &e.obj.obj)
            .chain(
                self.outliers
                    .iter()
                    .map(|e| &e.obj.obj)
            )
    }

}