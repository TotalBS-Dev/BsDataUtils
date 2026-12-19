use std::array;
use std::borrow::Cow;
use std::collections::hash_map;
use std::fmt::Formatter;
use std::ops::{Add, Div, Mul, Sub};
use std::str::FromStr;
use serde::{Deserialize, Serialize, Serializer, Deserializer};
use serde::de::{Error, Visitor, SeqAccess};
use serde::ser::SerializeSeq;
use smallvec::SmallVec;
use crate::easing::NoodleEasing;

/// WARNING:
/// serializing this is NOT the same as serializing the value of one of the variants.
#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Serialize, Deserialize)]
#[allow(clippy::large_enum_variant)]
#[cfg_attr(
    not(all(feature = "v2", feature = "v3")),
    non_exhaustive
)]
pub enum CustomEvent {
    #[cfg(feature = "v2")]
    V2(crate::animation_v2::CustomEventV2),
    #[cfg(feature = "v3")]
    V3(crate::animation_v3::CustomEventV3),
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EventType {
    AnimateTrack,
    AssignPathAnimation,
    AssignTrackParent,
    AssignPlayerToTrack,
    AnimateComponent,
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlayerObjectTarget {
    #[default]
    Root,
    Head,
    LeftHand,
    RightHand,
    #[serde(untagged)]
    Unknown(String),
}
impl PlayerObjectTarget {
    pub fn is_default(&self) -> bool {
        matches!(self, Self::Root)
    }
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, PartialEq, Eq)]
pub enum MaybeInvalidEventType {
    Valid(EventType),
    Unknown(String),
}

impl CustomEvent {
    pub fn serialize_variant(&self) -> Result<String, serde_json::Error> {
        #[allow(unreachable_patterns)]
        match self {
            #[cfg(feature = "v2")]
            Self::V2(v2) => serde_json::to_string(v2),
            #[cfg(feature = "v3")]
            Self::V3(v3) => serde_json::to_string(v3),
            _ => Err(serde_json::Error::custom("variant is unhandled due to feature flags")),
        }
    }
    /// Returns the known event type, if the event is an unknown type, then
    /// return None
    pub fn event_type(&self) -> Option<EventType> {
        #[allow(unreachable_patterns)]
        match self {
            #[cfg(feature = "v2")]
            Self::V2(v2) => v2.event_type(),
            #[cfg(feature = "v3")]
            Self::V3(v3) => v3.event_type(),
            _ => None
        }
    }

    pub fn lookup_event_type(&self) -> Option<MaybeInvalidEventType> {
        match self.event_type() {
            Some(t) => Some(MaybeInvalidEventType::Valid(t)),
            None => {
                #[allow(unreachable_patterns)]
                match self {
                    #[cfg(feature = "v2")]
                    Self::V2(crate::animation_v2::CustomEventV2 { event: crate::animation_v2::CustomEventDataV2::Unknown(v), .. }) => {
                        let s = v.as_object()?
                            .get("_type")?
                            .as_str()?
                            .to_string();
                        Some(MaybeInvalidEventType::Unknown(s))
                    },
                    #[cfg(feature = "v3")]
                    Self::V3(crate::animation_v3::CustomEventV3 { event: crate::animation_v3::CustomEventDataV3::Unknown(v), .. }) => {
                        let s = v.as_object()?
                            .get("t")?
                            .as_str()?
                            .to_string();
                        Some(MaybeInvalidEventType::Unknown(s))
                    }
                    _ => None
                }
            }
        }
    }
}

#[cfg(feature = "v2")]
impl From<crate::animation_v2::CustomEventV2> for CustomEvent {
    fn from(value: crate::animation_v2::CustomEventV2) -> Self {
        Self::V2(value)
    }
}

#[cfg(feature = "v3")]
impl From<crate::animation_v3::CustomEventV3> for CustomEvent {
    fn from(value: crate::animation_v3::CustomEventV3) -> Self {
        Self::V3(value)
    }
}

/// A wrapper around V2 and V3 syntax styles.
/// WARNING:
/// serializing this is NOT the same as serializing the value of one of the variants.
#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Serialize, Deserialize)]
#[cfg_attr(
    not(all(feature = "v2", feature = "v3")),
    non_exhaustive
)]
pub enum Animation {
    #[cfg(feature = "v2")]
    V2(Box<crate::animation_v2::AnimationV2>),
    #[cfg(feature = "v3")]
    V3(Box<crate::animation_v3::AnimationV3>),
}

