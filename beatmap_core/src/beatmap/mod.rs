pub mod timeline;

use std::f32::consts::FRAC_PI_2;
use crate::math::HitBox;
use crate::spline::{BezierCurve, BezierPath};
use crate::{ColorScheme, RuntimeData, HEAD_POS, SongTimeDelta, SongTimeInstant, NoteJumpTimings};
use beatmap_core_proc::hex;
use bs_mapping_data::easing::Easing;
use bs_mapping_data::{ArcMidAnchorMode, Color, CutDirection};
use glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles, Vec4, FloatExt};
use std::fmt::{Debug, Formatter};
use std::marker::PhantomData;
use std::ops::Deref;
use tracks_rs::animation::track::{PathPropertiesMap, Track};
use tracks_rs::animation::tracks_holder::{TrackKey, TracksHolder};
use tracks_rs::base_value::BaseValue;
use tracks_rs::prelude::BaseProviderContext;
use bs_mapping_data::custom_data::{OptVec2, OptVec3};
use smallvec::{smallvec, SmallVec};
use crate::beatmap::timeline::{ObjectId, PrecomputedGameObject, Timeline};
use crate::paths::Now;

pub trait CutDirectionExt {
    fn angle_degrees(&self) -> f32;
    fn world_angle_radians(&self) -> f32;
    fn to_quat(&self) -> Quat;
}

impl CutDirectionExt for CutDirection {
    fn angle_degrees(&self) -> f32 {
        match self {
            CutDirection::Up => 180f32,
            CutDirection::Down => 0.,
            CutDirection::Left => 90.,
            CutDirection::Right => -90.,
            CutDirection::UpLeft => 135.,
            CutDirection::UpRight => -135.,
            CutDirection::DownLeft => 45.,
            CutDirection::DownRight => -45.,
            CutDirection::Dot => 0.,
        }
    }
    fn world_angle_radians(&self) -> f32 {
        -self.angle_degrees().to_radians()
    }
    fn to_quat(&self) -> Quat {
        Quat::from_rotation_z(-self.angle_degrees().to_radians())
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ArrowType {
    None,
    Arrow,
    Dot,
    ChainDot,
}

pub const NOTE_HITBOX: HitBox = HitBox::new(Vec3::splat(-0.25), Vec3::splat(0.25));
pub const CHAIN_HEAD_HITBOX: HitBox = HitBox::new(Vec3::new(-0.25, 0., -0.25), Vec3::splat(0.25));
pub const CHAIN_LINK_HITBOX: HitBox = HitBox::new(
    Vec3::new(-0.25, -0.25 * 2. / 16., -0.25),
    Vec3::new(0.25, 0.25 * 2. / 16., 0.25),
);

pub struct TrackList<'t> {
    tracks: SmallVec<[&'t Track; 3]>,
    animation: Option<&'t PathPropertiesMap>,
}

macro_rules! read_track {
    (both: $self:ident, $lifetime:ident, $ctx:ident, $attr:ident, $typ:ident, $op:tt) => {
        let mut out = None;
        for &t in $self.tracks.iter() {
            if let Some(BaseValue::$typ(v)) = t.properties.$attr.get_value() {
                match &mut out {
                    Some(x) => *x $op v,
                    None => out = Some(v),
                };
            }
            if let Some(BaseValue::$typ(v)) = t.path_properties.$attr.interpolate($lifetime, $ctx) {
                match &mut out {
                    Some(x) => *x $op v,
                    None => out = Some(v),
                };
            }
        }
        if let Some(anim) = $self.animation
            && let Some(BaseValue::$typ(v)) = anim.$attr.interpolate($lifetime, $ctx)
        {
            match &mut out {
                Some(x) => *x $op v,
                None => out = Some(v),
            };
        }
        out
    };
    (prop: $self:ident, $attr:ident, $typ:ident, $op:tt) => {
        let mut out = None;
        for &t in $self.tracks.iter() {
            if let Some(BaseValue::$typ(v)) = t.properties.$attr.get_value() {
                match &mut out {
                    Some(x) => *x $op v,
                    None => out = Some(v),
                };
            }
        }
        out
    };
    (path: $self:ident, $lifetime:ident, $ctx:ident, $attr:ident, $typ:ident, $op:tt) => {
        let mut out = None;
        for &t in $self.tracks.iter() {
            if let Some(BaseValue::$typ(v)) = t.path_properties.$attr.interpolate($lifetime, $ctx) {
                match &mut out {
                    Some(x) => *x $op v,
                    None => out = Some(v),
                };
            }
        }
        if let Some(anim) = $self.animation
            && let Some(BaseValue::$typ(v)) = anim.$attr.interpolate($lifetime, $ctx)
        {
            match &mut out {
                Some(x) => *x $op v,
                None => out = Some(v),
            };
        }
        out
    };
}

impl<'t> TrackList<'t> {
    pub fn from_tracks(tracks: SmallVec<[&'t Track; 3]>) -> Self {
        Self {
            tracks,
            animation: None,
        }
    }
    pub fn from_track_keys(keys: &[TrackKey], tracks_holder: &'t TracksHolder, animation: Option<&'t PathPropertiesMap>) -> TrackList<'t> {
        Self {
            tracks: keys
                .iter()
                .filter_map(|k| tracks_holder.get_track(*k))
                .collect(),
            animation,
        }
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty() && self.animation.is_none()
    }

    pub fn get_time(&self) -> Option<f32> {
        for &t in self.tracks.iter() {
            if let Some(BaseValue::Float(t)) = t.properties.time.get_value() {
                return Some(t)
            }
        }
        None
    }
    pub fn get_rotation(&self, lifetime: f32, ctx: &BaseProviderContext) -> Option<Quat> {
        read_track! { both: self, lifetime, ctx, rotation, Quaternion, *= }
    }
    pub fn get_offset_rotation(&self, lifetime: f32, ctx: &BaseProviderContext) -> Option<Quat> {
        read_track! { both: self, lifetime, ctx, offset_rotation, Quaternion, *= }
    }
    pub fn get_definite_position(&self, lifetime: f32, ctx: &BaseProviderContext) -> Option<Vec3> {
        read_track! { path: self, lifetime, ctx, definite_position, Vector3, += }
    }
    pub fn get_position(&self, lifetime: f32, ctx: &BaseProviderContext) -> Option<Vec3> {
        read_track! { both: self, lifetime, ctx, position, Vector3, += }
    }
    pub fn get_offset_position(&self, lifetime: f32, ctx: &BaseProviderContext) -> Option<Vec3> {
        read_track! { both: self, lifetime, ctx, offset_position, Vector3, += }
    }
    pub fn get_local_position(&self, lifetime: f32, ctx: &BaseProviderContext) -> Option<Vec3> {
        read_track! { both: self, lifetime, ctx, local_position, Vector3, += }
    }
    pub fn get_scale(&self, lifetime: f32, ctx: &BaseProviderContext) -> Option<Vec3> {
        read_track! { both: self, lifetime, ctx, scale, Vector3, *= }
    }
    pub fn get_local_rotation(&self, lifetime: f32, ctx: &BaseProviderContext) -> Option<Quat> {
        read_track! { both: self, lifetime, ctx, local_rotation, Quaternion, *= }
    }
    pub fn get_color(&self, lifetime: f32, ctx: &BaseProviderContext) -> Option<Vec4> {
        read_track! { both: self, lifetime, ctx, color, Vector4, *= }
    }
    pub fn get_dissolve(&self, lifetime: f32, ctx: &BaseProviderContext) -> Option<f32> {
        read_track! { both: self, lifetime, ctx, dissolve, Float, *= }
    }
    pub fn get_arrow_dissolve(&self, lifetime: f32, ctx: &BaseProviderContext) -> Option<f32> {
        read_track! { both: self, lifetime, ctx, dissolve_arrow, Float, *= }
    }
}

#[derive(Copy, Clone, Debug, Default)]
pub struct PrecomputedData {
    timings: Option<NoteJumpTimings>,
    spawns: Option<(SongTimeInstant, SongTimeInstant)>,
    object_time: Option<SongTimeInstant>,
    extents: Option<(SongTimeInstant, SongTimeInstant)>,
}

fn spawn_parabola(
    target_height: f32,
    base_height: f32,
    half_jump_distance: f32,
    t: f32,
) -> f32 {
    let d_sq = (half_jump_distance * half_jump_distance).max(1e-6);
    let movement_range = target_height - base_height;
    (-(movement_range / d_sq) * t * t + target_height).clamp(-9999., 9999.)
}

fn look_rotation(forward: Vec3, up: Vec3) -> Quat {
    let forward = forward.normalize();
    let right = up.cross(forward).normalize();
    let up = forward.cross(right);
    Quat::from_mat3(&glam::Mat3::from_cols(right, up, forward))
}

pub trait ObjWrapper {
    type Obj<G: GameObject<S>, S>;
    fn obj<G: GameObject<S>, S>(o: &mut Self::Obj<G, S>) -> (&mut G, Option<&mut PrecomputedData>);
    fn get<G: GameObject<S>, S>(o: &Self::Obj<G, S>) -> &G;
}

pub struct Plain;
impl ObjWrapper for Plain {
    type Obj<G: GameObject<S>, S> = G;
    fn obj<G: GameObject<S>, S>(o: &mut Self::Obj<G, S>) -> (&mut G, Option<&mut PrecomputedData>) {
        (o, None)
    }
    fn get<G: GameObject<S>, S>(o: &Self::Obj<G, S>) -> &G {
        o
    }
}

pub struct Precomputed;
impl ObjWrapper for Precomputed {
    type Obj<G: GameObject<S>, S> = PrecomputedGameObject<G, S>;
    fn obj<G: GameObject<S>, S>(o: &mut Self::Obj<G, S>) -> (&mut G, Option<&mut PrecomputedData>) {
        o.obj_data_mut()
    }
    fn get<G: GameObject<S>, S>(o: &Self::Obj<G, S>) -> &G {
        o.obj()
    }
}

pub struct BeatmapController<S: 'static, O: ObjWrapper = Plain> {
    pub runtime_data: RuntimeData,
    pub color_notes: Timeline<O::Obj<ColorNote<S>, S>>,
    pub bomb_notes: Timeline<O::Obj<BombNote<S>, S>>,
    pub obstacles: Timeline<O::Obj<Obstacle<S>, S>>,
    pub chain_notes: Timeline<O::Obj<ChainNote<S>, S>>,
    pub arcs: Timeline<O::Obj<Arc<S>, S>>,
}

#[derive(Copy, Clone, Debug)]
pub enum ObjectProperties {
    ColorNote {
        /// 0 = visible, 1 = invisible
        dissolve: f32,
        /// 0 = visible, 1 = invisible
        arrow_dissolve: f32,
    },
    Bomb {
        /// 0 = visible, 1 = invisible
        dissolve: f32,
    },
    Obstacle {
        /// 0 = visible, 1 = invisible
        dissolve: f32,
        size: Vec3,
    },
    ChainNoteHead {
        /// 0 = visible, 1 = invisible
        dissolve: f32,
        /// 0 = visible, 1 = invisible
        arrow_dissolve: f32,
        /// the number of links that are attached to this object.
        /// All the links are iterated immediately after this object
        /// when iterating via `BeatmapController::iter_window`
        link_count: u8,
    },
    ChainNoteLink {
        /// 0 = visible, 1 = invisible
        dissolve: f32,
        /// 0 = visible, 1 = invisible
        arrow_dissolve: f32,
    },
    Arc {
        /// The BezierPath control points (excluding the implicit first Vec3::ZERO)
        /// the arc's length in beats is equivalent to the last point's Z.
        points: [Vec3; 4],
        /// How far away from the player the arc should fade in.
        fade_cutoff: f32,
        /// The lane rotation relative to the head lane rotation.
        tail_rotation_offset: Quat,
    }
}

impl ObjectProperties {
    pub fn object_type(&self) -> ObjectType {
        match self {
            ObjectProperties::ColorNote { .. } => ObjectType::ColorNote,
            ObjectProperties::Bomb { .. } => ObjectType::BombNote,
            ObjectProperties::Obstacle { .. } => ObjectType::Obstacle,
            ObjectProperties::ChainNoteHead { .. } => ObjectType::ChainHead,
            ObjectProperties::ChainNoteLink { .. } => ObjectType::ChainLink,
            ObjectProperties::Arc { .. } => ObjectType::Arc,
        }
    }
}

#[derive(Copy, Clone)]
pub struct ObjectDescriptor {
    /// Indicates the object type, while also holding
    /// type-specific properties
    pub properties: ObjectProperties,
    /// The object color, including animated values.
    pub color: Vec4,
    /// Where to draw the object.
    /// note types are centered
    /// obstacles are centered on the X axis, and at Y/Z 0
    pub transform: Mat4,
    /// The object's id.
    /// this is not guaranteed to be ordered or stable across runs or edits,
    /// but is stable throughout an unmodified beatmap.
    /// it's intended only as a unique id so that dissolve noise is stable per-object,
    /// but not visually identical for every object.
    pub id: ObjectId,
    /// The animation lifetime. between 0..=1
    pub lifetime: f32,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum AnimationMode {
    /// for editor views, ignores animations, and some custom_data properties.
    /// from tracks/noodle.
    ///
    /// requires a beat_spacing
    Linear {
        /// The (look-behind, visible-count) that objects are displayed within.
        beat_range: (u8, u16),
        /// The physical distance between beats.
        beat_spacing: f32,
    },
    /// Includes all noodle/tracks effects
    Complex,
}

pub struct ChainDescriptorIterator<I> {
    head: Option<ObjectDescriptor>,
    link_iterator: I,
}

impl<I: Iterator<Item = ObjectDescriptor>> Iterator for ChainDescriptorIterator<I> {
    type Item = ObjectDescriptor;
    fn next(&mut self) -> Option<Self::Item> {
        if let Some(d) = self.head.take() {
            Some(d)
        } else {
            self.link_iterator.next()
        }
    }
}

impl<S, O: ObjWrapper> BeatmapController<S, O> {

