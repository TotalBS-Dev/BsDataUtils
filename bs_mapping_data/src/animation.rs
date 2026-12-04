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
    Array(Vec<Self>),
}


#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, PartialEq)]
pub struct PointDef {
    pub values: SmallVec<[PointValue; 4]>,
    pub time: f32,
    pub easing: Option<NoodleEasing>,
    pub spline: Option<Spline>,
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PlainPointDef {
    pub values: SmallVec<[PointValue; 4]>,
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
                + if self.easing.is_some() { 1 } else { 0 }
                + if self.spline.is_some() { 1 } else { 0 }
        ))?;
        for val in self.values.iter() {
            s.serialize_element(val)?;
        }
        s.serialize_element(&self.time)?;
        if let Some(easing) = self.easing {
            s.serialize_element(&easing)?;
        }
        if let Some(spline) = self.spline.as_ref() {
            s.serialize_element(&spline)?;
        }
        s.end()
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

impl<'de> Deserialize<'de> for PointValue {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = PointValue;
            fn expecting(&self, f: &mut Formatter) -> std::fmt::Result {
                write!(f, "a number, string, or array")
            }
            fn visit_i64<E>(self, v: i64) -> Result<PointValue, E> { Ok(PointValue::F32(v as f32)) }
            fn visit_u64<E>(self, v: u64) -> Result<PointValue, E> { Ok(PointValue::F32(v as f32)) }
            fn visit_f64<E>(self, v: f64) -> Result<PointValue, E> { Ok(PointValue::F32(v as f32)) }
            fn visit_str<E>(self, v: &str) -> Result<PointValue, E> { Ok(PointValue::String(v.to_owned())) }
            fn visit_string<E>(self, v: String) -> Result<PointValue, E> { Ok(PointValue::String(v)) }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<PointValue, A::Error> {
                let mut out = Vec::with_capacity(seq.size_hint().unwrap_or(0).min(16));
                while let Some(v) = seq.next_element()? { out.push(v); }
                Ok(PointValue::Array(out))
            }
        }
        d.deserialize_any(V)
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
        A: SeqAccess<'de>,
    {
        // 7 = up to 4 points, time, easing, and spline all fit on stack.
        let mut values: SmallVec<[_; 7]> = if let Some(l) = seq.size_hint() {
            SmallVec::with_capacity(l)
        } else {
            SmallVec::new()
        };
        while let Some(v) = seq.next_element()? {
            values.push(v);
        }

        let p: PointValue = values.pop().ok_or_else(|| A::Error::custom("Point definition expected at least 1 point value and a time value"))?;
        if values.is_empty() {
            return Err(A::Error::custom("Invalid Point definition structure"));
        }
        match &p {
            PointValue::F32(time) => {
                let mut values2 = SmallVec::with_capacity(values.len());
                for v in values {
                    values2.push(v);
                }
                Ok(PointDef {
                    values: values2,
                    time: *time,
                    easing: None,
                    spline: None,
                })
            },
            PointValue::String(maybe_spline) => {
                if maybe_spline.starts_with("ease") {
                    let easing: NoodleEasing = maybe_spline.parse().map_err(A::Error::custom)?;

                    let time: PointValue = values.pop().ok_or_else(|| A::Error::custom("Invalid Point definition structure"))?;

                    match &time {
                        PointValue::F32(time) => {
                            let mut values2 = SmallVec::with_capacity(values.len());
                            for v in values {
                                values2.push(v);
                            }
                            Ok(PointDef {
                                values: values2,
                                time: *time,
                                easing: Some(easing),
                                spline: None,
                            })
                        },
                        _ => Err(A::Error::custom("Point definition expected a time float value before easing value"))
                    }
                } else {
                    let spline: Spline = maybe_spline.parse().map_err(A::Error::custom)?;

                    let p: PointValue = values.pop().ok_or_else(|| A::Error::custom("Invalid Point definition structure"))?;
                    if values.is_empty() {
                        return Err(A::Error::custom("Invalid Point definition structure"));
                    }
                    match &p {
                        PointValue::F32(time) => {
                            let mut values2 = SmallVec::with_capacity(values.len());
                            for v in values {
                                values2.push(v);
                            }
                            Ok(PointDef {
                                values: values2,
                                time: *time,
                                easing: None,
                                spline: Some(spline),
                            })
                        },
                        PointValue::String(s) => {
                            let easing: NoodleEasing = s.parse().map_err(A::Error::custom)?;

                            let p: PointValue = values.pop().ok_or_else(|| A::Error::custom("Invalid Point definition structure"))?;
                            if values.is_empty() {
                                return Err(A::Error::custom("Invalid Point definition structure"));
                            }
                            match &p {
                                PointValue::F32(time) => {
                                    let mut values2 = SmallVec::with_capacity(values.len());
                                    for v in values {
                                        values2.push(v);
                                    }
                                    Ok(PointDef {
                                        values: values2,
                                        time: *time,
                                        easing: Some(easing),
                                        spline: Some(spline),
                                    })
                                },
                                _ => Err(A::Error::custom("Point definition expected a time float value"))
                            }
                        }
                        _ => Err(A::Error::custom("Point definition expected a time float value"))
                    }
                }
            }
            PointValue::Array(_) => Err(A::Error::custom("Point definition expected a time float value"))
        }


    }
}