pub struct PropertiesIter<'a, const N: usize> {
    fixed: array::IntoIter<(&'a str, Option<&'a PointDefinition>), N>,
    extra: Option<hash_map::Iter<'a, String, PointDefinition>>,
}
impl<'a, const N: usize> PropertiesIter<'a, N> {
    pub(crate) fn new(
        fixed: [(&'static str, Option<&'a PointDefinition>); N],
        extra: Option<&'a ahash::HashMap<String, PointDefinition>>,
    ) -> Self {
        Self {
            fixed: fixed.into_iter(),
            extra: extra.map(|m| m.iter())
        }
    }
}
impl<'a, const N: usize> Iterator for PropertiesIter<'a, N> {
    type Item = (&'a str, &'a PointDefinition);
    fn next(&mut self) -> Option<Self::Item> {
        for (name, attr) in self.fixed.by_ref() {
            if let Some(a) = attr {
                return Some((name, a))
            }
        }
        self.extra
            .as_mut()?
            .next()
            .map(|(k, v)| (k.as_str(), v))
    }
}

pub enum PropertyIter<'a> {
    #[cfg(feature = "v2")]
    V2(crate::animation_v2::V2PropertyIter<'a>),
    #[cfg(feature = "v3")]
    V3(crate::animation_v3::V3PropertyIter<'a>),
    _Invalid,
}

impl<'a> Iterator for PropertyIter<'a> {
    type Item = (&'a str, &'a PointDefinition);

    fn next(&mut self) -> Option<Self::Item> {
        #[allow(unreachable_patterns)]
        match self {
            #[cfg(feature = "v2")]
            Self::V2(v2) => v2.next(),
            #[cfg(feature = "v3")]
            Self::V3(v3) => v3.next(),
            Self::_Invalid => None,
        }
    }
}

impl Animation {
    pub fn serialize_variant(&self) -> Result<String, serde_json::Error> {
        #[allow(unreachable_patterns)]
        match self {
            #[cfg(feature = "v2")]
            Self::V2(v2) => serde_json::to_string(v2),
            #[cfg(feature = "v3")]
            Self::V3(v3) => serde_json::to_string(v3),
            _ => Err(serde_json::Error::custom("variant is unhandled due to feature flags")),
        }
    }

    pub fn iter_properties(&self) -> PropertyIter<'_> {
        #[allow(unreachable_patterns)]
        match self {
            #[cfg(feature = "v2")]
            Self::V2(v2) => PropertyIter::V2(v2.iter_properties()),
            #[cfg(feature = "v3")]
            Self::V3(v3) => PropertyIter::V3(v3.iter_properties()),
            _ => PropertyIter::_Invalid,
        }
    }
}

#[cfg(feature = "v2")]
impl From<crate::animation_v2::AnimationV2> for Animation {
    fn from(value: crate::animation_v2::AnimationV2) -> Self {
        Self::V2(Box::new(value))
    }
}

#[cfg(feature = "v3")]
impl From<crate::animation_v3::AnimationV3> for Animation {
    fn from(value: crate::animation_v3::AnimationV3) -> Self {
        Self::V3(Box::new(value))
    }
}

#[cfg(feature = "v2")]
impl From<Box<crate::animation_v2::AnimationV2>> for Animation {
    fn from(value: Box<crate::animation_v2::AnimationV2>) -> Self {
        Self::V2(value)
    }
}

