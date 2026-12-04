use std::array;
use std::collections::hash_map;
use std::fmt::Formatter;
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
            _ => unreachable!(),
        }
    }
    /// Returns the known event type, if the event is an unknown type, then
    /// return None
    pub fn event_type(&self) -> Option<EventType> {
        match self {
            #[cfg(feature = "v2")]
            Self::V2(v2) => v2.event_type(),
            #[cfg(feature = "v3")]
            Self::V3(v3) => v3.event_type(),
        }
    }

    pub fn lookup_event_type(&self) -> Option<MaybeInvalidEventType> {
        match self.event_type() {
            Some(t) => Some(MaybeInvalidEventType::Valid(t)),
            None => {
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

/// WARNING:
/// serializing this is NOT the same as serializing the value of one of the variants.
#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Serialize, Deserialize)]
#[allow(clippy::large_enum_variant)]
pub enum Animation {
    #[cfg(feature = "v2")]
    V2(crate::animation_v2::AnimationV2),
    #[cfg(feature = "v3")]
    V3(crate::animation_v3::AnimationV3),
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
}

impl<'a> Iterator for PropertyIter<'a> {
    type Item = (&'a str, &'a PointDefinition);

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            #[cfg(feature = "v2")]
            Self::V2(v2) => v2.next(),
            #[cfg(feature = "v3")]
            Self::V3(v3) => v3.next(),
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
            _ => unreachable!(),
        }
    }

    pub fn iter_properties(&self) -> PropertyIter<'_> {
        match self {
            #[cfg(feature = "v2")]
            Self::V2(v2) => PropertyIter::V2(v2.iter_properties()),
            #[cfg(feature = "v3")]
            Self::V3(v3) => PropertyIter::V3(v3.iter_properties()),
        }
    }
}

#[cfg(feature = "v2")]
impl From<crate::animation_v2::AnimationV2> for Animation {
    fn from(value: crate::animation_v2::AnimationV2) -> Self {
        Self::V2(value)
    }
}