    fn make_descriptor<'s, G: GameObject<S>>(
        rt: &'s RuntimeData,
        wp: Mat4,
        am: AnimationMode,
        now: Now,
        id: ObjectId,
        obj: &'s mut O::Obj<G, S>,
    ) -> Option<ObjectDescriptor> {
        let (obj, precomp) = O::obj(obj);
        Self::make_descriptor_inner(rt, wp, am, now, id, obj, precomp)
    }

    fn make_descriptor_inner<'s, G: GameObject<S>>(
        rt: &'s RuntimeData,
        wp: Mat4,
        am: AnimationMode,
        now: Now,
        id: ObjectId,
        obj: &'s mut G,
        precomp: Option<&'s mut PrecomputedData>,
    ) -> Option<ObjectDescriptor> {

        let mut pc;
        let precomp = match precomp {
            Some(p) => p,
            None => {
                pc = PrecomputedData::default();
                &mut pc
            }
        };

        let (transform, lifetime) = match am {
            AnimationMode::Linear { beat_spacing, beat_range: (s, e) } => obj.animate_simple(
                wp,
                now,
                s, e,
                beat_spacing,
                rt,
            ),
            AnimationMode::Complex => obj.animate_complex(
                wp,
                now,
                rt,
                precomp,
            ),
        }?;

        let (color, properties) = obj.properties(lifetime, rt);

        Some(ObjectDescriptor {
            properties,
            color,
            transform,
            id,
            lifetime,
        })
    }