#[cfg(feature = "v3")]
impl From<Box<crate::animation_v3::AnimationV3>> for Animation {
    fn from(value: Box<crate::animation_v3::AnimationV3>) -> Self {
        Self::V3(value)
    }
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Spline {
    #[serde(rename = "splineCatmullRom")]
    CatmullRom,

    #[serde(untagged)]
    Unknown(String),
}

#[derive(thiserror::Error, Debug)]
#[error("value is not a recognized spline: '{0}'")]
pub struct SplineParseError(String);

impl FromStr for Spline {
    type Err = SplineParseError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "splineCatmullRom" => Self::CatmullRom,
            s if s.starts_with("spline") => Self::Unknown(s.to_string()),
            _ => return Err(SplineParseError(s.to_string())),
        })
    }
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PointFlag {
    LerpHSV,
    #[serde(untagged)]
    Unknown(String),
}

impl FromStr for PointFlag {
    type Err = !;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "lerpHSV" => Self::LerpHSV,
            s => Self::Unknown(s.to_string()),
        })
    }
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum PointValue {
    String(String),
    F32(f32),
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Copy, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModifierOperation {
    #[default]
    OpNone = 0,
    OpAdd,
    OpSub,
    OpMul,
    OpDiv,
}

impl ModifierOperation {
    /// Applies `a [op] b`
    /// `OpNone` just returns `b`.
    #[inline]
    pub fn apply<T>(self, a: T, b: T) -> T
    where
        Self: Sized + Copy,
        T: Add<Output=T> + Sub<Output=T> + Mul<Output=T> + Div<Output=T>,
    {
        match self {
            Self::OpNone => b,
            Self::OpAdd => a + b,
            Self::OpSub => a - b,
            Self::OpMul => a * b,
            Self::OpDiv => a / b,
        }
    }
}

impl FromStr for ModifierOperation {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "opNone" => Self::OpNone,
            "opAdd" => Self::OpAdd,
            "opSub" => Self::OpSub,
            "opMul" => Self::OpMul,
            "opDiv" => Self::OpDiv,
            _ => return Err(())
        })
    }
}

/// Format:
/// `[ operands+, operation, modifiers* ]`
/// example:
/// `[2, 3, "opMul", [4, 4, "opAdd"]]`
#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, PartialEq)]
pub struct ModifierValue {
    pub operands: SmallVec<[PointValue; 2]>,
    pub operation: ModifierOperation,
    pub modifiers: Vec<ModifierValue>,
}


/// Format:
/// `[ values+, time, modifiers*, easing?, spline?]`
/// example:
/// `["baseHeadPosition.xy", 2, 0.5, [0.5, 1, 1, "opMul"], "easeInOutQuad", "splineCatmullRom"]`
#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, PartialEq)]
pub struct PointDef {
    pub values: SmallVec<[PointValue; 2]>,
    pub time: f32,
    pub modifiers: Vec<ModifierValue>,
    pub easing: Option<NoodleEasing>,
    pub spline: Option<Spline>,
    pub flags: SmallVec<[PointFlag; 1]>,
}

/// Format:
/// `[ values+, modifiers* ]`
#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, PartialEq)]
pub struct SinglePointDef {
    pub values: SmallVec<[PointValue; 2]>,
    pub modifiers: Vec<ModifierValue>,
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, PartialEq, Serialize)]
#[serde(untagged)]
#[allow(clippy::large_enum_variant)]
pub enum PointDefinition {
    Reference(String),
    SinglePoint(SinglePointDef),
    Points(SmallVec<[PointDef; 2]>),
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum PointDefinitionKeyframesRef<'p> {
    SinglePoint(&'p SinglePointDef),
    Points(&'p SmallVec<[PointDef; 2]>),
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, PartialEq, Serialize)]
#[serde(untagged)]
#[allow(clippy::large_enum_variant)]
pub enum PointDefinitionKeyframes {
    SinglePoint(SinglePointDef),
    Points(SmallVec<[PointDef; 2]>),
}

impl PointDefinition {
    pub fn as_keyframes_ref(&self) -> Option<PointDefinitionKeyframesRef<'_>> {
        match self {
            Self::Reference(_) => None,
            Self::SinglePoint(p) => Some(PointDefinitionKeyframesRef::SinglePoint(p)),
            Self::Points(p) => Some(PointDefinitionKeyframesRef::Points(p)),
        }
    }

