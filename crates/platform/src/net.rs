//! Connection, Wi-Fi networks, Bluetooth.
use crate::Post;
use std::sync::mpsc::{channel, Sender};
use std::time::Duration;
use windows::core::*;
use windows::Devices::Bluetooth::*;
use windows::Devices::Enumeration::*;
use windows::Devices::Radios::*;
use windows::Networking::Connectivity::*;
use windows::Win32::Devices::Bluetooth::*;
use windows::Win32::Foundation::*;
use windows::Win32::NetworkManagement::WiFi::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Wifi {
    pub ssid: String,
    /// 0–100.
    pub signal: u32,
    pub secure: bool,
    pub known: bool,
    pub connected: bool,
    /// What Windows calls it; not always the name of the network.
    pub profile: String,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Bluetooth {
    pub id: String,
    pub name: String,
    pub addr: u64,
    pub is_le: bool,
    pub connected: bool,
    pub battery: Option<u8>,
    pub gear: Gear,
}
/// What sort of thing a Bluetooth device is.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Gear {
    #[default]
    Other,
    Earbuds,
    Headphones,
    Speaker,
    Phone,
    Computer,
    Controller,
    Keyboard,
    Mouse,
}
/// From the class of device it announces (0 when it does not) and from its name, which alone tells
/// earbuds from headphones.
fn gear(class: u32, name: &str) -> Gear {
    let name = name.to_lowercase();
    let says = |words: &[&str]| words.iter().any(|w| name.contains(w));
    let (major, minor) = (class >> 8 & 0x1f, class >> 2 & 0x3f);
    match (major, minor) {
        (1, _) => Gear::Computer,
        (2, _) => Gear::Phone,
        _ if says(&["airpod", "earpod", "buds", "pods", "airbass", "airdopes", "tws"]) => Gear::Earbuds,
        (4, 5 | 7 | 10) => Gear::Speaker,
        (4, _) => Gear::Headphones,
        // A peripheral says what it is in two ways: the upper bits for typing and pointing.
        (5, m) if m & 0x10 != 0 => Gear::Keyboard,
        (5, m) if m & 0x20 != 0 => Gear::Mouse,
        (5, m) if matches!(m & 0x0f, 1 | 2) => Gear::Controller,
        _ if says(&["speaker", "soundbar", "boom", "jbl", "bose"]) => Gear::Speaker,
        _ if says(&["headphone", "headset"]) => Gear::Headphones,
        _ if says(&["phone"]) => Gear::Phone,
        _ if says(&["mouse"]) => Gear::Mouse,
        _ if says(&["keyboard"]) => Gear::Keyboard,
        _ if says(&["controller", "gamepad"]) => Gear::Controller,
        _ => Gear::Other,
    }
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Net {
    pub online: bool,
    /// Name of the connection; the network's name on Wi-Fi.
    pub name: String,
    pub wireless: bool,
    /// 0–4.
    pub bars: u8,
    /// `None`: this computer has no such radio.
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
    pub networks: Vec<Wifi>,
    /// Windows wants the location permission before it lists networks.
    pub blocked: bool,
    /// The network that could not be joined last time.
    pub failed: Option<String>,
    pub devices: Vec<Bluetooth>,
}
#[derive(Clone, Debug)]
pub enum Cmd {
    /// A Bluetooth device has connected or gone.
    Devices,
    Refresh,
    /// Look around for networks and devices.
    Scan,
    WifiPower(bool),
    BluetoothPower(bool),
    Connect(String, Option<String>),
    /// See whether joining this network has worked; so many looks are left.
    Check(String, u8),
    Disconnect,
    BtConnect(String, u64, bool),
    BtDisconnect(String, u64, bool),
}

fn radio(kind: RadioKind) -> Option<Radio> {
    Radio::GetRadiosAsync().ok()?.join().ok()?.into_iter().find(|r| r.Kind().is_ok_and(|k| k == kind))
}
fn power(kind: RadioKind, on: bool) {
    let _ = Radio::RequestAccessAsync().and_then(|a| a.join());
    if let Some(r) = radio(kind) {
        let _ = r.SetStateAsync(if on { RadioState::On } else { RadioState::Off }).and_then(|a| a.join());
    }
}

fn status(n: &mut Net) {
    (n.online, n.name, n.wireless, n.bars) = (false, String::new(), false, 0);
    let Ok(p) = NetworkInformation::GetInternetConnectionProfile() else { return };
    n.online = p.GetNetworkConnectivityLevel().is_ok_and(|l| l == NetworkConnectivityLevel::InternetAccess);
    n.wireless = p.IsWlanConnectionProfile().unwrap_or(false);
    n.name = p.ProfileName().map(|s| s.to_string()).unwrap_or_default();
    n.bars = p.GetSignalBars().and_then(|b| b.Value()).unwrap_or(4).min(4);
}

struct Wlan {
    handle: HANDLE,
    interface: GUID,
}
impl Wlan {
    fn open() -> Option<Wlan> {
        unsafe {
            let (mut v, mut h) = (0, HANDLE::default());
            if WlanOpenHandle(2, None, &mut v, &mut h) != 0 {
                return None;
            }
            let mut l = std::ptr::null_mut();
            let mut w = Wlan { handle: h, interface: GUID::zeroed() };
            if WlanEnumInterfaces(h, None, &mut l) != 0 || l.is_null() {
                return None;
            }
            let found = (*l).dwNumberOfItems > 0;
            if found {
                w.interface = (*l).InterfaceInfo[0].InterfaceGuid;
            }
            WlanFreeMemory(l as _);
            found.then_some(w)
        }
    }
    fn list(&self) -> std::result::Result<Vec<Wifi>, u32> {
        unsafe {
            let mut l = std::ptr::null_mut();
            let r = WlanGetAvailableNetworkList(self.handle, &self.interface, 0, None, &mut l);
            if r != 0 || l.is_null() {
                return Err(r);
            }
            let mut out: Vec<Wifi> = vec![];
            for n in std::slice::from_raw_parts((*l).Network.as_ptr(), (*l).dwNumberOfItems as usize) {
                let s = &n.dot11Ssid;
                let ssid = String::from_utf8_lossy(&s.ucSSID[..(s.uSSIDLength as usize).min(32)]).into_owned();
                if ssid.is_empty() {
                    continue;
                }
                let w = Wifi {
                    ssid,
                    signal: n.wlanSignalQuality,
                    secure: n.bSecurityEnabled.as_bool(),
                    known: n.dwFlags & 2 != 0,
                    connected: n.dwFlags & 1 != 0,
                    profile: crate::util::text(&n.strProfileName),
                };
                match out.iter_mut().find(|o| o.ssid == w.ssid) {
                    Some(o) => {
                        o.signal = o.signal.max(w.signal);
                        o.known |= w.known;
                        // Two different ones can have the same name. Better to ask for a password in vain.
                        o.secure |= w.secure;
                        if o.profile.is_empty() {
                            o.profile = w.profile;
                        }
                        o.connected |= w.connected;
                    }
                    None => out.push(w),
                }
            }
            WlanFreeMemory(l as _);
            out.sort_by_key(|w| (!w.connected, !w.known, std::cmp::Reverse(w.signal)));
            Ok(out)
        }
    }
    /// `true` when a new password is being tried.
    fn connect(&self, ssid: &str, password: Option<&str>) -> bool {
        let list = self.list().unwrap_or_default();
        // Gone since the list was shown.
        let Some(w) = list.iter().find(|w| w.ssid == ssid) else { return false };
        let save = |xml: String, replace: bool| unsafe {
            let mut why = 0;
            WlanSetProfile(self.handle, &self.interface, 0, &HSTRING::from(xml), None, replace, None, &mut why);
        };
        let name = match password {
            Some(p) => {
                save(profile(ssid, p), true);
                ssid
            }
            None if w.known => &w.profile,
            None if !w.secure => {
                save(profile(ssid, ""), false);
                ssid
            }
            None => return false,
        };
        let name = HSTRING::from(name);
        let c = WLAN_CONNECTION_PARAMETERS { wlanConnectionMode: wlan_connection_mode_profile, strProfile: PCWSTR(name.as_ptr()), dot11BssType: dot11_BSS_type_any, ..Default::default() };
        unsafe { WlanConnect(self.handle, &self.interface, &c, None) };
        password.is_some()
    }
    fn forget(&self, profile: &str) {
        unsafe {
            WlanDeleteProfile(self.handle, &self.interface, &HSTRING::from(profile), None);
        }
    }
}
impl Drop for Wlan {
    fn drop(&mut self) {
        unsafe {
            WlanCloseHandle(self.handle, None);
        }
    }
}
fn profile(ssid: &str, password: &str) -> String {
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let security = if password.is_empty() {
        "<authEncryption><authentication>open</authentication><encryption>none</encryption><useOneX>false</useOneX></authEncryption>".to_string()
    } else {
        format!("<authEncryption><authentication>WPA2PSK</authentication><encryption>AES</encryption><useOneX>false</useOneX></authEncryption><sharedKey><keyType>passPhrase</keyType><protected>false</protected><keyMaterial>{}</keyMaterial></sharedKey>", esc(password))
    };
    // Anybody can put up an open network with the same name, so those are never joined unasked.
    let mode = if password.is_empty() { "manual" } else { "auto" };
    let s = esc(ssid);
    format!("<?xml version=\"1.0\"?><WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\"><name>{s}</name><SSIDConfig><SSID><name>{s}</name></SSID></SSIDConfig><connectionType>ESS</connectionType><connectionMode>{mode}</connectionMode><MSM><security>{security}</security></MSM></WLANProfile>")
}

/// Says when a paired device's connection changes, for as long as the watcher is kept.
fn watch(selector: Result<HSTRING>, send: Sender<Cmd>) -> Result<DeviceWatcher> {
    let props: windows_collections::IIterable<HSTRING> = vec![h!("System.Devices.Aep.IsConnected").clone()].into();
    let w = DeviceInformation::CreateWatcherWithKindAqsFilterAndAdditionalProperties(&selector?, &props, DeviceInformationKind::AssociationEndpoint)?;
    // Windows reports changes only to a watcher that listens for arrivals too.
    w.Added(&windows::Foundation::TypedEventHandler::new(|_, _| Ok(())))?;
    let changed = send.clone();
    w.Updated(&windows::Foundation::TypedEventHandler::new(move |_, update: Ref<DeviceInformationUpdate>| {
        // Updates come for all sorts of things; reading every device anew is for connections only.
        let connection = update.as_ref().and_then(|u| u.Properties().ok()?.HasKey(h!("System.Devices.Aep.IsConnected")).ok()).unwrap_or(false);
        if !connection {
            return Ok(());
        }
        let _ = changed.send(Cmd::Devices);
        Ok(())
    }))?;
    w.Removed(&windows::Foundation::TypedEventHandler::new(move |_, _| {
        let _ = send.send(Cmd::Devices);
        Ok(())
    }))?;
    w.Start()?;
    Ok(w)
}

fn paired() -> Vec<Bluetooth> {
    const CONNECTED: &HSTRING = h!("System.Devices.Aep.IsConnected");
    const BATTERY: &HSTRING = h!("{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2");
    let ask = |selector: Result<HSTRING>| -> Result<Vec<Bluetooth>> {
        let props: windows_collections::IIterable<HSTRING> = vec![CONNECTED.clone()].into();
        let all = DeviceInformation::FindAllAsyncAqsFilterAndAdditionalProperties(&selector?, &props)?.join()?;
        Ok(all
            .into_iter()
            .filter_map(|d| {
                let on = d.Properties().ok()?.Lookup(CONNECTED).ok().and_then(|v| v.cast::<windows::Foundation::IReference<bool>>().ok()?.Value().ok()).unwrap_or(false);
                let id = d.Id().map(|s| s.to_string()).unwrap_or_default();
                let name = d.Name().ok()?.to_string();
                let is_le = id.to_lowercase().contains("bluetoothle");
                // Low energy devices have no class to ask for.
                let (class, addr) = if is_le {
                    let a = d.Id().and_then(|id| BluetoothLEDevice::FromIdAsync(&id)?.join()).and_then(|b| b.BluetoothAddress()).unwrap_or(0);
                    (0, a)
                } else {
                    d.Id()
                        .and_then(|id| BluetoothDevice::FromIdAsync(&id)?.join())
                        .map(|b| (b.ClassOfDevice().and_then(|c| c.RawValue()).unwrap_or(0), b.BluetoothAddress().unwrap_or(0)))
                        .unwrap_or((0, 0))
                };
                let gear = gear(class, &name);
                Some(Bluetooth { id, name, addr, is_le, connected: on, battery: None, gear })
            })
            .collect())
    };
    let mut out = ask(BluetoothDevice::GetDeviceSelectorFromPairingState(true)).unwrap_or_default();
    for d in ask(BluetoothLEDevice::GetDeviceSelectorFromPairingState(true)).unwrap_or_default() {
        match out.iter_mut().find(|o| o.name == d.name) {
            Some(o) => o.connected |= d.connected,
            None => out.push(d),
        }
    }
    // Battery levels hang on a driver-level device with a similar name.
    if out.iter().any(|d| d.connected) {
        let levels = || -> Result<Vec<(String, u8)>> {
            let props: windows_collections::IIterable<HSTRING> = vec![BATTERY.clone()].into();
            let all = DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(h!("System.Devices.DeviceInstanceId:~<\"BTH\""), &props, DeviceInformationKind::Device)?.join()?;
            Ok(all
                .into_iter()
                .filter_map(|d| {
                    let v = d.Properties().ok()?.Lookup(BATTERY).ok()?.cast::<windows::Foundation::IReference<u8>>().ok()?.Value().ok()?;
                    Some((d.Name().ok()?.to_string(), v))
                })
                .collect())
        };
        for (name, v) in levels().unwrap_or_default() {
            if let Some(d) = out.iter_mut().find(|d| d.connected && name.starts_with(&d.name)) {
                d.battery = Some(v.min(100));
            }
        }
    }
    out.retain(|d| !d.name.is_empty());
    out.sort_by_key(|d| (!d.connected, d.name.to_lowercase()));
    out
}

pub fn start(post: Post<Net>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let own = tx.clone();
    crate::util::thread("network", move || {
        let send = own.clone();
        let _ = NetworkInformation::NetworkStatusChanged(&NetworkStatusChangedEventHandler::new(move |_| {
            let _ = send.send(Cmd::Refresh);
            Ok(())
        }));
        for kind in [RadioKind::WiFi, RadioKind::Bluetooth] {
            if let Some(r) = radio(kind) {
                let send = own.clone();
                let _ = r.StateChanged(&windows::Foundation::TypedEventHandler::new(move |_, _| {
                    let _ = send.send(Cmd::Refresh);
                    Ok(())
                }));
                // Keep it: the event dies with the object.
                std::mem::forget(r);
            }
        }
        // Without this a device would be noticed only when somebody opens the list.
        let _watching = [BluetoothDevice::GetDeviceSelectorFromPairingState(true), BluetoothLEDevice::GetDeviceSelectorFromPairingState(true)].map(|s| watch(s, own.clone()).ok());
        let mut net = Net::default();
        let mut last = None;
        let mut cmd = Cmd::Refresh;
        loop {
            let scan = matches!(cmd, Cmd::Scan);
            // Also at the start, so that what is connected already is not taken for news later.
            let devices = scan || last.is_none() || matches!(cmd, Cmd::Devices);
            match cmd {
                Cmd::WifiPower(on) => power(RadioKind::WiFi, on),
                Cmd::BluetoothPower(on) => power(RadioKind::Bluetooth, on),
                Cmd::Connect(ssid, pw) => {
                    net.failed = None;
                    if Wlan::open().is_some_and(|w| w.connect(&ssid, pw.as_deref())) {
                        later(&own, 1500, Cmd::Check(ssid, 10));
                    }
                    later(&own, 2500, Cmd::Scan);
                }
                Cmd::Check(ssid, left) => {
                    if let Some(w) = Wlan::open() {
                        let on = w.list().is_ok_and(|l| l.iter().any(|w| w.ssid == ssid && w.connected));
                        if on {
                            later(&own, 0, Cmd::Scan);
                        } else if left > 0 {
                            later(&own, 1500, Cmd::Check(ssid, left - 1));
                        } else {
                            // A wrong password must not stay, or nobody would be asked for the right one.
                            w.forget(&ssid);
                            net.failed = Some(ssid);
                            later(&own, 0, Cmd::Scan);
                        }
                    }
                }
                Cmd::Disconnect => unsafe {
                    if let Some(w) = Wlan::open() {
                        WlanDisconnect(w.handle, &w.interface, None);
                    }
                    later(&own, 800, Cmd::Scan);
                },
                Cmd::BtConnect(id, addr, is_le) => {
                    bt_set_connected(&id, addr, is_le, true);
                    later(&own, 1000, Cmd::Devices);
                    later(&own, 2500, Cmd::Devices);
                }
                Cmd::BtDisconnect(id, addr, is_le) => {
                    bt_set_connected(&id, addr, is_le, false);
                    later(&own, 800, Cmd::Devices);
                    later(&own, 2000, Cmd::Devices);
                }
                _ => {}
            }
            status(&mut net);
            let on = |k| radio(k).map(|r| r.State().is_ok_and(|s| s == RadioState::On));
            (net.wifi, net.bluetooth) = (on(RadioKind::WiFi), on(RadioKind::Bluetooth));
            if scan {
                if let Some(w) = Wlan::open() {
                    unsafe { WlanScan(w.handle, &w.interface, None, None, None) };
                    match w.list() {
                        Ok(l) => (net.networks, net.blocked) = (l, false),
                        Err(e) => net.blocked = e == ERROR_ACCESS_DENIED.0,
                    }
                }
            }
            if devices || net.bluetooth != Some(true) {
                net.devices = if net.bluetooth == Some(true) { paired() } else { vec![] };
            }
            if last.as_ref() != Some(&net) {
                last = Some(net.clone());
                post(net.clone());
            }
            cmd = match rx.recv() {
                Ok(c) => c,
                Err(_) => break,
            };
        }
    });
    tx
}
fn later(tx: &Sender<Cmd>, ms: u64, c: Cmd) {
    let tx = tx.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(ms));
        let _ = tx.send(c);
    });
}