#[cfg(feature = "v3")]
impl From<crate::animation_v3::AnimationV3> for Animation {
    fn from(value: crate::animation_v3::AnimationV3) -> Self {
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
#[error("value is probably not a spline: '{0}'")]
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
    OpNone,
    OpAdd,
    OpSub,
    OpMul,
    OpDiv,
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
    pub operands: SmallVec<[PointValue; 4]>,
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
    pub values: SmallVec<[PointValue; 4]>,
    pub time: f32,
    pub modifiers: Vec<ModifierValue>,
    pub easing: Option<NoodleEasing>,
    pub spline: Option<Spline>,
}

/// Format:
/// `[ values+, modifiers* ]`
#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, PartialEq)]
pub struct PlainPointDef {
    pub values: SmallVec<[PointValue; 4]>,
    pub modifiers: Vec<ModifierValue>,
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
#[allow(clippy::large_enum_variant)]
pub enum PointDefinition {
    Reference(String),
    SinglePoint(PlainPointDef),
    Points(SmallVec<[PointDef; 3]>),
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum ConcretePointDefinitionRef<'p> {
    SinglePoint(&'p PlainPointDef),
    Points(&'p SmallVec<[PointDef; 3]>),
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
#[allow(clippy::large_enum_variant)]
pub enum ConcretePointDefinition {
    SinglePoint(PlainPointDef),
    Points(SmallVec<[PointDef; 3]>),
}

impl PointDefinition {
    pub fn as_concrete_ref(&self) -> Option<ConcretePointDefinitionRef<'_>> {
        match self {
            Self::Reference(_) => None,
            Self::SinglePoint(p) => Some(ConcretePointDefinitionRef::SinglePoint(p)),
            Self::Points(p) => Some(ConcretePointDefinitionRef::Points(p)),
        }
    }

    pub fn into_concrete(self) -> Option<ConcretePointDefinition> {
        match self {
            Self::Reference(_) => None,
            Self::SinglePoint(p) => Some(ConcretePointDefinition::SinglePoint(p)),
            Self::Points(p) => Some(ConcretePointDefinition::Points(p)),
        }
    }
}

impl ConcretePointDefinition {
    pub fn as_concrete_ref(&self) -> ConcretePointDefinitionRef<'_> {
        match self {
            Self::SinglePoint(p) => ConcretePointDefinitionRef::SinglePoint(p),
            Self::Points(p) => ConcretePointDefinitionRef::Points(p),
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

impl Serialize for PlainPointDef {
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

impl<'de> Deserialize<'de> for PlainPointDef {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_seq(PlainPointDefVisitor)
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

#[derive(Deserialize)]
#[serde(untagged)]
enum RawPointDefValue<'s> {
    #[serde(borrow)]
    String(&'s str),
    F32(f32),
    Array(Vec<Self>),
}

impl<'s> TryFrom<RawPointDefValue<'s>> for ModifierOperation {
    type Error = ();
    fn try_from(value: RawPointDefValue<'s>) -> Result<Self, Self::Error> {
        match value {
            RawPointDefValue::String(s) => Self::from_str(s),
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


struct PlainPointDefVisitor;
impl<'de> Visitor<'de> for PlainPointDefVisitor {
    type Value = PlainPointDef;

    fn expecting(&self, formatter: &mut Formatter) -> std::fmt::Result {
        write!(formatter, "a tracks point definition")
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>
    {
        let mut values = SmallVec::with_capacity(4);
        let mut modifiers = Vec::new();
        let len = seq.size_hint().unwrap_or(0);
        while let Some(raw_value) = seq.next_element::<RawPointDefValue>()? {
            match raw_value {
                RawPointDefValue::String(s) => values.push(PointValue::String(s.to_string())),
                RawPointDefValue::F32(f) => values.push(PointValue::F32(f)),
                RawPointDefValue::Array(a) => {
                    if modifiers.is_empty() {
                        modifiers.reserve_exact(len.saturating_sub(values.len()).min(1));
                    }
                    modifiers.push(a.try_into().map_err(|_| A::Error::custom("failed to parse modifier"))?);
                }
            }
        }
        Ok(PlainPointDef {
            values,
            modifiers,
        })
    }
}

struct PointDefVisitor;
impl<'de> Visitor<'de> for PointDefVisitor {
    type Value = PointDef;

    fn expecting(&self, formatter: &mut Formatter) -> std::fmt::Result {
        write!(formatter, "a tracks point definition")
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>
    {
        let mut values = SmallVec::with_capacity(4);
        let mut modifiers = Vec::new();
        let mut time = None;
        let mut easing = None;
        let mut spline = None;

        type Rv<'v> = RawPointDefValue<'v>;

        fn proc<'de2, A: SeqAccess<'de2>>(
            lag: RawPointDefValue<'_>,
            next: Option<&RawPointDefValue<'_>>,
            values: &mut SmallVec<[PointValue; 4]>,
            modifiers: &mut Vec<ModifierValue>,
            time: &mut Option<f32>,
            easing: &mut Option<NoodleEasing>,
            spline: &mut Option<Spline>,
        ) -> Result<(), <A as SeqAccess<'de2>>::Error> {

            match (lag, next) {
                // [time, "..."] / [time, [mod]] / [time]
                (Rv::F32(t), Some(Rv::String(_) | Rv::Array(_)) | Option::None) => {
                    *time = Some(t);
                }
                // ["ease.*", ...]
                (Rv::String(flag), _) if flag.starts_with("ease") => {
                    *easing = Some(NoodleEasing::from_str(flag).map_err(|e| A::Error::custom(e))?);
                }
                // ["spline.*", ...]
                (Rv::String(flag), _) if flag.starts_with("spline") => {
                    *spline = Some(Spline::from_str(flag).map_err(|e| A::Error::custom(e))?);
                }
                (Rv::F32(f), _) => {
                    values.push(PointValue::F32(f));
                }
                (Rv::String(s), _) if s.starts_with("base") => {
                    values.push(PointValue::String(s.to_string()));
                }
                (Rv::Array(a), _) => {
                    modifiers.push(a.try_into().map_err(|_| A::Error::custom("failed to parse modifier"))?);
                }
                (Rv::String(s), _) => {
                    return Err(A::Error::custom(format!("invalid value string, should start with 'base', 'ease', or 'spline': {s}")))
                }
            }

            Ok(())
        }

        let mut lag = seq.next_element()?
            .ok_or_else(|| A::Error::custom("array should not be empty"))?;

        while let Some(next) = seq.next_element()? {
            proc::<A>(
                lag,
                Some(&next),
                &mut values,
                &mut modifiers,
                &mut time,
                &mut easing,
                &mut spline,
            )?;
            lag = next;
        }
        proc::<A>(
            lag,
            None,
            &mut values,
            &mut modifiers,
            &mut time,
            &mut easing,
            &mut spline,
        )?;

        Ok(PointDef {
            values,
            time: time.ok_or_else(|| A::Error::custom("time not found"))?,
            modifiers,
            easing,
            spline,
        })
    }
}