    pub fn into_keyframes(self) -> Option<PointDefinitionKeyframes> {
        match self {
            Self::Reference(_) => None,
            Self::SinglePoint(p) => Some(PointDefinitionKeyframes::SinglePoint(p)),
            Self::Points(p) => Some(PointDefinitionKeyframes::Points(p)),
        }
    }
}

impl PointDefinitionKeyframes {
    pub fn as_keyframes_ref(&self) -> PointDefinitionKeyframesRef<'_> {
        match self {
            Self::SinglePoint(p) => PointDefinitionKeyframesRef::SinglePoint(p),
            Self::Points(p) => PointDefinitionKeyframesRef::Points(p),
        }
    }
}

impl Serialize for PointDef {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut s = serializer.serialize_seq(Some(
            self.values.len()
                + 1
                + self.modifiers.len()
                + self.flags.len()
                + if self.easing.is_some() { 1 } else { 0 }
                + if self.spline.is_some() { 1 } else { 0 }
        ))?;
        for val in self.values.iter() {
            s.serialize_element(val)?;
        }
        s.serialize_element(&self.time)?;
        for val in self.modifiers.iter() {
            s.serialize_element(val)?;
        }
        for flag in self.flags.iter() {
            s.serialize_element(flag)?;
        }
        if let Some(easing) = self.easing {
            s.serialize_element(&easing)?;
        }
        if let Some(spline) = self.spline.as_ref() {
            s.serialize_element(&spline)?;
        }
        s.end()
    }
}

impl Serialize for ModifierValue {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut s = serializer.serialize_seq(Some(
            self.operands.len()
            + 1
            + self.modifiers.len()
        ))?;
        for val in self.operands.iter() {
            s.serialize_element(val)?;
        }
        s.serialize_element(&self.operation)?;
        for val in self.modifiers.iter() {
            s.serialize_element(val)?;
        }
        s.end()
    }
}

impl Serialize for SinglePointDef {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut s = serializer.serialize_seq(Some(
            self.values.len()
            + self.modifiers.len()
        ))?;
        for val in self.values.iter() {
            s.serialize_element(val)?;
        }
        for val in self.modifiers.iter() {
            s.serialize_element(val)?;
        }
        s.end()
    }
}

impl<'de> Deserialize<'de> for SinglePointDef {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_seq(SinglePointDefVisitor)
    }
}


impl<'de> Deserialize<'de> for PointDef {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_seq(PointDefVisitor)
    }
}

impl<'s> TryFrom<RawPointDefValue<'s>> for ModifierOperation {
    type Error = ();
    fn try_from(value: RawPointDefValue<'s>) -> Result<Self, Self::Error> {
        match value {
            RawPointDefValue::String(s) => Self::from_str(&s),
            _ => Err(())
        }
    }
}

impl<'s> TryFrom<RawPointDefValue<'s>> for PointValue {
    type Error = ();
    fn try_from(value: RawPointDefValue<'s>) -> Result<Self, Self::Error> {
        match value {
            RawPointDefValue::String(s) => Ok(Self::String(s.to_string())),
            RawPointDefValue::F32(f) => Ok(Self::F32(f)),
            _ => Err(())
        }
    }
}

impl<'s> TryFrom<RawPointDefValue<'s>> for ModifierValue {
    type Error = ();
    fn try_from(value: RawPointDefValue<'s>) -> Result<Self, Self::Error> {
        match value {
            RawPointDefValue::Array(a) => a.try_into(),
            _ => Err(())
        }
    }
}

impl<'s> TryFrom<Vec<RawPointDefValue<'s>>> for ModifierValue {
    type Error = ();

