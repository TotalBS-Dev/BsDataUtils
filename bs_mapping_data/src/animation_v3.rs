use std::ops::Not;
use crate::{is_value_f, is_value_u};
use crate::smallvec_or_string;
use ahash::HashMap;
use serde::{Deserialize, Serialize};
use std::fmt::Formatter;
use fast_serde_flatten::FastDeserialize;
use serde::de::{DeserializeSeed, Deserializer, Error, MapAccess, Visitor};
use smallvec::SmallVec;
use crate::animation::{EventType, PlayerObjectTarget, PointDefinition, PropertiesIter};
use crate::easing::NoodleEasing;

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Serialize, FastDeserialize)]
pub struct AnimateTrackDataV3 {
    #[serde(with = "smallvec_or_string")]
    #[serde(default)]
    pub track: SmallVec<[String; 1]>,
    #[serde(default, skip_serializing_if = "is_value_f::<{ 0f32.to_bits() }>")]
    pub duration: f32,
    #[serde(default = "NoodleEasing::linear", skip_serializing_if = "NoodleEasing::is_linear")]
    pub easing: NoodleEasing,
    #[serde(default, skip_serializing_if = "is_value_u::<0>")]
    pub repeat: u32,
    #[serde(flatten)]
    pub properties: AnimationV3,
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Serialize, FastDeserialize)]
pub struct AssignPathAnimationDataV3 {
    #[serde(with = "smallvec_or_string")]
    #[serde(default)]
    pub track: SmallVec<[String; 1]>,
    #[serde(default, skip_serializing_if = "is_value_f::<{ 0f32.to_bits() }>")]
    pub duration: f32,
    #[serde(default = "NoodleEasing::linear", skip_serializing_if = "NoodleEasing::is_linear")]
    pub easing: NoodleEasing,
    #[serde(flatten)]
    pub properties: AnimationV3,
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssignTrackParentDataV3 {
    pub children_tracks: SmallVec<[String; 1]>,
    pub parent_track: String,
    #[serde(default, skip_serializing_if = "Not::not")]
    pub world_position_stays: bool,
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Serialize, Deserialize)]
pub struct AssignPlayerToTrackDataV3 {
    pub track: String,
    #[serde(default, skip_serializing_if = "PlayerObjectTarget::is_default")]
    pub target: PlayerObjectTarget,
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Serialize, FastDeserialize)]
pub struct AnimateComponentDataV3 {
    pub track: String,
    #[serde(default, skip_serializing_if = "is_value_f::<{ 0f32.to_bits() }>")]
    pub duration: f32,
    #[serde(default = "NoodleEasing::linear", skip_serializing_if = "NoodleEasing::is_linear")]
    pub easing: NoodleEasing,
    #[serde(flatten)]
    pub components: HashMap<String, HashMap<String, PointDefinition>>
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "t", content = "d")]
pub enum CustomEventDataV3 {
    AnimateTrack(AnimateTrackDataV3),
    AssignPathAnimation(AssignPathAnimationDataV3),
    AssignTrackParent(AssignTrackParentDataV3),
    AssignPlayerToTrack(AssignPlayerToTrackDataV3),
    AnimateComponent(AnimateComponentDataV3),

    #[serde(untagged)]
    Unknown(serde_json::Value),
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Serialize)]
pub struct CustomEventV3 {
    #[serde(rename = "b")]
    pub beat: Option<f32>,
    #[serde(flatten)]
    pub event: CustomEventDataV3,
}

