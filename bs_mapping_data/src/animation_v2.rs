use std::fmt::Formatter;
use std::ops::Not;
use ahash::HashMap;
use serde::{Deserialize, Deserializer, Serialize};
use serde::de::{DeserializeSeed, Error, MapAccess, Visitor};
use fast_serde_flatten::FastDeserialize;
use smallvec::SmallVec;
use crate::animation::{EventType, PlayerObjectTarget, PointDefinition, PropertiesIter};
use crate::{smallvec_or_string, is_value_f, is_value_u};
use crate::easing::NoodleEasing;

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Serialize, FastDeserialize)]
pub struct AnimateTrackDataV2 {
    #[serde(rename = "_track")]
    #[serde(with = "smallvec_or_string")]
    pub track: SmallVec<[String; 3]>,
    #[serde(rename = "_duration")]
    #[serde(default, skip_serializing_if = "is_value_f::<{ 0f32.to_bits() }>")]
    pub duration: f32,
    #[serde(rename = "_easing")]
    #[serde(default = "NoodleEasing::linear", skip_serializing_if = "NoodleEasing::is_linear")]
    pub easing: NoodleEasing,
    #[serde(rename = "_repeat")]
    #[serde(default, skip_serializing_if = "is_value_u::<0>")]
    pub repeat: u32,
    #[serde(flatten)]
    pub properties: AnimationV2,
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Serialize, FastDeserialize)]
pub struct AssignPathAnimationDataV2 {
    #[serde(rename = "_track")]
    #[serde(with = "smallvec_or_string")]
    pub track: SmallVec<[String; 3]>,
    #[serde(rename = "_duration")]
    #[serde(default, skip_serializing_if = "is_value_f::<{ 0f32.to_bits() }>")]
    pub duration: f32,
    #[serde(rename = "_easing")]
    #[serde(default = "NoodleEasing::linear", skip_serializing_if = "NoodleEasing::is_linear")]
    pub easing: NoodleEasing,
    #[serde(flatten)]
    pub properties: AnimationV2,
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Serialize, Deserialize)]
pub struct AssignTrackParentDataV2 {
    #[serde(rename = "_childrenTracks")]
    pub children_tracks: Vec<String>,
    #[serde(rename = "_parentTrack")]
    pub parent_track: String,
    #[serde(rename = "_worldPositionStays")]
    #[serde(default, skip_serializing_if = "Not::not")]
    pub world_position_stays: bool,
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Serialize, Deserialize)]
pub struct AssignPlayerToTrackDataV2 {
    #[serde(rename = "_track")]
    pub track: String,
    #[serde(rename = "_target")]
    #[serde(default, skip_serializing_if = "PlayerObjectTarget::is_default")]
    pub target: PlayerObjectTarget,
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Serialize, FastDeserialize)]
pub struct AnimateComponentDataV2 {
    #[serde(rename = "_track")]
    pub track: String,
    #[serde(rename = "_duration")]
    #[serde(default, skip_serializing_if = "is_value_f::<{ 0f32.to_bits() }>")]
    pub duration: f32,
    #[serde(rename = "_easing")]
    #[serde(default = "NoodleEasing::linear", skip_serializing_if = "NoodleEasing::is_linear")]
    pub easing: NoodleEasing,
    #[serde(flatten)]
    pub components: HashMap<String, HashMap<String, PointDefinition>>
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "_type", content = "_data")]
pub enum CustomEventDataV2 {
    AnimateTrack(AnimateTrackDataV2),
    AssignPathAnimation(AssignPathAnimationDataV2),
    AssignTrackParent(AssignTrackParentDataV2),
    AssignPlayerToTrack(AssignPlayerToTrackDataV2),
    AnimateComponent(AnimateComponentDataV2),

    #[serde(untagged)]
    Unknown(serde_json::Value),
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Serialize)]
pub struct CustomEventV2 {
    #[serde(rename = "_time")]
    pub beat: Option<f32>,
    #[serde(flatten)]
    pub event: CustomEventDataV2,
}

impl CustomEventDataV2 {
    pub fn get_type(&self) -> Option<EventType> {
        Some(match self {
            Self::AnimateTrack(_) => EventType::AnimateTrack,
            Self::AssignPathAnimation(_) => EventType::AssignPathAnimation,
            Self::AssignTrackParent(_) => EventType::AssignTrackParent,
            Self::AssignPlayerToTrack(_) => EventType::AssignPlayerToTrack,
            Self::AnimateComponent(_) => EventType::AnimateComponent,
            Self::Unknown(_) => return None,
        })
    }
}