    fn try_from(value: Vec<RawPointDefValue<'s>>) -> Result<Self, Self::Error> {
        let split = value.iter().enumerate().find_map(|(i, r)| {
            if let RawPointDefValue::String(s) = r
                && s.starts_with("op")
            {
                Some(i)
            } else {
                None
            }
        }).ok_or(())?;

        let mut operands = SmallVec::with_capacity(split);
        let mut operation = Default::default();
        let mut modifiers = Vec::with_capacity(value.len().saturating_sub(split+1));
        for (i, val) in value.into_iter().enumerate() {
            if i < split {
                operands.push(val.try_into()?);
            } else if i == split {
                operation = val.try_into()?;
            } else {
                modifiers.push(val.try_into()?);
            }
        }

        Ok(Self {
            operands,
            operation,
            modifiers,
        })
    }
}


type Rv<'v> = RawPointDefValue<'v>;

enum RawPointDefValue<'s> {
    String(Cow<'s, str>),
    F32(f32),
    Array(Vec<Self>),
}

impl<'de> Deserialize<'de> for RawPointDefValue<'de> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = RawPointDefValue<'de>;
            fn expecting(&self, f: &mut Formatter) -> std::fmt::Result {
                write!(f, "a number, string, or array")
            }
            fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E> { Ok(Rv::F32(v as f32)) }
            fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E> { Ok(Rv::F32(v as f32)) }
            fn visit_f64<E>(self, v: f64) -> Result<Self::Value, E> { Ok(Rv::F32(v as f32)) }
            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> { Ok(Rv::String(Cow::Owned(v.to_string()))) }
            fn visit_borrowed_str<E>(self, v: &'de str) -> Result<Self::Value, E> { Ok(Rv::String(Cow::Borrowed(v))) }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let mut out = Vec::with_capacity(seq.size_hint().unwrap_or(4));
                while let Some(v) = seq.next_element()? {
                    out.push(v);
                }
                Ok(Rv::Array(out))
            }
        }
        d.deserialize_any(V)
    }
}

impl SinglePointDef {
    fn from_raw<'v>(items: impl IntoIterator<Item = Rv<'v>>) -> Result<Self, String> {
        let mut values = SmallVec::new();
        let mut modifiers = Vec::new();
        for raw in items {
            match raw {
                Rv::String(s) => values.push(PointValue::String(s.to_string())),
                Rv::F32(f) => values.push(PointValue::F32(f)),
                Rv::Array(a) => modifiers.push(
                    a.try_into().map_err(|_| "failed to parse modifier".to_string())?,
                ),
            }
        }
        Ok(Self { values, modifiers })
    }
}

impl PointDef {
    fn from_raw<'v>(items: impl IntoIterator<Item = Rv<'v>>) -> Result<Self, String> {
        let mut values = SmallVec::new();
        let mut modifiers = Vec::new();
        let (mut time, mut easing, mut spline) = (None, None, None);
        let mut flags = SmallVec::new();

        #[inline]
        #[allow(clippy::too_many_arguments)]
        fn proc(
            lag: Rv<'_>,
            next: Option<&Rv<'_>>,
            values: &mut SmallVec<[PointValue; 2]>,
            modifiers: &mut Vec<ModifierValue>,
            time: &mut Option<f32>,
            easing: &mut Option<NoodleEasing>,
            spline: &mut Option<Spline>,
            flags: &mut SmallVec<[PointFlag; 1]>,
        ) -> Result<(), String> {
            match (lag, next) {
                (Rv::F32(t), Some(Rv::String(_) | Rv::Array(_)) | None) => *time = Some(t),
                (Rv::String(flag), _) if flag.starts_with("ease") => {
                    *easing = Some(NoodleEasing::from_str(&flag).map_err(|e| e.to_string())?);
                }
                (Rv::String(flag), _) if flag.starts_with("spline") => {
                    *spline = Some(Spline::from_str(&flag).map_err(|e| e.to_string())?);
                }
                (Rv::F32(f), _) => values.push(PointValue::F32(f)),
                (Rv::String(s), _) if s.starts_with("base") => {
                    values.push(PointValue::String(s.to_string()));
                }
                (Rv::Array(a), _) => modifiers.push(
                    a.try_into().map_err(|_| "failed to parse modifier".to_string())?,
                ),
                (Rv::String(s), _) => flags.push(PointFlag::from_str(&s).unwrap()),
            }
            Ok(())
        }

        let mut it = items.into_iter();
        let mut lag = it.next().ok_or("array should not be empty")?;
        loop {
            let next = it.next();
            proc(lag, next.as_ref(), &mut values, &mut modifiers, &mut time, &mut easing, &mut spline, &mut flags)?;
            match next {
                Some(n) => lag = n,
                None => break,
            }
        }
        Ok(PointDef {
            values,
            time: time.ok_or("time not found")?,
            modifiers,
            easing,
            spline,
            flags,
        })
    }
}

