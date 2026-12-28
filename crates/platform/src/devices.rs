//! What is being plugged in and pulled out, and how well the charger keeps up.
use windows::core::HSTRING;
use windows::Devices::Enumeration::DeviceInformation;
use windows::System::Power::{PowerManager, PowerSupplyStatus};

/// What kind of thing an interface stands for; a later one says more than an earlier one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Usb,
    Monitor,
    Scanner,
    Camera,
    Controller,
    /// USB that did not say what it is.
    Unknown,
}

/// The interface classes worth a word.
pub fn kind(class: u128, path: &str) -> Option<Kind> {
    Some(match class {
        0xa5dcbf10_6530_11d2_901f_00c04fb951ed => {
            if path.to_ascii_uppercase().contains("VID_0000&PID_000") {
                Kind::Unknown
            } else {
                Kind::Usb
            }
        }
        0xe6f07b5f_ee97_4a90_b076_33f57bf4eaa7 => Kind::Monitor,
        0x6bdd1fc6_810f_11d0_bec7_08002be2092f => Kind::Scanner,
        0xe5323777_f976_4f5b_9b55_b94699c46e44 => Kind::Camera,
        0xec87f1e3_c13b_4100_b5f7_8b84d54260cb => Kind::Controller,
        _ => return None,
    })
}

/// The name Windows shows for it, while it still knows. Blocks.
pub fn name(path: &str) -> Option<String> {
    let d = DeviceInformation::CreateFromIdAsync(&HSTRING::from(path)).ok()?.join().ok()?;
    Some(d.Name().ok()?.to_string()).filter(|n| !n.is_empty())
}

/// The charger gives less than the machine takes.
pub fn slow_charger() -> bool {
    PowerManager::PowerSupplyStatus().is_ok_and(|s| s == PowerSupplyStatus::Inadequate)
}