    fn make_chain_descriptors<'s>(
        rt: &'s RuntimeData,
        wp: Mat4,
        am: AnimationMode,
        now: Now,
        id: ObjectId,
        obj: &'s mut O::Obj<ChainNote<S>, S>,
    ) -> impl Iterator<Item = ObjectDescriptor> + 's {

        let base = Self::make_descriptor(rt, wp, am, now, id, obj);
        let (obj, precomp) = O::obj(obj);
        let timings = precomp.and_then(|p| p.timings);

        ChainDescriptorIterator {
            head: base,
            link_iterator: obj
                .links_iter()
                .filter_map(move |mut link| {
                    let mut pc = PrecomputedData { timings, ..Default::default() };
                    Self::make_descriptor_inner(rt, wp, am, now, ObjectId::Auxiliary(link.index), &mut link, Some(&mut pc))
                })
        }

    }

    fn make_arc_descriptor<'s>(
        rt: &'s RuntimeData,
        wp: Mat4,
        am: AnimationMode,
        now: Now,
        id: ObjectId,
        obj: &'s mut O::Obj<Arc<S>, S>,
    ) -> Option<ObjectDescriptor> {
        let (arc, precomp) = O::obj(obj);
        let mut desc = Self::make_descriptor_inner(rt, wp, am, now, id, arc, precomp)?;
        let arc: &Arc<S> = &*arc;

        let ObjectProperties::Arc { points, .. } = &mut desc.properties else {
            unreachable!();
        };

        match am {
            AnimationMode::Linear { beat_spacing, .. } => points.iter_mut().for_each(|v| v.z *= beat_spacing),
            AnimationMode::Complex => {
                let njs = arc.custom_njs().unwrap_or(rt.njs);
                let length = (rt.beat_to_seconds(arc.tail_beat) - rt.beat_to_seconds(arc.head_beat)) * njs;
                points[1].z = length / 2.;
                points[2].z = length;
                points[3].z = length;
            }
        };

        Some(desc)
    }

    /// Returns objects in order of:
    /// `[color-notes..., bombs..., obstacles..., <chain-head, chain-links...>..., arcs...]`
    /// chain notes are ordered so that the head is
    /// immediately followed by all of its links,
    /// the link count is also specified in the head's properties
    pub fn iter_window<'s>(&'s mut self, world_position: Mat4, now: Now, animation_mode: AnimationMode) -> impl Iterator<Item = ObjectDescriptor> + 's {
        let range = match animation_mode {
            AnimationMode::Linear { beat_range: (s, e), .. } => {
                let start = now.beat - s as f32;
                let end = start + e as f32;
                self.runtime_data.beat_to_seconds(start)..=self.runtime_data.beat_to_seconds(end)
            },
            AnimationMode::Complex => now.second..=now.second,
        };

        let wp = world_position;
        let am = animation_mode;

        let rt = &self.runtime_data;

        let notes = self.color_notes
            .window_mut(range.clone())
            .filter_map(move |(i, o)| Self::make_descriptor(rt, wp, am, now, i, o));

        let bombs = self.bomb_notes
            .window_mut(range.clone())
            .filter_map(move |(i, o)| Self::make_descriptor(rt, wp, am, now, i, o));

        let obstacles = self.obstacles
            .window_mut(range.clone())
            .filter_map(move |(i, o)| Self::make_descriptor(rt, wp, am, now, i, o));

        let chains = self.chain_notes
            .window_mut(range.clone())
            .flat_map(move |(i, o)| Self::make_chain_descriptors(rt, wp, am, now, i, o));

        let arcs = self.arcs
            .window_mut(range)
            .filter_map(move |(i, o)| Self::make_arc_descriptor(rt, wp, am, now, i, o));

        notes.chain(bombs).chain(obstacles).chain(chains).chain(arcs)
    }

    pub fn get<G: ControllerQueryable<S, O>>(&self, id: ObjectId) -> Option<&G> {
        G::get(self, id)
    }

    pub fn get_by_type(&self, typ: ObjectType, id: ObjectId) -> Option<&dyn GameObject<S>> {
        match typ {
            ObjectType::ColorNote => Some(self.get::<ColorNote<S>>(id)?),
            ObjectType::BombNote => Some(self.get::<BombNote<S>>(id)?),
            ObjectType::Obstacle => Some(self.get::<Obstacle<S>>(id)?),
            ObjectType::ChainHead => Some(self.get::<ChainNote<S>>(id)?),
            ObjectType::ChainLink => None,
            ObjectType::Arc => Some(self.get::<Arc<S>>(id)?),
        }
    }

    pub fn get_mut<G: ControllerQueryable<S, O>>(&mut self, id: ObjectId) -> Option<&mut G> {
        G::get_mut(self, id)
    }

    pub fn get_by_type_mut(&mut self, typ: ObjectType, id: ObjectId) -> Option<&mut dyn GameObject<S>> {
        match typ {
            ObjectType::ColorNote => Some(self.get_mut::<ColorNote<S>>(id)?),
            ObjectType::BombNote => Some(self.get_mut::<BombNote<S>>(id)?),
            ObjectType::Obstacle => Some(self.get_mut::<Obstacle<S>>(id)?),
            ObjectType::ChainHead => Some(self.get_mut::<ChainNote<S>>(id)?),
            ObjectType::ChainLink => None,
            ObjectType::Arc => Some(self.get_mut::<Arc<S>>(id)?),
        }
    }

    pub fn visit<V: Visitor<S>>(&self, typ: ObjectType, id: ObjectId, visitor: V) -> Option<V::Output> {
        match typ {
            ObjectType::ColorNote => self.get::<ColorNote<S>>(id).map(|o| visitor.visit(o)),
            ObjectType::BombNote => self.get::<BombNote<S>>(id).map(|o| visitor.visit(o)),
            ObjectType::Obstacle => self.get::<Obstacle<S>>(id).map(|o| visitor.visit(o)),
            ObjectType::ChainHead => self.get::<ChainNote<S>>(id).map(|o| visitor.visit(o)),
            ObjectType::ChainLink => None,
            ObjectType::Arc => self.get::<Arc<S>>(id).map(|o| visitor.visit(o)),
        }
    }

    pub fn visit_mut<V: VisitorMut<S>>(&mut self, typ: ObjectType, id: ObjectId, visitor: V) -> Option<V::Output> {
        match typ {
            ObjectType::ColorNote => self.get_mut::<ColorNote<S>>(id).map(|o| visitor.visit(o)),
            ObjectType::BombNote => self.get_mut::<BombNote<S>>(id).map(|o| visitor.visit(o)),
            ObjectType::Obstacle => self.get_mut::<Obstacle<S>>(id).map(|o| visitor.visit(o)),
            ObjectType::ChainHead => self.get_mut::<ChainNote<S>>(id).map(|o| visitor.visit(o)),
            ObjectType::ChainLink => None,
            ObjectType::Arc => self.get_mut::<Arc<S>>(id).map(|o| visitor.visit(o)),
        }
    }

}

#[macro_export]
macro_rules! with_object {
    ($ctrl:expr, $typ:expr, $id:expr, |$obj:ident| $body:expr) => {
        match $typ {
            $crate::beatmap::ObjectType::ColorNote => $ctrl.get::<$crate::beatmap::ColorNote<_>>($id).map(|$obj| $body),
            $crate::beatmap::ObjectType::BombNote  => $ctrl.get::<$crate::beatmap::BombNote<_>>($id).map(|$obj| $body),
            $crate::beatmap::ObjectType::Obstacle  => $ctrl.get::<$crate::beatmap::Obstacle<_>>($id).map(|$obj| $body),
            $crate::beatmap::ObjectType::ChainHead => $ctrl.get::<$crate::beatmap::ChainNote<_>>($id).map(|$obj| $body),
            $crate::beatmap::ObjectType::ChainLink => None,
            $crate::beatmap::ObjectType::Arc       => $ctrl.get::<$crate::beatmap::Arc<_>>($id).map(|$obj| $body),
        }
    };
}

#[macro_export]
macro_rules! with_object_mut {
    ($ctrl:expr, $typ:expr, $id:expr, |$obj:ident| $body:expr) => {
        match $typ {
            $crate::beatmap::ObjectType::ColorNote => $ctrl.get_mut::<$crate::beatmap::ColorNote<_>>($id).map(|$obj| $body),
            $crate::beatmap::ObjectType::BombNote  => $ctrl.get_mut::<$crate::beatmap::BombNote<_>>($id).map(|$obj| $body),
            $crate::beatmap::ObjectType::Obstacle  => $ctrl.get_mut::<$crate::beatmap::Obstacle<_>>($id).map(|$obj| $body),
            $crate::beatmap::ObjectType::ChainHead => $ctrl.get_mut::<$crate::beatmap::ChainNote<_>>($id).map(|$obj| $body),
            $crate::beatmap::ObjectType::ChainLink => None,
            $crate::beatmap::ObjectType::Arc       => $ctrl.get_mut::<$crate::beatmap::Arc<_>>($id).map(|$obj| $body),
        }
    };
}