fn bt_set_connected(id: &str, addr: u64, is_le: bool, connect: bool) {
    let services: [GUID; 4] = [
        GUID::from_u128(0x0000110b_0000_1000_8000_00805f9b34fb), // A2DP Audio Sink
        GUID::from_u128(0x0000111e_0000_1000_8000_00805f9b34fb), // Hands-Free
        GUID::from_u128(0x00001108_0000_1000_8000_00805f9b34fb), // Headset
        GUID::from_u128(0x00001124_0000_1000_8000_00805f9b34fb), // HID
    ];
    if !is_le && addr != 0 {
        let mut info = BLUETOOTH_DEVICE_INFO { dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_INFO>() as u32, ..Default::default() };
        info.Address.Anonymous.ullLong = addr;
        let flag = if connect { BLUETOOTH_SERVICE_ENABLE } else { BLUETOOTH_SERVICE_DISABLE };
        unsafe {
            let _ = BluetoothGetDeviceInfo(None, &mut info);
            for svc in &services {
                let _ = BluetoothSetServiceState(None, &info, svc, flag);
            }
        }
    }
    if connect && !id.is_empty() {
        let h = HSTRING::from(id);
        if is_le {
            let _ = BluetoothLEDevice::FromIdAsync(&h).and_then(|a| a.join()).and_then(|d| d.RequestAccessAsync()?.join());
        } else {
            let _ = BluetoothDevice::FromIdAsync(&h).and_then(|a| a.join()).and_then(|d| d.RequestAccessAsync()?.join());
        }
    }
}

#[cfg(test)]
mod gear_tests {
    use super::*;
    #[test]
    fn each_kind_of_device_is_known() {
        let c = |major: u32, minor: u32| major << 8 | minor << 2;
        let got =
            [(c(2, 3), "OPPO F21 Pro"), (c(4, 6), "OnePlus Nord Buds 3r"), (c(4, 6), "WH-1000"), (c(4, 5), "ZEB-DAWN"), (0, "Boom Box"), (c(5, 0x20), "M1"), (0, "Thing")].map(|d| gear(d.0, d.1));
        assert_eq!(got, [Gear::Phone, Gear::Earbuds, Gear::Headphones, Gear::Speaker, Gear::Speaker, Gear::Mouse, Gear::Other]);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_cannot_break_the_profile() {
        let p = super::profile("a<b>&\"c", "p&<w");
        assert!(p.contains("<name>a&lt;b&gt;&amp;&quot;c</name>") && p.contains("<keyMaterial>p&amp;&lt;w</keyMaterial>"));
        let open = super::profile("open", "");
        assert!(!open.contains("sharedKey") && open.contains(">manual<") && p.contains(">auto<"));
    }
}
