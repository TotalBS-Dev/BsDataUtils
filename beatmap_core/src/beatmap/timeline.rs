use crate::beatmap::GameObject;
use crate::{NoteJumpTimings, RuntimeData, SongTimeDelta, SongTimeInstant};

#[derive(Copy, Clone, Debug)]
struct Entry<T> {
    obj: T,
    spawn: f32,
    despawn: f32,
    max_despawn: f32,
}

/// Time-sorted list of objects,
/// stores the spawn and despawn times to know the iteration window
/// which skips iterating most of the actual list, which is good
/// when there are thousands of objects.
/// It also stores a list for long-living objects
/// so that the main list can stay fast.
#[derive(Clone, Debug)]
pub struct Timeline<T> {
    objects: Vec<Entry<T>>,
    outliers: Vec<Entry<T>>,
}

fn pick_threshold<T>(entries: &[Entry<T>]) -> f32 {
    if entries.is_empty() {
        return f32::INFINITY;
    }
    let mut lifetimes: Vec<f32> = entries.iter().map(|e| e.despawn - e.spawn).collect();
    let idx = ((lifetimes.len() - 1) as f32 * 0.95) as usize;
    let (_, p95, _) = lifetimes.select_nth_unstable_by(idx, |a, b| a.total_cmp(b));
    *p95 * 2.0
}

impl<T> Timeline<T> {
    /// Creates a timeline from a list of GameObjects,
    pub fn from_game_objects<S>(objs: Vec<T>, rt: &RuntimeData) -> Self
    where
        T: GameObject<S>
    {
        let mut outliers = Vec::new();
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
        let threshold = pick_threshold(&setup);
        let mut setup: Vec<_> = setup
            .into_iter()
            .filter_map(|e| {
                if e.despawn - e.spawn > threshold {
                    outliers.push(e);
                    return None
                }
                Some(e)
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