pub use with_object;

/// visits an object in a BeatmapController.
/// a Visitor can be used where a VisitorMut is allowed.
pub trait Visitor<S> {
    type Output;
    fn visit<G: GameObject<S>>(self, obj: &G) -> Self::Output;
}

/// visits an object in a BeatmapController, possible modifying the object.
pub trait VisitorMut<S> {
    type Output;
    fn visit<G: GameObject<S>>(self, obj: &mut G) -> Self::Output;
}

impl<T: Visitor<S>, S> VisitorMut<S> for T {
    type Output = <T as Visitor<S>>::Output;
    fn visit<G: GameObject<S>>(self, obj: &mut G) -> Self::Output {
        Visitor::visit(self, obj)
    }
}

pub trait ControllerQueryable<S, O: ObjWrapper> {
    fn get(controller: &BeatmapController<S, O>, id: ObjectId) -> Option<&Self>;
    fn get_mut(controller: &mut BeatmapController<S, O>, id: ObjectId) -> Option<&mut Self>;
}

impl<S, O: ObjWrapper> ControllerQueryable<S, O> for ColorNote<S> {
    fn get(controller: &BeatmapController<S, O>, id: ObjectId) -> Option<&Self> {
        controller.color_notes.get(id).map(O::get)
    }
    fn get_mut(controller: &mut BeatmapController<S, O>, id: ObjectId) -> Option<&mut Self> {
        controller.color_notes.get_mut(id).map(|m| O::obj(m).0)
    }
}

impl<S, O: ObjWrapper> ControllerQueryable<S, O> for BombNote<S> {
    fn get(controller: &BeatmapController<S, O>, id: ObjectId) -> Option<&Self> {
        controller.bomb_notes.get(id).map(O::get)
    }
    fn get_mut(controller: &mut BeatmapController<S, O>, id: ObjectId) -> Option<&mut Self> {
        controller.bomb_notes.get_mut(id).map(|m| O::obj(m).0)
    }
}

impl<S, O: ObjWrapper> ControllerQueryable<S, O> for Obstacle<S> {
    fn get(controller: &BeatmapController<S, O>, id: ObjectId) -> Option<&Self> {
        controller.obstacles.get(id).map(O::get)
    }
    fn get_mut(controller: &mut BeatmapController<S, O>, id: ObjectId) -> Option<&mut Self> {
        controller.obstacles.get_mut(id).map(|m| O::obj(m).0)
    }
}

impl<S, O: ObjWrapper> ControllerQueryable<S, O> for ChainNote<S> {
    fn get(controller: &BeatmapController<S, O>, id: ObjectId) -> Option<&Self> {
        controller.chain_notes.get(id).map(O::get)
    }
    fn get_mut(controller: &mut BeatmapController<S, O>, id: ObjectId) -> Option<&mut Self> {
        controller.chain_notes.get_mut(id).map(|m| O::obj(m).0)
    }
}

impl<S, O: ObjWrapper> ControllerQueryable<S, O> for Arc<S> {
    fn get(controller: &BeatmapController<S, O>, id: ObjectId) -> Option<&Self> {
        controller.arcs.get(id).map(O::get)
    }
    fn get_mut(controller: &mut BeatmapController<S, O>, id: ObjectId) -> Option<&mut Self> {
        controller.arcs.get_mut(id).map(|m| O::obj(m).0)
    }
}


pub(crate) const ROTATION_ANIM_TIME: f32 = 0.4;

pub(crate) const JUMP_FAR_Z: f32 = 500.;
pub(crate) const PRE_ROLL_SECONDS: f32 = 1.0;
pub(crate) const POST_ROLL_SECONDS: f32 = 1.0;
pub(crate) const LOOK_FREEZE_DISTANCE: f32 = 1.25;

pub trait GameObject<S> {
    fn object_type(&self) -> ObjectType;
    fn properties(&self, lifetime: f32, rt: &RuntimeData) -> (Vec4, ObjectProperties);
    fn beat(&self) -> f32;
    fn grid_pos(&self) -> Vec2;
    fn get_orientation(&self) -> Quat;
    fn spawn_orientation(&self) -> Quat {
        Quat::IDENTITY
    }
    fn do_gravity(&self) -> bool {
        false
    }
    fn do_look(&self) -> bool {
        false
    }
    fn do_spawn_rotation(&self) -> bool {
        false
    }
    fn duration(&self) -> f32 {
        0.
    }
    fn window_duration(&self) -> f32 {
        self.duration()
    }
    fn physical_length(&self) -> f32 {
        self.duration()
    }
    fn arrow_type(&self) -> ArrowType {
        ArrowType::None
    }
    fn lane_rotation(&self) -> Quat {
        Quat::IDENTITY
    }
    fn custom_njs(&self) -> Option<f32> {
        None
    }
    fn custom_njs_offset(&self) -> Option<f32> {
        None
    }
    fn affected_by_scale(&self) -> bool {
        true
    }
    fn animation(&self) -> Option<&PathPropertiesMap> {
        None
    }
    fn tracks(&self) -> &[TrackKey] {
        &[]
    }
    fn upcast_chain_head(&self) -> Option<&ChainNote<S>> {
        None
    }
    fn editor_hitbox(&self, _beat_spacing: Option<f32>) -> HitBox {
        NOTE_HITBOX
    }

    /// Animates objects linearly, with no jumps or note-look effects
    fn animate_simple(
        &self,
        mut m: Mat4,
        now: Now,
        beats_before: u8,
        visible_beat_count: u16,
        beat_spacing: f32,
        data: &RuntimeData,
    ) -> Option<(Mat4, f32)> {
        let b = self.beat();
        let pre = beats_before as f32;
        let post = visible_beat_count as f32 - pre;
        let s = b - post;
        let d = b + self.duration() + pre;

        if (s..d).contains(&now.beat) {

            let NoteJumpTimings {
                njs: _,
                hjd: _,
                reaction_time,
            } = data.timings(self.custom_njs(), self.custom_njs_offset());

            let (s_time, d_time) = data.spawn_times_seconds(
                SongTimeInstant::from_beat(b),
                SongTimeDelta::Beats(self.duration()),
                reaction_time,
            );
            let normal_time = f32::inverse_lerp(data.seconds_to_beat(s_time), data.seconds_to_beat(d_time), now.beat).clamp(0., 1.);

            let gp = self.grid_pos();

            let gp = Vec2::new(-1.5 + gp.x, gp.y + 0.5) * 0.6;

            m *= Mat4::from_quat(self.lane_rotation());

            m *= Mat4::from_translation(gp.extend((b - now.beat) * beat_spacing));
            m *= Mat4::from_quat(self.get_orientation());

            #[cfg(feature = "beatcraft_worldspace")]
            {
                m = Mat4::from_scale(Vec3::new(-1., 1., 1.)) * m * Mat4::from_scale(Vec3::new(-1., 1., 1.));
            }
            Some((m, normal_time))
        } else {
            None
        }
    }