impl CustomEventDataV3 {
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

impl CustomEventV3 {
    pub fn event_type(&self) -> Option<EventType> {
        self.event.get_type()
    }
}

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Serialize, FastDeserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnimationV3 {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<PointDefinition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset_position: Option<PointDefinition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation: Option<PointDefinition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset_world_rotation: Option<PointDefinition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<PointDefinition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_rotation: Option<PointDefinition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_position: Option<PointDefinition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub definite_position: Option<PointDefinition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dissolve: Option<PointDefinition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dissolve_arrow: Option<PointDefinition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time: Option<PointDefinition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interactable: Option<PointDefinition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<PointDefinition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attenuation: Option<PointDefinition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fog_offset: Option<PointDefinition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height_fog_start_y: Option<PointDefinition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height_fog_height: Option<PointDefinition>,

    #[serde(flatten)]
    pub extra: Option<HashMap<String, PointDefinition>>,
}

pub(crate) type V3PropertyIter<'a> = PropertiesIter<'a, 17>;

impl AnimationV3 {
    pub fn iter_properties(&self) -> V3PropertyIter<'_> {
        PropertiesIter::new(
            [
                ("position", self.position.as_ref()),
                ("offsetPosition", self.offset_position.as_ref()),
                ("rotation", self.rotation.as_ref()),
                ("offsetWorldRotation", self.offset_world_rotation.as_ref()),
                ("scale", self.scale.as_ref()),
                ("localRotation", self.local_rotation.as_ref()),
                ("localPosition", self.local_position.as_ref()),
                ("definitePosition", self.definite_position.as_ref()),
                ("dissolve", self.dissolve.as_ref()),
                ("dissolveArrow", self.dissolve_arrow.as_ref()),
                ("time", self.time.as_ref()),
                ("interactable", self.interactable.as_ref()),
                ("color", self.color.as_ref()),
                ("attenuation", self.attenuation.as_ref()),
                ("fogOffset", self.fog_offset.as_ref()),
                ("heightFogStartY", self.height_fog_start_y.as_ref()),
                ("heightFogHeight", self.height_fog_height.as_ref())
            ],
            self.extra.as_ref(),
        )
    }
}

const KNOWN_V3: &[&str] = &[
    "AnimateTrack", "AssignPathAnimation", "AssignTrackParent",
    "AssignPlayerToTrack", "AnimateComponent",
];

struct DataSeedV3<'a>(&'a str);
impl<'de> DeserializeSeed<'de> for DataSeedV3<'_> {
    type Value = CustomEventDataV3;
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<Self::Value, D::Error> {
        use CustomEventDataV3 as E;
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

impl<'de> Deserialize<'de> for CustomEventV3 {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = CustomEventV3;
            fn expecting(&self, f: &mut Formatter) -> std::fmt::Result {
                write!(f, "a v3 custom event")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<CustomEventV3, A::Error> {
                let mut beat: Option<f32> = None;
                let mut typ: Option<String> = None;
                let mut event: Option<CustomEventDataV3> = None;
                let mut data_first: Option<serde_json::Value> = None;
                let mut extra = serde_json::Map::new();

                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "b" => beat = map.next_value()?,
                        "t" => {
                            let t: String = map.next_value()?;
                            if KNOWN_V3.contains(&t.as_str()) {
                                if let Some(v) = data_first.take() {
                                    event = Some(DataSeedV3(&t).deserialize(v).map_err(A::Error::custom)?);
                                }
                            }
                            typ = Some(t);
                        }
                        "d" => match typ.as_deref() {
                            Some(t) if KNOWN_V3.contains(&t) => {
                                event = Some(map.next_value_seed(DataSeedV3(t))?);
                            }
                            _ => data_first = Some(map.next_value()?),
                        },
                        _ => { extra.insert(key, map.next_value()?); }
                    }
                }

                let event = match event {
                    Some(e) => e,
                    None => {
                        // Rebuild the object the untagged fallback used to capture.
                        // `lookup_event_type` reads "t" out of this, so it must be kept.
                        if let Some(t) = typ { extra.insert("t".into(), t.into()); }
                        if let Some(v) = data_first { extra.insert("d".into(), v); }
                        CustomEventDataV3::Unknown(serde_json::Value::Object(extra))
                    }
                };
                Ok(CustomEventV3 { beat, event })
            }
        }
        d.deserialize_map(V)
    }
}