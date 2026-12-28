//! Battery Service fallback on the existing Bluetooth watcher thread.
use super::{
    DeviceBattery, DeviceInformationKind, DeviceKind, Duration, HSTRING, Info, Instant, prop,
};
use std::collections::HashMap;
use windows::{
    Devices::{
        Bluetooth::{BluetoothCacheMode, GenericAttributeProfile::*},
        Enumeration::{DeviceAccessInformation, DeviceAccessStatus},
    },
    Storage::Streams::DataReader,
};

const CONTAINER: &str = "System.Devices.ContainerId";

#[derive(Default)]
pub(super) struct Fallback(HashMap<String, (Instant, Option<u8>)>);

impl Fallback {
    pub(super) fn fill(&mut self, connected: &mut [DeviceBattery]) {
        let missing = |d: &DeviceBattery| {
            d.percent.is_none()
                && matches!(
                    d.kind,
                    DeviceKind::Mouse
                        | DeviceKind::Keyboard
                        | DeviceKind::Headphones
                        | DeviceKind::Other
                )
        };
        self.0.retain(|id, (at, _)| {
            at.elapsed() < Duration::from_secs(300)
                && connected.iter().any(|d| d.id == *id && missing(d))
        });
        let mut pending = Vec::new();
        for d in connected.iter_mut().filter(|d| missing(d)) {
            if let Some((_, level)) = self.0.get(&d.id) {
                d.percent = *level;
            } else {
                pending.push(d);
            }
        }
        if pending.is_empty() {
            return;
        }

        // Query only registered Battery Service interfaces. No scan, pairing, or subscription.
        if let Ok(services) = services() {
            for info in services {
                let Some(id) = prop(&info, CONTAINER).and_then(|v| v.GetGuid().ok()) else {
                    continue;
                };
                let id = format!("{id:?}");
                if let Some(d) = pending
                    .iter_mut()
                    .find(|d| d.id == id && d.percent.is_none())
                {
                    d.percent = read(&info);
                }
            }
        }
        for d in pending {
            self.0.insert(d.id.clone(), (Instant::now(), d.percent));
        }
    }
}

fn services() -> windows::core::Result<windows::Devices::Enumeration::DeviceInformationCollection> {
    let query = GattDeviceService::GetDeviceSelectorFromUuid(GattServiceUuids::Battery()?)?;
    let keys: windows::Foundation::Collections::IIterable<HSTRING> =
        vec![HSTRING::from(CONTAINER)].into();
    Info::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(
        &query,
        &keys,
        DeviceInformationKind::DeviceInterface,
    )?
    .join()
}

fn read(info: &Info) -> Option<u8> {
    let id = info.Id().ok()?;
    if DeviceAccessInformation::CreateFromId(&id)
        .ok()?
        .CurrentStatus()
        .ok()?
        != DeviceAccessStatus::Allowed
    {
        return None;
    }
    let service = GattDeviceService::FromIdAsync(&id).ok()?.join().ok()?;
    let result = level(&service);
    let _ = service.Close();
    result
}

fn level(service: &GattDeviceService) -> Option<u8> {
    let uuid = GattCharacteristicUuids::BatteryLevel().ok()?;
    let result = service
        .GetCharacteristicsForUuidWithCacheModeAsync(uuid, BluetoothCacheMode::Cached)
        .ok()?
        .join()
        .ok()?;
    if result.Status().ok()? != GattCommunicationStatus::Success {
        return None;
    }
    let characteristic = result.Characteristics().ok()?.GetAt(0).ok()?;
    if !characteristic
        .CharacteristicProperties()
        .ok()?
        .contains(GattCharacteristicProperties::Read)
    {
        return None;
    }
    let reading = characteristic
        .ReadValueWithCacheModeAsync(BluetoothCacheMode::Uncached)
        .ok()?
        .join()
        .ok()?;
    if reading.Status().ok()? != GattCommunicationStatus::Success {
        return None;
    }
    let buffer = reading.Value().ok()?;
    if buffer.Length().ok()? != 1 {
        return None;
    }
    let value = DataReader::FromBuffer(&buffer).ok()?.ReadByte().ok()?;
    (value <= 100).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cached_levels_never_override_windows_or_imply_charging() {
        let mut fallback = Fallback::default();
        fallback.0.insert("a".into(), (Instant::now(), Some(72)));
        let mut list = [DeviceBattery {
            id: "a".into(),
            name: "Mouse".into(),
            percent: None,
            level: None,
            charging: false,
            kind: DeviceKind::Mouse,
        }];
        fallback.fill(&mut list);
        assert_eq!((list[0].percent, list[0].charging), (Some(72), false));
        list[0].percent = Some(60);
        fallback.fill(&mut list);
        assert_eq!(list[0].percent, Some(60));
        assert!(fallback.0.is_empty());
    }
}