    /// Fully animates objects, including jumps, note-look, etc
    fn animate_complex(
        &self,
        mut m: Mat4,
        now: Now,
        data: &RuntimeData,
        precomp: &mut PrecomputedData,
    ) -> Option<(Mat4, f32)> {

        let b = self.beat();

        let NoteJumpTimings {
            njs,
            hjd,
            reaction_time,
        } = *precomp.timings.get_or_insert_with(
                || data.timings(self.custom_njs(), self.custom_njs_offset())
            );

        let object_time = precomp.object_time
            .get_or_insert_with(|| SongTimeInstant::from_second(data.beat_to_seconds(b)))
            .get_second(data);

        let (s_time_inst, d_time_inst) = precomp.spawns
            .get_or_insert_with(|| {
                let (s, e) = data.spawn_times_seconds(
                    SongTimeInstant::from_second(object_time),
                    SongTimeDelta::Beats(self.duration()),
                    reaction_time,
                );
                (
                    SongTimeInstant::from_second(s),
                    SongTimeInstant::from_second(e)
                )
            });
        let s_time = s_time_inst.get_second(data);
        let d_time = d_time_inst.get_second(data);

        let (s_ext_inst, d_ext_inst) = precomp.extents
            .get_or_insert_with(
                || (
                    SongTimeInstant::from_beat(data.seconds_to_beat(s_time - PRE_ROLL_SECONDS)),
                    SongTimeInstant::from_beat(data.seconds_to_beat(d_time + POST_ROLL_SECONDS))
                )
            );
        let pre_roll_start_time = s_ext_inst.get_second(data);
        let post_roll_end_time = d_ext_inst.get_second(data);


        if !(pre_roll_start_time..post_roll_end_time).contains(&now.second) {
            return None;
        }

        let tracks = TrackList::from_track_keys(self.tracks(), &data.tracks_holder, self.animation());

        let s_time_beat = s_time_inst.get_beat(data);
        let d_time_beat = d_time_inst.get_beat(data);
        let raw_normal_time = f32::inverse_lerp(s_time_beat, d_time_beat, now.beat).clamp(0., 1.);
        if !raw_normal_time.is_finite() {
            eprintln!("erroneous time value: {raw_normal_time} ({s_time_beat}..{d_time_beat} : {}) ({s_time}..{d_time})", now.beat)
        }
        let normal_time = tracks.get_time().unwrap_or(raw_normal_time);


        for t in self.tracks() {
            if let Some(parent_mat) = data.get_parent_track_matrix(now, normal_time, *t) {
                m *= parent_mat;
            }
        }

        let mut gp = self.grid_pos();
        gp = Vec2::new(-1.5 + gp.x, gp.y + 0.5) * 0.6;

        let z_at_spawn = hjd;
        let z_at_despawn = (object_time - d_time) * njs;

        let in_pre_roll = now.second < s_time;
        let in_post_roll = now.second > d_time;

        let z = if in_pre_roll {
            let p = f32::inverse_lerp(pre_roll_start_time, s_time, now.second).clamp(0., 1.);
            f32::lerp(JUMP_FAR_Z, z_at_spawn, p)
        } else if in_post_roll {
            let p = f32::inverse_lerp(d_time, post_roll_end_time, now.second).clamp(0., 1.);
            f32::lerp(z_at_despawn, -JUMP_FAR_Z - self.physical_length(), p)
        } else {
            (object_time - now.second) * njs
        };

        let start_y = -0.3;

        let y = if self.do_gravity() {
            if in_pre_roll {
                start_y
            } else {
                spawn_parabola(gp.y, start_y, hjd, z.max(0.0))
            }
        } else {
            gp.y
        };

        let mut jump_vec = Vec3::new(gp.x, y, z);


        if !tracks.is_empty() {
            if let Some(q) = tracks.get_rotation(normal_time, &data.base_provider_context) {
                m *= Mat4::from_quat(q);
            }
            if let Some(q) = tracks.get_offset_rotation(normal_time, &data.base_provider_context) {
                m *= Mat4::from_quat(q);
            }
            if let Some(val) = tracks.get_definite_position(normal_time, &data.base_provider_context) {
                jump_vec *= Vec3::new(1., 1., 0.);
                jump_vec += val;
            }
            if let Some(val) = tracks.get_position(normal_time, &data.base_provider_context) {
                jump_vec += val;
            }
            if let Some(val) = tracks.get_offset_position(normal_time, &data.base_provider_context) {
                jump_vec += val;
            }
            if let Some(val) = tracks.get_local_position(normal_time, &data.base_provider_context) {
                jump_vec += val * 0.6;
            }
        }

        let jump_mat = Mat4::from_translation(jump_vec);

        m *= Mat4::from_quat(self.lane_rotation());
        m *= Mat4::from_translation(Vec3::new(0., 0.8, 1.));
        m *= jump_mat;

        let jump_progress = (object_time - now.second) / -reaction_time + 1.0;

        let base_rot = if jump_progress <= 0. {
            self.spawn_orientation()
        } else if jump_progress < ROTATION_ANIM_TIME {
            let t = Easing::EaseOutSine.apply(jump_progress / ROTATION_ANIM_TIME);
            self.spawn_orientation().slerp(self.get_orientation(), t)
        } else {
            self.get_orientation()
        };

        let final_rot = if self.do_look() {
            let look_z = z.max(LOOK_FREEZE_DISTANCE);
            let look_y = if self.do_gravity() {
                if in_pre_roll {
                    start_y
                } else {
                    spawn_parabola(gp.y, start_y, hjd, look_z.max(0.0))
                }
            } else {
                gp.y
            };
            let look_pos = Vec3::new(gp.x, look_y, look_z);

            let mut head = HEAD_POS;
            head.y = f32::lerp(head.y, look_pos.y, 0.8);
            let forward = (look_pos - head).normalize();
            let look = look_rotation(forward, base_rot * Vec3::Y);

            base_rot.slerp(look, jump_progress.clamp(0., 1.))
        } else {
            base_rot
        };

        if !tracks.is_empty() {
            if self.affected_by_scale()
                && let Some(val) = tracks.get_scale(normal_time, &data.base_provider_context)
            {
                m *= Mat4::from_scale(val);
            }
            if let Some(val) = tracks.get_local_rotation(normal_time, &data.base_provider_context) {
                m *= Mat4::from_quat(val);
            }
        }

        m *= Mat4::from_quat(final_rot);

        #[cfg(feature = "beatcraft_worldspace")]
        {
            m = Mat4::from_scale(Vec3::new(-1., 1., 1.)) * m * Mat4::from_scale(Vec3::new(-1., 1., 1.));
        }

        Some((m, normal_time))
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum RawNoteColor {
    Red,
    Blue,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum NoteColor {
    Red,
    Blue,
    CustomRed(Vec4),
    CustomBlue(Vec4),
}

impl NoteColor {
    pub fn color(&self, cs: &ColorScheme) -> Vec4 {
        match self {
            Self::Red => cs.left_note,
            Self::Blue => cs.right_note,
            Self::CustomRed(c) => *c,
            Self::CustomBlue(c) => *c,
        }
    }
    pub fn raw(&self) -> RawNoteColor {
        match self {
            Self::Red | Self::CustomRed(_) => RawNoteColor::Red,
            Self::Blue | Self::CustomBlue(_) => RawNoteColor::Blue,
        }
    }
}

impl From<Color> for NoteColor {
    fn from(value: Color) -> Self {
        match value {
            Color::Red => Self::Red,
            Color::Blue => Self::Blue,
        }
    }
}

pub trait ColorableObject
where
    Self: Sized,
{
    fn color(col: &ObjectColor<Self>, cs: &ColorScheme) -> Vec4;
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum ObjectColor<O: ColorableObject> {
    Default(PhantomData<O>),
    Custom(Vec4),
}

impl<O: ColorableObject> ObjectColor<O> {
    pub fn color(&self, cs: &ColorScheme) -> Vec4 {
        O::color(self, cs)
    }
}

impl<O: ColorableObject> Default for ObjectColor<O> {
    fn default() -> Self {
        Self::Default(PhantomData)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ObjectType {
    ColorNote,
    BombNote,
    Obstacle,
    ChainHead,
    ChainLink,
    Arc,
}


#[derive(Clone)]
pub struct CustomData {
    pub custom_njs_offset: Option<f32>,
    pub custom_njs: Option<f32>,
    pub local_rotation: Quat,
    pub world_rotation: Quat,
    pub coordinates: OptVec3,
    pub animation: Option<PathPropertiesMap>,
    pub tracks: Vec<TrackKey>,
}
impl std::fmt::Debug for CustomData {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CustomData")
            .finish_non_exhaustive()
    }
}

#[derive(Debug)]
pub struct NoteCustomData {
    pub base: CustomData,

    pub disable_note_gravity: bool,
    pub disable_note_look: bool,

    pub spawn_effect: Option<bool>,
    pub disable_debris: bool,

}
impl Deref for NoteCustomData {
    type Target = CustomData;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

#[derive(Debug)]
pub struct BombCustomData {
    pub base: CustomData,

    pub disable_note_gravity: bool,
}
impl Deref for BombCustomData {
    type Target = CustomData;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

#[derive(Debug)]
pub struct ObstacleCustomData {
    pub base: CustomData,
}
impl Deref for ObstacleCustomData {
    type Target = CustomData;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

#[derive(Clone, Debug)]
pub struct ChainCustomData {
    pub base: CustomData,

    pub disable_note_gravity: bool,
    pub disable_note_look: bool,

    pub spawn_effect: Option<bool>,
    pub disable_debris: bool,

    pub tail_coordinates: OptVec2,
}
impl Deref for ChainCustomData {
    type Target = CustomData;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

#[derive(Debug)]
pub struct ColorNote<S> {
    pub spawn_orientation: Quat,
    pub beat: f32,
    pub color: NoteColor,
    pub cut_direction: CutDirection,
    pub angle_offset_deg: f32,
    pub grid_pos: Vec2,
    pub lane_rotation_deg: f32,
    pub dissolve: f32,
    pub index: u32,
    pub fake: bool,

    pub custom_data: NoteCustomData,

    pub source: S,
}

#[derive(Debug)]
pub struct BombNote<S> {
    pub beat: f32,
    pub color: ObjectColor<Self>,
    pub grid_pos: Vec2,
    pub lane_rotation_deg: f32,
    pub dissolve: f32,
    pub index: u32,

    pub custom_data: BombCustomData,

    pub source: S,
}

impl<S> ColorableObject for BombNote<S> {
    fn color(col: &ObjectColor<Self>, _cs: &ColorScheme) -> Vec4 {
        match col {
            ObjectColor::Default(_) => hex!(#333333),
            ObjectColor::Custom(vec4) => *vec4,
        }
    }
}

#[derive(Debug)]
pub struct Obstacle<S> {
    pub beat: f32,
    pub color: ObjectColor<Self>,
    pub grid_pos: Vec2,
    pub duration: f32,
    pub size: Vec3,
    pub lane_rotation_deg: f32,
    pub dissolve: f32,
    pub index: u32,

    pub custom_data: ObstacleCustomData,
    pub noodle_logic: bool,

    pub source: S,
}

impl<S> ColorableObject for Obstacle<S> {
    fn color(col: &ObjectColor<Self>, cs: &ColorScheme) -> Vec4 {
        match col {
            ObjectColor::Default(_) => cs.obstacle,
            ObjectColor::Custom(vec4) => *vec4,
        }
    }
}

#[derive(Debug)]
pub struct ChainNoteLinkData {
    pub spawn_orientation: Quat,
    pub index: u32,
}

#[derive(Debug)]
pub struct ChainNote<S> {
    pub spawn_orientation: Quat,
    pub head_beat: f32,
    pub tail_beat: f32,
    pub head_lane_rotation_deg: f32,
    pub tail_lane_rotation_deg: f32,
    pub cut_direction: CutDirection,
    pub color: NoteColor,
    pub head_grid_pos: Vec2,
    pub tail_grid_pos: Vec2,
    pub squish_factor: f32,
    pub links: Vec<ChainNoteLinkData>,
    pub dissolve: f32,
    pub index: u32,

    pub custom_data: ChainCustomData,

    pub source: S,
}

#[derive(Debug)]
pub struct ChainNoteLink<'c, S> {
    pub grid_pos: Vec2,
    pub beat: f32,
    pub orientation: Quat,
    pub lane_rotation_deg: f32,
    pub spawn_orientation: Quat,
    pub color: NoteColor,
    pub index: u32,
    pub dissolve: f32,

    pub custom_data: &'c ChainCustomData,

    pub _source: PhantomData<S>,
}

#[derive(Debug)]
pub struct Arc<S> {
    pub head_beat: f32,
    pub tail_beat: f32,
    pub head_cut_direction: CutDirection,
    pub tail_cut_direction: CutDirection,
    pub head_lane_rotation_deg: f32,
    pub tail_lane_rotation_deg: f32,
    pub color: NoteColor,
    pub head_grid_pos: Vec2,
    pub tail_grid_pos: Vec2,
    pub head_magnitude: f32,
    pub tail_magnitude: f32,
    pub mid_anchor_mode: ArcMidAnchorMode,

    pub source: S,
}

impl<S> GameObject<S> for ColorNote<S> {
    fn object_type(&self) -> ObjectType {
        ObjectType::ColorNote
    }
    fn properties(&self, lifetime: f32, rt: &RuntimeData) -> (Vec4, ObjectProperties) {
        let mut color = self.color.color(&rt.color_scheme);
        let mut dissolve = self.dissolve;
        let mut arrow_dissolve = self.dissolve;
        let tracks = TrackList::from_track_keys(self.tracks(), &rt.tracks_holder, self.animation());

        if let Some(col) = tracks.get_color(lifetime, &rt.base_provider_context) {
            color = col;
        }
        if let Some(dis) = tracks.get_dissolve(lifetime, &rt.base_provider_context) {
            dissolve = 1. - dis;
        }
        if let Some(dis) = tracks.get_arrow_dissolve(lifetime, &rt.base_provider_context) {
            arrow_dissolve = 1. - dis;
        }

        (color, ObjectProperties::ColorNote { dissolve, arrow_dissolve })
    }
    fn beat(&self) -> f32 {
        self.beat
    }
    fn grid_pos(&self) -> Vec2 {
        self.grid_pos
    }
    fn get_orientation(&self) -> Quat {
        let loc = self.custom_data.local_rotation;
        Quat::from_xyzw(-loc.x, loc.y, loc.z, -loc.w) *
            self.cut_direction.to_quat() *
            Quat::from_rotation_z(self.angle_offset_deg.to_radians())
    }
    fn spawn_orientation(&self) -> Quat {
        self.spawn_orientation
    }
    fn do_gravity(&self) -> bool {
        !self.custom_data.disable_note_gravity
    }
    fn do_look(&self) -> bool {
        !self.custom_data.disable_note_look
    }
    fn do_spawn_rotation(&self) -> bool {
        true
    }
    fn arrow_type(&self) -> ArrowType {
        if self.cut_direction == CutDirection::Dot {
            ArrowType::Dot
        } else {
            ArrowType::Arrow
        }
    }
    fn lane_rotation(&self) -> Quat {
        let w = self.custom_data.world_rotation;
        Quat::from_xyzw(-w.x, w.y, w.z, -w.w) *
            Quat::from_rotation_y(self.lane_rotation_deg.to_radians())
    }
    fn custom_njs(&self) -> Option<f32> {
        self.custom_data.custom_njs
    }
    fn custom_njs_offset(&self) -> Option<f32> {
        self.custom_data.custom_njs_offset
    }
    fn animation(&self) -> Option<&PathPropertiesMap> {
        self.custom_data.animation.as_ref()
    }
    fn tracks(&self) -> &[TrackKey] {
        &self.custom_data.tracks
    }
}

impl<S> GameObject<S> for BombNote<S> {
    fn object_type(&self) -> ObjectType {
        ObjectType::BombNote
    }
    fn properties(&self, lifetime: f32, rt: &RuntimeData) -> (Vec4, ObjectProperties) {
        let mut color = self.color.color(&rt.color_scheme);
        let mut dissolve = self.dissolve;
        let tracks = TrackList::from_track_keys(self.tracks(), &rt.tracks_holder, self.animation());

        if let Some(col) = tracks.get_color(lifetime, &rt.base_provider_context) {
            color = col;
        }
        if let Some(dis) = tracks.get_dissolve(lifetime, &rt.base_provider_context) {
            dissolve = 1. - dis;
        }

        (color, ObjectProperties::Bomb { dissolve })
    }
    fn beat(&self) -> f32 {
        self.beat
    }
    fn grid_pos(&self) -> Vec2 {
        self.grid_pos
    }
    fn get_orientation(&self) -> Quat {
        self.custom_data.local_rotation
    }
    fn do_gravity(&self) -> bool {
        !self.custom_data.disable_note_gravity
    }
    fn do_spawn_rotation(&self) -> bool {
        true
    }
    fn lane_rotation(&self) -> Quat {
        let w = self.custom_data.world_rotation;
        Quat::from_xyzw(-w.x, w.y, w.z, -w.w) *
            Quat::from_rotation_y(self.lane_rotation_deg.to_radians())
    }
    fn custom_njs(&self) -> Option<f32> {
        self.custom_data.custom_njs
    }
    fn custom_njs_offset(&self) -> Option<f32> {
        self.custom_data.custom_njs_offset
    }
    fn animation(&self) -> Option<&PathPropertiesMap> {
        self.custom_data.animation.as_ref()
    }
    fn tracks(&self) -> &[TrackKey] {
        &self.custom_data.tracks
    }
}

impl<S> GameObject<S> for Obstacle<S> {
    fn object_type(&self) -> ObjectType {
        ObjectType::Obstacle
    }
    fn properties(&self, lifetime: f32, rt: &RuntimeData) -> (Vec4, ObjectProperties) {
        let mut color = self.color.color(&rt.color_scheme);
        let mut dissolve = self.dissolve;
        let mut size = self.size;
        let tracks = TrackList::from_track_keys(self.tracks(), &rt.tracks_holder, self.animation());

        if let Some(col) = tracks.get_color(lifetime, &rt.base_provider_context) {
            color = col;
        }
        if let Some(dis) = tracks.get_dissolve(lifetime, &rt.base_provider_context) {
            dissolve = 1. - dis;
        }
        if let Some(v3) = tracks.get_scale(lifetime, &rt.base_provider_context) {
            size *= v3;
        }

        (color, ObjectProperties::Obstacle { dissolve, size })
    }
    fn beat(&self) -> f32 {
        self.beat
    }
    fn grid_pos(&self) -> Vec2 {
        let mut base = self.grid_pos + Vec2::new((self.size.x / 2.) - 0.5, -0.8);
        if let Some(x) = self.custom_data.coordinates.x() {
            base.x = x + 1.5 + (self.size.x/2.);
        }
        if let Some(y) = self.custom_data.coordinates.y() {
            base.y = y - 0.8;
        }
        base
    }
    fn get_orientation(&self) -> Quat {
        let loc = self.custom_data.local_rotation;
        Quat::from_xyzw(-loc.x, loc.y, loc.z, -loc.w)
    }
    fn spawn_orientation(&self) -> Quat {
        self.get_orientation()
    }
    fn duration(&self) -> f32 {
        self.duration
    }
    fn physical_length(&self) -> f32 {
        self.size.z
    }
    fn lane_rotation(&self) -> Quat {
        let w = self.custom_data.world_rotation;
        Quat::from_xyzw(-w.x, w.y, w.z, -w.w) *
            Quat::from_rotation_y(self.lane_rotation_deg.to_radians())
    }
    fn custom_njs(&self) -> Option<f32> {
        self.custom_data.custom_njs
    }
    fn custom_njs_offset(&self) -> Option<f32> {
        self.custom_data.custom_njs_offset
    }
    fn affected_by_scale(&self) -> bool {
        false
    }
    fn animation(&self) -> Option<&PathPropertiesMap> {
        self.custom_data.animation.as_ref()
    }
    fn tracks(&self) -> &[TrackKey] {
        &self.custom_data.tracks
    }
    fn editor_hitbox(&self, beat_spacing: Option<f32>) -> HitBox {
        let z = if let Some(bs) = beat_spacing
            && !self.noodle_logic
        {
            self.duration * bs
        } else {
            self.size.z
        };
        HitBox::new(
            Vec3::new(-self.size.x / 2. * 0.6, 0., 0.),
            Vec3::new(self.size.x / 2. * 0.6, self.size.y * 0.6, z),
        )
    }
}


impl<S> GameObject<S> for ChainNote<S> {
    fn object_type(&self) -> ObjectType {
        ObjectType::ChainHead
    }
    fn properties(&self, lifetime: f32, rt: &RuntimeData) -> (Vec4, ObjectProperties) {
        let mut color = self.color.color(&rt.color_scheme);
        let mut dissolve = self.dissolve;
        let mut arrow_dissolve = self.dissolve;
        let tracks = TrackList::from_track_keys(self.tracks(), &rt.tracks_holder, self.animation());

        if let Some(col) = tracks.get_color(lifetime, &rt.base_provider_context) {
            color = col;
        }
        if let Some(dis) = tracks.get_dissolve(lifetime, &rt.base_provider_context) {
            dissolve = 1. - dis;
        }
        if let Some(dis) = tracks.get_arrow_dissolve(lifetime, &rt.base_provider_context) {
            arrow_dissolve = 1. - dis;
        }

        (color, ObjectProperties::ChainNoteHead { dissolve, arrow_dissolve, link_count: self.links.len() as u8 })
    }
    fn beat(&self) -> f32 {
        self.head_beat
    }
    fn grid_pos(&self) -> Vec2 {
        self.head_grid_pos
    }
    fn get_orientation(&self) -> Quat {
        let loc = self.custom_data.local_rotation;
        Quat::from_xyzw(-loc.x, loc.y, loc.z, -loc.w) *
            self.cut_direction.to_quat()
    }
    fn spawn_orientation(&self) -> Quat {
        self.spawn_orientation
    }
    fn do_gravity(&self) -> bool {
        !self.custom_data.disable_note_gravity
    }
    fn do_look(&self) -> bool {
        !self.custom_data.disable_note_look
    }
    fn do_spawn_rotation(&self) -> bool {
        true
    }
    fn window_duration(&self) -> f32 {
        self.tail_beat - self.head_beat
    }
    fn arrow_type(&self) -> ArrowType {
        ArrowType::Arrow
    }
    fn lane_rotation(&self) -> Quat {
        let w = self.custom_data.world_rotation;
        Quat::from_xyzw(-w.x, w.y, w.z, -w.w) *
            Quat::from_rotation_y(self.head_lane_rotation_deg.to_radians())
    }
    fn custom_njs(&self) -> Option<f32> {
        self.custom_data.custom_njs
    }
    fn custom_njs_offset(&self) -> Option<f32> {
        self.custom_data.custom_njs_offset
    }
    fn animation(&self) -> Option<&PathPropertiesMap> {
        self.custom_data.animation.as_ref()
    }
    fn tracks(&self) -> &[TrackKey] {
        &self.custom_data.tracks
    }
    fn upcast_chain_head(&self) -> Option<&ChainNote<S>> {
        Some(self)
    }
    fn editor_hitbox(&self, _bs: Option<f32>) -> HitBox {
        CHAIN_HEAD_HITBOX
    }
}

pub struct ChainLinks<'c, S> {
    chain: &'c ChainNote<S>,
    spline: BezierCurve,
    head_pos: Vec3,
    gap: f32,
    beat_span: f32,
    front: usize,
    back: usize,
}

impl<'c, S> Iterator for ChainLinks<'c, S> {
    type Item = ChainNoteLink<'c, S>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.front >= self.back {
            return None;
        }
        let n = self.front;
        self.front += 1;
        Some(self.make(n))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let len = self.back - self.front;
        (len, Some(len))
    }

    fn nth(&mut self, n: usize) -> Option<Self::Item> {
        self.front = self.front.saturating_add(n).min(self.back);
        self.next()
    }
}
impl<S> ExactSizeIterator for ChainLinks<'_, S> {}
impl<S> core::iter::FusedIterator for ChainLinks<'_, S> {}

impl<S> ChainNote<S> {
    pub fn links_iter(&self) -> ChainLinks<'_, S> {
        let count = self.links.len();

        let head_pos = self.head_grid_pos.extend(0.);
        let tail_offset = self.tail_grid_pos.extend(0.) - head_pos;
        let mag = tail_offset.length();
        let f = 270f32.to_radians() - self.cut_direction.world_angle_radians();
        let ctrl = Vec3::new(-f.cos() * 0.5 * mag, f.sin() * 0.5 * mag, 0.);

        ChainLinks {
            chain: self,
            spline: BezierCurve::new(Vec3::ZERO, ctrl, tail_offset),
            head_pos,
            // Never read when count == 0, but avoids computing x / 0.
            gap: if count == 0 { 0.0 } else { self.squish_factor / count as f32 },
            beat_span: self.tail_beat - self.head_beat,
            front: 0,
            back: count,
        }
    }
}

impl<'a, S> ChainLinks<'a, S> {
    fn make(&self, n: usize) -> ChainNoteLink<'a, S> {
        let c = self.chain;
        let data = &c.links[n];
        let i = n + 1; // sampled at 1..=count, never at the head itself
        let t = self.gap * i as f32;

        let grid_pos = (self.spline.position(t) + self.head_pos).xy();
        let angle = 270f32.to_radians() - self.spline.derivative(t).xy().to_angle();

        ChainNoteLink {
            grid_pos,
            beat: c.head_beat + self.beat_span * t,
            orientation: Quat::from_rotation_z(-angle),
            spawn_orientation: data.spawn_orientation,
            lane_rotation_deg: c.head_lane_rotation_deg,
            color: c.color,
            index: c.index * 5 + i as u32 * 2,
            dissolve: c.dissolve,
            custom_data: &c.custom_data,
            _source: PhantomData,
        }
    }
}

impl<'c, S> GameObject<S> for ChainNoteLink<'c, S> {
    fn object_type(&self) -> ObjectType {
        ObjectType::ChainLink
    }
    fn properties(&self, lifetime: f32, rt: &RuntimeData) -> (Vec4, ObjectProperties) {
        let mut color = self.color.color(&rt.color_scheme);
        let mut dissolve = self.dissolve;
        let mut arrow_dissolve = self.dissolve;
        let tracks = TrackList::from_track_keys(self.tracks(), &rt.tracks_holder, self.animation());

        if let Some(col) = tracks.get_color(lifetime, &rt.base_provider_context) {
            color = col;
        }
        if let Some(dis) = tracks.get_dissolve(lifetime, &rt.base_provider_context) {
            dissolve = 1. - dis;
        }
        if let Some(dis) = tracks.get_arrow_dissolve(lifetime, &rt.base_provider_context) {
            arrow_dissolve = 1. - dis;
        }

        (color, ObjectProperties::ChainNoteLink { dissolve, arrow_dissolve })
    }
    fn beat(&self) -> f32 {
        self.beat
    }
    fn grid_pos(&self) -> Vec2 {
        self.grid_pos
    }
    fn get_orientation(&self) -> Quat {
        let loc = self.custom_data.local_rotation;
        Quat::from_xyzw(-loc.x, loc.y, loc.z, -loc.w)
            * self.orientation
    }
    fn spawn_orientation(&self) -> Quat {
        self.spawn_orientation
    }
    fn do_gravity(&self) -> bool {
        !self.custom_data.disable_note_gravity
    }
    fn do_look(&self) -> bool {
        !self.custom_data.disable_note_look
    }
    fn do_spawn_rotation(&self) -> bool {
        true
    }
    fn arrow_type(&self) -> ArrowType {
        ArrowType::ChainDot
    }
    fn lane_rotation(&self) -> Quat {
        let w = self.custom_data.world_rotation;
        Quat::from_xyzw(-w.x, w.y, w.z, -w.w) *
            Quat::from_rotation_y(self.lane_rotation_deg.to_radians())
    }
    fn custom_njs(&self) -> Option<f32> {
        self.custom_data.custom_njs
    }
    fn custom_njs_offset(&self) -> Option<f32> {
        self.custom_data.custom_njs_offset
    }
    fn animation(&self) -> Option<&PathPropertiesMap> {
        self.custom_data.animation.as_ref()
    }
    fn tracks(&self) -> &[TrackKey] {
        &self.custom_data.tracks
    }
    fn editor_hitbox(&self, _bs: Option<f32>) -> HitBox {
        CHAIN_LINK_HITBOX
    }
}

impl<S> GameObject<S> for Arc<S> {
    fn object_type(&self) -> ObjectType {
        ObjectType::Arc
    }
    fn properties(&self, _lifetime: f32, rt: &RuntimeData) -> (Vec4, ObjectProperties) {
        let color = self.color.color(&rt.color_scheme);

        let points = self.control_points();
        let fade_cutoff = self.custom_njs().unwrap_or(rt.njs);
        let tail_rotation_offset = self.local_tail_lane_rotation();

        (color, ObjectProperties::Arc { points, fade_cutoff, tail_rotation_offset, })
    }
    fn beat(&self) -> f32 {
        self.head_beat
    }

    fn grid_pos(&self) -> Vec2 {
        self.head_grid_pos
    }

    fn get_orientation(&self) -> Quat {
        Quat::IDENTITY
    }

    fn duration(&self) -> f32 {
        self.tail_beat - self.head_beat
    }

    fn lane_rotation(&self) -> Quat {
        Quat::from_rotation_y(self.head_lane_rotation_deg.to_radians())
    }
}

impl<S> Arc<S> {
    fn cut_dir_vec(cd: CutDirection) -> Vec3 {
        let mut q = cd.to_quat();
        if cfg!(feature = "beatcraft_worldspace") {
            q = Quat::from_xyzw(-q.x, q.y, q.z, -q.w);
        }
        q * Vec3::NEG_Y
    }

    pub fn local_tail_lane_rotation(&self) -> Quat {
        Quat::from_rotation_y((self.tail_lane_rotation_deg - self.head_lane_rotation_deg).to_radians())
    }

    /// returns `[start_c, mid, end_c, end]`, (start is always Vec3::ZERO)
    /// x/y are in grid space, z is in beat space
    /// lane rotations aren't included and have to be applied manually
    pub fn control_points(&self) -> [Vec3; 4] {
        let mut end = ((self.tail_grid_pos - self.head_grid_pos) * 0.6).extend(self.tail_beat - self.head_beat);
        if cfg!(feature = "beatcraft_worldspace") {
            end.x = -end.x;
        }
        let hd = Self::cut_dir_vec(self.head_cut_direction);
        let td = Self::cut_dir_vec(self.tail_cut_direction);

        let start_c = hd * self.head_magnitude * 2.;
        let end_c = end - td * end - td * self.tail_magnitude * 2.;

        let inline = self.head_grid_pos == self.tail_grid_pos
            && hd.dot(td).abs() > 0.999;

        let radians = if inline {
            match self.mid_anchor_mode {
                ArcMidAnchorMode::Clockwise => -FRAC_PI_2,
                ArcMidAnchorMode::CounterClockwise => FRAC_PI_2,
                _ => 0.,
            }
        } else { 0. }; // FIXME: may need to invert.

        let mid_dir = Quat::from_rotation_z(radians) * hd;
        let mid = (start_c + end_c) * 0.5 + mid_dir * 1.2;

        [start_c, mid, end_c, end]
    }

    pub fn path(&self) -> BezierPath {
        let [sc, m, ec, e] = self.control_points();
        BezierPath::new(smallvec![Vec3::ZERO, sc, m, ec, e]).unwrap()
    }

    /// Applies lane rotation to the arc's points,
    /// points are rotated around the world origin
    /// (assuming `head` is the arc's position in world space)
    pub fn transform_points(head: Mat4, tail_lane_delta: Quat, points: [Vec3; 4]) -> [Vec3; 4] {
        let [sc, m, ec, e] = points;

        let full = tail_lane_delta;
        let half = Quat::IDENTITY.slerp(full, 0.5);

        let to_world = head;
        let to_local = head.inverse();

        let r_m  = to_local.transform_point3(half * to_world.transform_point3(m));
        let r_ec = to_local.transform_point3(full * to_world.transform_point3(ec));
        let r_e  = to_local.transform_point3(full * to_world.transform_point3(e));

        [sc, r_m, r_ec, r_e]
    }

}
