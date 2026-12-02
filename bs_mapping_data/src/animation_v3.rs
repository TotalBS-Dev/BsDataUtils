use std::ops::Not;
use crate::{is_value_f, is_value_u};
use crate::smallvec_or_string;
use ahash::HashMap;
use serde::{Deserialize, Serialize};
use smallvec::SmallVec;
use crate::animation::{EventType, PlayerObjectTarget, PointDefinition, PropertiesIter};
use crate::easing::NoodleEasing;

#[cfg_attr(feature = "debug", derive(Debug))]
#[derive(Clone, Serialize, Deserialize)]
pub struct AnimateTrackDataV3 {
    #[serde(with = "smallvec_or_string")]
    pub track: SmallVec<[String; 3]>,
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
#[derive(Clone, Serialize, Deserialize)]
pub struct AssignPathAnimationDataV3 {
    #[serde(with = "smallvec_or_string")]
    pub track: SmallVec<[String; 3]>,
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
    pub children_tracks: SmallVec<[String; 3]>,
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
#[derive(Clone, Serialize, Deserialize)]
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
#[derive(Clone, Serialize, Deserialize)]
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
#[derive(Clone, Serialize, Deserialize)]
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