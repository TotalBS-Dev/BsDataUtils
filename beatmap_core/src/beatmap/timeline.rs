use std::marker::PhantomData;
use crate::beatmap::{GameObject, PrecomputedData};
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
    spawn: f32,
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
    pub spawn: f32,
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
                Entry { obj: o, spawn, despawn, max_despawn: 0. }
            })
            .collect();
        Self::from_timed_inner(setup)
    }

    /// Iterates short-lived elements and then any outlier elements.
    pub fn window(&self, t: f32) -> impl Iterator<Item = &T> + '_ {
        let end = self.objects.partition_point(|e| e.spawn <= t);
        let start = self.objects[..end].partition_point(|e| e.max_despawn <= t);
        let long_end = self.outliers.partition_point(|e| e.spawn <= t);

        let short = self.objects[start..end]
            .iter()
            .filter(move |e| e.despawn > t);
        let long = self.outliers[..long_end]
            .iter()
            .filter(move |e| e.spawn <= t && e.despawn > t);

        short.chain(long).map(|e| &e.obj)
    }

    /// Iterates short-lived elements and then any outlier elements.
    /// provides mutable access in case elements need to be mutated
    /// i.e. for caching values.
    pub fn window_mut(&mut self, t: f32) ->impl Iterator<Item = &mut T> + '_ {
        let end = self.objects.partition_point(|e| e.spawn <= t);
        let start = self.objects[..end].partition_point(|e| e.max_despawn <= t);
        let long_end = self.outliers.partition_point(|e| e.spawn <= t);

        let short = self.objects[start..end]
            .iter_mut()
            .filter(move |e| e.despawn > t);
        let long = self.outliers[..long_end]
            .iter_mut()
            .filter(move |e| e.spawn <= t && e.despawn > t);

        short.chain(long).map(|e| &mut e.obj)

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
                Entry {
                    obj: PrecomputedGameObject {
                        obj: o,
                        precomputed_data: PrecomputedData {
                            timings: Some(timings),
                            spawns: Some((spawn, despawn)),
                            object_time: Some(obj_time),
                        },
                        _s: Default::default(),
                    },
                    spawn,
                    despawn,
                    max_despawn: 0.0,
                }
            })
            .collect();
        Self::from_timed_inner(setup)
    }

}