impl CustomEventV2 {
    pub fn event_type(&self) -> Option<EventType> {
        self.event.get_type()
    }
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Serialize, FastDeserialize)]
pub struct AnimationV2 {
    #[serde(rename = "_position")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<PointDefinition>,
    #[serde(rename = "_localPosition")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_position: Option<PointDefinition>,
    #[serde(rename = "_rotation")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation: Option<PointDefinition>,
    #[serde(rename = "_localRotation")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_rotation: Option<PointDefinition>,
    #[serde(rename = "_scale")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<PointDefinition>,
    #[serde(rename = "_definitePosition")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub definite_position: Option<PointDefinition>,
    #[serde(rename = "_dissolve")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dissolve: Option<PointDefinition>,
    #[serde(rename = "_dissolveArrow")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dissolve_arrow: Option<PointDefinition>,
    #[serde(rename = "_time")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time: Option<PointDefinition>,
    #[serde(rename = "_cuttable")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cuttable: Option<PointDefinition>,
    #[serde(rename = "_color")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<PointDefinition>,
    #[serde(rename = "_attenuation")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attenuation: Option<PointDefinition>,
    #[serde(rename = "_fogOffset")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fog_offset: Option<PointDefinition>,
    #[serde(rename = "_heightFogStartY")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height_fog_start_y: Option<PointDefinition>,
    #[serde(rename = "_heightFogHeight")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height_fog_height: Option<PointDefinition>,

    #[serde(flatten)]
    pub extra: Option<HashMap<String, PointDefinition>>,
}

pub(crate) type V2PropertyIter<'a> = PropertiesIter<'a, 15>;

impl AnimationV2 {
    pub fn iter_properties(&self) -> V2PropertyIter<'_> {
        PropertiesIter::new(
            [
                ("_position", self.position.as_ref()),
                ("_localPosition", self.local_position.as_ref()),
                ("_rotation", self.rotation.as_ref()),
                ("_localRotation", self.local_rotation.as_ref()),
                ("_scale", self.scale.as_ref()),
                ("_definitePosition", self.definite_position.as_ref()),
                ("_dissolve", self.dissolve.as_ref()),
                ("_dissolveArrow", self.dissolve_arrow.as_ref()),
                ("_time", self.time.as_ref()),
                ("_cuttable", self.cuttable.as_ref()),
                ("_color", self.color.as_ref()),
                ("_attenuation", self.attenuation.as_ref()),
                ("_fogOffset", self.fog_offset.as_ref()),
                ("_heightFogStartY", self.height_fog_start_y.as_ref()),
                ("_heightFogHeight", self.height_fog_height.as_ref()),
            ],
            self.extra.as_ref(),
        )
    }
}

const KNOWN: &[&str] = &[
    "AnimateTrack", "AssignPathAnimation", "AssignTrackParent",
    "AssignPlayerToTrack", "AnimateComponent",
];

struct DataSeed<'a>(&'a str);
impl<'de> DeserializeSeed<'de> for DataSeed<'_> {
    type Value = CustomEventDataV2;
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<Self::Value, D::Error> {
        use CustomEventDataV2 as E;
        Ok(match self.0 {
            "AnimateTrack" => E::AnimateTrack(Deserialize::deserialize(d)?),
            "AssignPathAnimation" => E::AssignPathAnimation(Deserialize::deserialize(d)?),
            "AssignTrackParent" => E::AssignTrackParent(Deserialize::deserialize(d)?),
            "AssignPlayerToTrack" => E::AssignPlayerToTrack(Deserialize::deserialize(d)?),
            "AnimateComponent" => E::AnimateComponent(Deserialize::deserialize(d)?),
            _ => return Err(D::Error::custom("unknown event type")),
        })
    }
}

impl<'de> Deserialize<'de> for CustomEventV2 {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = CustomEventV2;
            fn expecting(&self, f: &mut Formatter) -> std::fmt::Result {
                write!(f, "a v2 custom event")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<CustomEventV2, A::Error> {
                let mut beat: Option<f32> = None;
                let mut typ: Option<String> = None;
                let mut event: Option<CustomEventDataV2> = None;
                let mut data_first: Option<serde_json::Value> = None;
                let mut extra = serde_json::Map::new();

                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "_time" => beat = map.next_value()?,
                        "_type" => {
                            let t: String = map.next_value()?;
                            if KNOWN.contains(&t.as_str()) {
                                if let Some(v) = data_first.take() {
                                    event = Some(DataSeed(&t).deserialize(v).map_err(A::Error::custom)?);
                                }
                            }
                            typ = Some(t);
                        }
                        "_data" => match typ.as_deref() {
                            Some(t) if KNOWN.contains(&t) => {
                                event = Some(map.next_value_seed(DataSeed(t))?);
                            }
                            _ => data_first = Some(map.next_value()?),
                        },
                        _ => { extra.insert(key, map.next_value()?); }
                    }
                }

                let event = match event {
                    Some(e) => e,
                    None => {
                        if let Some(t) = typ { extra.insert("_type".into(), t.into()); }
                        if let Some(v) = data_first { extra.insert("_data".into(), v); }
                        CustomEventDataV2::Unknown(serde_json::Value::Object(extra))
                    }
                };
                Ok(CustomEventV2 { beat, event })
            }
        }
        d.deserialize_map(V)
    }
}