struct PointDefVisitor;
impl<'de> Visitor<'de> for PointDefVisitor {
    type Value = PointDef;
    fn expecting(&self, f: &mut Formatter) -> std::fmt::Result { write!(f, "a tracks point definition") }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<PointDef, A::Error> {
        let mut raw: SmallVec<[Rv; 8]> = SmallVec::new();
        while let Some(v) = seq.next_element()? { raw.push(v); }
        PointDef::from_raw(raw).map_err(A::Error::custom)
    }
}

struct SinglePointDefVisitor;
impl<'de> Visitor<'de> for SinglePointDefVisitor {
    type Value = SinglePointDef;
    fn expecting(&self, f: &mut Formatter) -> std::fmt::Result { write!(f, "a tracks point definition") }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<SinglePointDef, A::Error> {
        let mut raw: SmallVec<[Rv; 8]> = SmallVec::new();
        while let Some(v) = seq.next_element()? { raw.push(v); }
        SinglePointDef::from_raw(raw).map_err(A::Error::custom)
    }
}

#[inline(always)]
fn parse_points<'de, A: SeqAccess<'de>>(
    mut seq: A,
) -> Result<Result<SinglePointDef, SmallVec<[PointDef; 2]>>, A::Error> {
    let mut raw: SmallVec<[Rv; 4]> = SmallVec::new();
    while let Some(v) = seq.next_element::<Rv>()? { raw.push(v); }

    if matches!(raw.first(), Some(Rv::Array(_))) {
        let mut pts = SmallVec::new();
        for item in raw {
            let Rv::Array(inner) = item else {
                return Err(A::Error::custom("mixed point list"));
            };
            pts.push(PointDef::from_raw(inner).map_err(A::Error::custom)?);
        }
        Ok(Err(pts))
    } else {
        Ok(Ok(SinglePointDef::from_raw(raw).map_err(A::Error::custom)?))
    }
}

impl<'de> Deserialize<'de> for PointDefinition {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = PointDefinition;
            fn expecting(&self, f: &mut Formatter) -> std::fmt::Result {
                write!(f, "a point reference, point, or list of points")
            }
            fn visit_str<E>(self, v: &str) -> Result<PointDefinition, E> {
                Ok(PointDefinition::Reference(v.to_owned()))
            }
            fn visit_string<E>(self, v: String) -> Result<PointDefinition, E> {
                Ok(PointDefinition::Reference(v))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<PointDefinition, A::Error> {
                Ok(match parse_points(seq)? {
                    Ok(single) => PointDefinition::SinglePoint(single),
                    Err(pts) => PointDefinition::Points(pts),
                })
            }
        }
        d.deserialize_any(V)
    }
}

impl<'de> Deserialize<'de> for PointDefinitionKeyframes {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = PointDefinitionKeyframes;
            fn expecting(&self, f: &mut Formatter) -> std::fmt::Result {
                write!(f, "a point or list of points")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<PointDefinitionKeyframes, A::Error> {
                Ok(match parse_points(seq)? {
                    Ok(single) => PointDefinitionKeyframes::SinglePoint(single),
                    Err(pts) => PointDefinitionKeyframes::Points(pts),
                })
            }
        }
        d.deserialize_seq(V)
    }
}