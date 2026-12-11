use crate::service::device::Device as ServiceDevice;
use crate::service::hass::{availability_topic, device_availability_topic, topic_safe_id};
use crate::version_info::govee_version;
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};

const MODEL: &str = "gv2mqtt";
const URL: &str = "https://github.com/wez/govee2mqtt";

#[derive(Serialize, Clone, Debug, Default)]
pub struct EntityConfig {
    #[serde(flatten)]
    pub availability: Availability,
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_class: Option<&'static str>,
    pub origin: Origin,
    pub device: Device,
    pub unique_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entity_category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

/// The topics that decide whether Home Assistant shows an entity as available.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Availability {
    /// Follows the bridge only, for entities that work while their device is off.
    #[default]
    Bridge,
    /// Follows the bridge and the device, so the entity goes unavailable when
    /// the device stops answering (e.g. it is unplugged).
    Device(String),
}

impl Availability {
    pub fn for_device(device: &ServiceDevice) -> Self {
        Self::Device(device_availability_topic(device))
    }
}

impl Serialize for Availability {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Topic {
            topic: String,
        }

        let mut map = serializer.serialize_map(None)?;
        match self {
            Self::Bridge => map.serialize_entry("availability_topic", &availability_topic())?,
            Self::Device(topic) => {
                // Home Assistant rejects `availability_topic` alongside `availability`.
                map.serialize_entry(
                    "availability",
                    &[
                        Topic {
                            topic: availability_topic(),
                        },
                        Topic {
                            topic: topic.clone(),
                        },
                    ],
                )?;
                map.serialize_entry("availability_mode", "all")?;
            }
        }
        map.end()
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct Origin {
    pub name: &'static str,
    pub sw_version: &'static str,
    pub url: &'static str,
}

impl Default for Origin {
    fn default() -> Self {
        Self {
            name: MODEL,
            sw_version: govee_version(),
            url: URL,
        }
    }
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Device {
    pub name: String,
    pub manufacturer: String,
    pub model: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sw_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggested_area: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub via_device: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub identifiers: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub connections: Vec<(String, String)>,
}

impl Device {
    pub fn for_device(device: &ServiceDevice) -> Self {
        Self {
            name: device.name(),
            manufacturer: "Govee".to_string(),
            model: device.sku.to_string(),
            sw_version: None,
            suggested_area: device.room_name().map(|s| s.to_string()),
            via_device: Some("gv2mqtt".to_string()),
            identifiers: vec![
                format!("gv2mqtt-{}", topic_safe_id(device)),
                /*
                device.computed_name(),
                device.id.to_string(),
                */
            ],
            connections: vec![],
        }
    }

    pub fn this_service() -> Self {
        Self {
            name: "Govee to MQTT".to_string(),
            manufacturer: "Wez Furlong".to_string(),
            model: "govee2mqtt".to_string(),
            sw_version: Some(govee_version().to_string()),
            suggested_area: None,
            via_device: None,
            identifiers: vec!["gv2mqtt".to_string()],
            connections: vec![],
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;

    /// Home Assistant refuses a config that has both `availability_topic` and
    /// `availability`, so a device entity must carry only the list.
    #[test]
    fn availability_serializes_one_form() {
        let bridge = serde_json::to_value(EntityConfig::default()).unwrap();
        assert_eq!(bridge["availability_topic"], "gv2mqtt/availability");
        assert!(bridge.get("availability").is_none());

        let device = serde_json::to_value(EntityConfig {
            availability: Availability::Device("gv2mqtt/abc/availability".to_string()),
            ..Default::default()
        })
        .unwrap();
        assert!(device.get("availability_topic").is_none());
        assert_eq!(
            device["availability"],
            serde_json::json!([
                {"topic": "gv2mqtt/availability"},
                {"topic": "gv2mqtt/abc/availability"},
            ])
        );
        assert_eq!(device["availability_mode"], "all");
    }
}
