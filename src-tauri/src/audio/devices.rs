use cpal::traits::{DeviceTrait, HostTrait};
use serde::Serialize;

use super::AudioError;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InputDevice {
    pub name: String,
    pub is_default: bool,
}

pub(crate) fn device_name(device: &cpal::Device) -> Option<String> {
    device.description().ok().map(|d| d.name().to_owned())
}

pub fn list_input_devices() -> Result<Vec<InputDevice>, AudioError> {
    let host = cpal::default_host();
    let default_name = host.default_input_device().as_ref().and_then(device_name);
    let mut out: Vec<InputDevice> = host
        .input_devices()?
        .filter_map(|d| device_name(&d))
        .map(|name| InputDevice { is_default: Some(&name) == default_name.as_ref(), name })
        .collect();
    out.sort_by(|a, b| b.is_default.cmp(&a.is_default).then(a.name.cmp(&b.name)));
    out.dedup_by(|a, b| a.name == b.name);
    Ok(out)
}

/// Resolves the configured microphone. `None` means "system default".
pub(crate) fn resolve(host: &cpal::Host, name: Option<&str>) -> Result<cpal::Device, AudioError> {
    match name {
        None => host.default_input_device().ok_or(AudioError::NoDevice),
        Some(wanted) => host
            .input_devices()?
            .find(|d| device_name(d).as_deref() == Some(wanted))
            .ok_or_else(|| AudioError::DeviceMissing(wanted.to_owned())),
    }
}
