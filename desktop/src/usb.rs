use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

pub const ADB_SERVER_ADDR: &str = "127.0.0.1:5037";
const ADB_CONNECT_TIMEOUT: Duration = Duration::from_millis(1500);
const ADB_IO_TIMEOUT: Duration = Duration::from_millis(2000);
const ADB_MAX_PAYLOAD_BYTES: usize = 64 * 1024;
const ADB_MAX_ERROR_BYTES: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UsbInterfaceMode {
    Rndis,
    Ncm,
    Adb,
}

impl UsbInterfaceMode {
    pub fn wifi_standard_tag(self) -> &'static str {
        match self {
            Self::Rndis => "usb_rndis",
            Self::Ncm => "usb_ncm",
            Self::Adb => "usb_adb",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsbInterfaceInfo {
    pub name: String,
    pub ip: Ipv4Addr,
    pub broadcast: Ipv4Addr,
    pub netmask: Ipv4Addr,
    pub speed_mbps: Option<u32>,
    pub mode: UsbInterfaceMode,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AdbReverseStatus {
    pub daemon_reachable: bool,
    pub connected_serials: Vec<String>,
    pub reversed_serials: Vec<String>,
}

fn is_excluded_virtual_or_non_usb(text_lower: &str) -> bool {
    text_lower.contains("vethernet")
        || text_lower.contains("hyper-v")
        || text_lower.contains("wsl")
        || text_lower.contains("virtualbox")
        || text_lower.contains("vmware")
        || text_lower.contains("docker")
        || text_lower.contains("tailscale")
        || text_lower.contains("zerotier")
        || text_lower.contains("loopback")
        || text_lower.contains("npcap")
        || text_lower.contains("wireguard")
        || text_lower.contains("openvpn")
        || text_lower.contains("tap-windows")
        || text_lower.contains("bluetooth")
}

fn contains_ncm_token(text_lower: &str) -> bool {
    text_lower.contains("usb ncm")
        || text_lower.contains("cdc ncm")
        || text_lower.contains("cdc-ncm")
        || text_lower.contains("ethernet/ncm")
        || text_lower
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|tok| {
                tok == "ncm"
                    || (tok.starts_with("ncm")
                        && tok.len() > 3
                        && tok[3..].bytes().all(|b| b.is_ascii_digit()))
            })
}

pub fn classify_usb_adapter(friendly_name: &str, description: &str) -> Option<UsbInterfaceMode> {
    let combined = format!(
        "{} {}",
        friendly_name.to_ascii_lowercase(),
        description.to_ascii_lowercase()
    );
    if is_excluded_virtual_or_non_usb(&combined) {
        return None;
    }
    if contains_ncm_token(&combined) {
        return Some(UsbInterfaceMode::Ncm);
    }
    if combined.contains("remote ndis")
        || combined.contains("rndis")
        || combined.contains("android")
        || combined.contains("usb ethernet")
        || combined.contains("usb tethering")
        || combined.contains("usblan")
    {
        return Some(UsbInterfaceMode::Rndis);
    }
    None
}

fn prefix_len_to_netmask(prefix_len: u8) -> Ipv4Addr {
    if prefix_len == 0 {
        Ipv4Addr::UNSPECIFIED
    } else if prefix_len >= 32 {
        Ipv4Addr::BROADCAST
    } else {
        Ipv4Addr::from(!0u32 << (32 - prefix_len))
    }
}

fn compute_broadcast(ip: Ipv4Addr, netmask: Ipv4Addr) -> Ipv4Addr {
    Ipv4Addr::from((u32::from(ip) & u32::from(netmask)) | !u32::from(netmask))
}

#[cfg(windows)]
mod win_iphlp {
    use super::*;
    use std::ffi::c_void;

    const AF_INET: u32 = 2;
    const GAA_FLAG_SKIP_ANYCAST: u32 = 0x0002;
    const GAA_FLAG_SKIP_MULTICAST: u32 = 0x0004;
    const GAA_FLAG_SKIP_DNS_SERVER: u32 = 0x0008;
    const ERROR_SUCCESS: u32 = 0;
    const ERROR_BUFFER_OVERFLOW: u32 = 111;
    const IF_OPER_STATUS_UP: i32 = 1;

    #[repr(C)]
    struct SockAddrIn {
        sin_family: u16,
        sin_port: u16,
        sin_addr: [u8; 4],
        sin_zero: [u8; 8],
    }

    #[repr(C)]
    struct SocketAddress {
        lp_sockaddr: *mut SockAddrIn,
        i_sockaddr_length: i32,
    }

    #[repr(C)]
    struct IpAdapterUnicastAddressLh {
        _alignment: u64,
        next: *mut IpAdapterUnicastAddressLh,
        address: SocketAddress,
        _prefix_origin: i32,
        _suffix_origin: i32,
        _dad_state: i32,
        _valid_lifetime: u32,
        _preferred_lifetime: u32,
        _lease_lifetime: u32,
        on_link_prefix_length: u8,
    }

    #[repr(C)]
    struct IpAdapterAddressesLh {
        _alignment: u64,
        next: *mut IpAdapterAddressesLh,
        _adapter_name: *mut u8,
        first_unicast_address: *mut IpAdapterUnicastAddressLh,
        _first_anycast_address: *mut c_void,
        _first_multicast_address: *mut c_void,
        _first_dns_server_address: *mut c_void,
        _dns_suffix: *mut u16,
        description: *mut u16,
        friendly_name: *mut u16,
        _physical_address: [u8; 8],
        _physical_address_length: u32,
        _flags: u32,
        _mtu: u32,
        _if_type: u32,
        oper_status: i32,
        _ipv6_if_index: u32,
        _zone_indices: [u32; 16],
        _first_prefix: *mut c_void,
        transmit_link_speed: u64,
        _receive_link_speed: u64,
    }

    #[link(name = "iphlpapi")]
    extern "system" {
        fn GetAdaptersAddresses(
            family: u32,
            flags: u32,
            reserved: *mut c_void,
            adapter_addresses: *mut IpAdapterAddressesLh,
            size_pointer: *mut u32,
        ) -> u32;
    }

    unsafe fn pwstr_to_string(ptr: *const u16) -> String {
        if ptr.is_null() {
            return String::new();
        }
        let mut len = 0usize;
        while len < 1024 && *ptr.add(len) != 0 {
            len += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
    }

    pub fn detect_windows_usb_interfaces() -> Vec<UsbInterfaceInfo> {
        let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
        let mut buf_len: u32 = 16 * 1024;
        let mut buf: Vec<u64>;

        let mut attempts = 0;
        loop {
            attempts += 1;
            if attempts > 4 || buf_len > 2 * 1024 * 1024 {
                return Vec::new();
            }
            let words = (buf_len as usize)
                .div_ceil(std::mem::size_of::<u64>())
                .max(1);
            buf = vec![0u64; words];
            buf_len = (words * std::mem::size_of::<u64>()) as u32;
            let ret = unsafe {
                GetAdaptersAddresses(
                    AF_INET,
                    flags,
                    std::ptr::null_mut(),
                    buf.as_mut_ptr().cast::<IpAdapterAddressesLh>(),
                    &mut buf_len,
                )
            };
            match ret {
                ERROR_SUCCESS => break,
                ERROR_BUFFER_OVERFLOW => continue,
                _ => return Vec::new(),
            }
        }

        let mut results = Vec::new();
        let mut curr = buf.as_ptr().cast::<IpAdapterAddressesLh>();
        while !curr.is_null() {
            let adapter = unsafe { &*curr };
            if adapter.oper_status == IF_OPER_STATUS_UP {
                let friendly = unsafe { pwstr_to_string(adapter.friendly_name) };
                let desc = unsafe { pwstr_to_string(adapter.description) };
                if let Some(mode) = classify_usb_adapter(&friendly, &desc) {
                    let speed_mbps = if adapter.transmit_link_speed > 0
                        && adapter.transmit_link_speed < u64::MAX
                    {
                        let mbps = adapter.transmit_link_speed / 1_000_000;
                        if mbps > 0 {
                            Some(mbps.min(u32::MAX as u64) as u32)
                        } else {
                            None
                        }
                    } else {
                        None
                    };

                    let mut uni = adapter.first_unicast_address;
                    while !uni.is_null() {
                        let uni_ref = unsafe { &*uni };
                        let sa_ptr = uni_ref.address.lp_sockaddr;
                        if !sa_ptr.is_null()
                            && uni_ref.address.i_sockaddr_length
                                >= std::mem::size_of::<SockAddrIn>() as i32
                        {
                            let sa = unsafe { &*sa_ptr };
                            if sa.sin_family as u32 == AF_INET {
                                let ip = Ipv4Addr::from(sa.sin_addr);
                                if !ip.is_loopback() && !ip.is_link_local() && !ip.is_unspecified()
                                {
                                    let prefix = if uni_ref.on_link_prefix_length == 0
                                        || uni_ref.on_link_prefix_length > 32
                                    {
                                        24
                                    } else {
                                        uni_ref.on_link_prefix_length
                                    };
                                    let netmask = prefix_len_to_netmask(prefix);
                                    let broadcast = compute_broadcast(ip, netmask);
                                    let display_name = if !desc.trim().is_empty() {
                                        desc.trim().to_string()
                                    } else {
                                        friendly.trim().to_string()
                                    };
                                    results.push(UsbInterfaceInfo {
                                        name: display_name,
                                        ip,
                                        broadcast,
                                        netmask,
                                        speed_mbps,
                                        mode,
                                    });
                                }
                            }
                        }
                        uni = uni_ref.next;
                    }
                }
            }
            curr = adapter.next;
        }

        results.sort_by(|a, b| a.ip.cmp(&b.ip).then_with(|| a.name.cmp(&b.name)));
        results.dedup_by(|a, b| a.ip == b.ip && a.mode == b.mode);
        results
    }
}

pub fn detect_usb_interfaces() -> Vec<UsbInterfaceInfo> {
    #[cfg(windows)]
    {
        win_iphlp::detect_windows_usb_interfaces()
    }
    #[cfg(not(windows))]
    {
        let Ok(ifaces) = if_addrs::get_if_addrs() else {
            return Vec::new();
        };
        let mut results = Vec::new();
        for iface in ifaces {
            if iface.is_loopback() {
                continue;
            }
            let lower = iface.name.to_ascii_lowercase();
            let mode = classify_usb_adapter(&iface.name, "").or_else(|| {
                if lower.starts_with("usb") || lower.starts_with("rndis") {
                    Some(UsbInterfaceMode::Rndis)
                } else if lower.starts_with("ncm") {
                    Some(UsbInterfaceMode::Ncm)
                } else {
                    None
                }
            });
            let Some(mode) = mode else {
                continue;
            };
            if let if_addrs::IfAddr::V4(v4) = iface.addr {
                let ip = v4.ip;
                if ip.is_loopback() || ip.is_link_local() || ip.is_unspecified() {
                    continue;
                }
                let netmask = v4.netmask;
                let broadcast = v4
                    .broadcast
                    .unwrap_or_else(|| compute_broadcast(ip, netmask));
                results.push(UsbInterfaceInfo {
                    name: iface.name,
                    ip,
                    broadcast,
                    netmask,
                    speed_mbps: None,
                    mode,
                });
            }
        }
        results.sort_by(|a, b| a.ip.cmp(&b.ip).then_with(|| a.name.cmp(&b.name)));
        results.dedup_by(|a, b| a.ip == b.ip && a.mode == b.mode);
        results
    }
}

pub fn is_usb_peer_ipv4_with_adb(
    ip: Ipv4Addr,
    ifaces: &[UsbInterfaceInfo],
    adb_enabled: bool,
) -> Option<UsbInterfaceMode> {
    if ip.is_loopback() {
        return adb_enabled.then_some(UsbInterfaceMode::Adb);
    }
    let peer_u32 = u32::from(ip);
    for iface in ifaces {
        let mask = u32::from(iface.netmask);
        if mask == 0 {
            continue;
        }
        if (peer_u32 & mask) == (u32::from(iface.ip) & mask) {
            return Some(iface.mode);
        }
    }
    None
}

#[cfg(test)]
pub fn is_usb_peer_ipv4(ip: Ipv4Addr, ifaces: &[UsbInterfaceInfo]) -> Option<UsbInterfaceMode> {
    is_usb_peer_ipv4_with_adb(ip, ifaces, true)
}

pub fn spawn_usb_interface_watcher(
    shared: Arc<StdMutex<Vec<UsbInterfaceInfo>>>,
    on_changed: Arc<dyn Fn(Vec<UsbInterfaceInfo>) + Send + Sync>,
    stop: Arc<AtomicBool>,
) {
    tokio::spawn(async move {
        let initial = tokio::task::spawn_blocking(detect_usb_interfaces)
            .await
            .unwrap_or_default();
        if let Ok(mut guard) = shared.lock() {
            *guard = initial.clone();
        }
        if !initial.is_empty() {
            on_changed(initial.clone());
        }
        let mut prev = initial;

        while !stop.load(Ordering::Relaxed) {
            tokio::time::sleep(Duration::from_secs(1)).await;
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let current = tokio::task::spawn_blocking(detect_usb_interfaces)
                .await
                .unwrap_or_default();
            if current != prev {
                if let Ok(mut guard) = shared.lock() {
                    *guard = current.clone();
                }
                prev = current.clone();
                on_changed(current);
            }
        }
    });
}

// ---- Native Tokio ADB Smartsocket Bridge (127.0.0.1:5037) ----

pub fn encode_adb_packet(cmd: &str) -> Vec<u8> {
    format!("{:04x}{cmd}", cmd.len()).into_bytes()
}

pub fn parse_adb_track_devices(payload: &str) -> Vec<String> {
    let mut serials = Vec::new();
    for line in payload.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(serial) = parts.next() else {
            continue;
        };
        let Some(state) = parts.next() else {
            continue;
        };
        if state == "device" && !serials.iter().any(|s| s == serial) {
            serials.push(serial.to_string());
        }
    }
    serials.sort();
    serials
}

async fn read_adb_status(stream: &mut TcpStream) -> Result<(), String> {
    let mut tag = [0u8; 4];
    tokio::time::timeout(ADB_IO_TIMEOUT, stream.read_exact(&mut tag))
        .await
        .map_err(|_| "ADB yanıt zaman aşımı".to_string())?
        .map_err(|e| format!("ADB yanıt okuma hatası: {e}"))?;

    match &tag {
        b"OKAY" => Ok(()),
        b"FAIL" => {
            let mut len_hex = [0u8; 4];
            tokio::time::timeout(ADB_IO_TIMEOUT, stream.read_exact(&mut len_hex))
                .await
                .map_err(|_| "ADB hata uzunluğu zaman aşımı".to_string())?
                .map_err(|e| format!("ADB hata uzunluğu okunamadı: {e}"))?;
            let len_str = std::str::from_utf8(&len_hex)
                .map_err(|_| "Geçersiz ADB hata uzunluğu".to_string())?;
            let msg_len = usize::from_str_radix(len_str, 16)
                .map_err(|_| "ADB hata uzunluğu ayrıştırılamadı".to_string())?
                .min(ADB_MAX_ERROR_BYTES);
            let mut msg_buf = vec![0u8; msg_len];
            if msg_len > 0 {
                tokio::time::timeout(ADB_IO_TIMEOUT, stream.read_exact(&mut msg_buf))
                    .await
                    .map_err(|_| "ADB hata gövdesi zaman aşımı".to_string())?
                    .map_err(|e| format!("ADB hata gövdesi okunamadı: {e}"))?;
            }
            Err(String::from_utf8_lossy(&msg_buf).into_owned())
        }
        _ => Err(format!(
            "Beklenmeyen ADB durum kodu: {}",
            String::from_utf8_lossy(&tag)
        )),
    }
}

async fn read_adb_len_prefixed_payload(stream: &mut TcpStream) -> Result<String, String> {
    let mut len_hex = [0u8; 4];
    tokio::time::timeout(ADB_IO_TIMEOUT, stream.read_exact(&mut len_hex))
        .await
        .map_err(|_| "ADB uzunluk başlığı zaman aşımı".to_string())?
        .map_err(|e| format!("ADB uzunluk başlığı okunamadı: {e}"))?;
    let len_str =
        std::str::from_utf8(&len_hex).map_err(|_| "Geçersiz ADB uzunluk başlığı".to_string())?;
    let payload_len = usize::from_str_radix(len_str, 16)
        .map_err(|_| "ADB uzunluk başlığı ayrıştırılamadı".to_string())?;
    if payload_len > ADB_MAX_PAYLOAD_BYTES {
        return Err(format!("ADB veri boyutu sınırı aşıldı: {payload_len}"));
    }
    let mut body = vec![0u8; payload_len];
    if payload_len > 0 {
        tokio::time::timeout(ADB_IO_TIMEOUT, stream.read_exact(&mut body))
            .await
            .map_err(|_| "ADB veri gövdesi zaman aşımı".to_string())?
            .map_err(|e| format!("ADB veri gövdesi okunamadı: {e}"))?;
    }
    Ok(String::from_utf8_lossy(&body).into_owned())
}

pub async fn setup_adb_reverse_on_addr(
    adb_addr: &str,
    serial: &str,
    ws_port: u16,
) -> Result<(), String> {
    let mut stream = tokio::time::timeout(ADB_CONNECT_TIMEOUT, TcpStream::connect(adb_addr))
        .await
        .map_err(|_| "ADB bağlantı zaman aşımı".to_string())?
        .map_err(|e| format!("ADB sunucusuna bağlanılamadı: {e}"))?;
    let _ = stream.set_nodelay(true);

    let transport_pkt = encode_adb_packet(&format!("host:transport:{serial}"));
    tokio::time::timeout(ADB_IO_TIMEOUT, stream.write_all(&transport_pkt))
        .await
        .map_err(|_| "ADB transport yazma zaman aşımı".to_string())?
        .map_err(|e| format!("ADB transport gönderilemedi: {e}"))?;
    read_adb_status(&mut stream).await?;

    let reverse_pkt = encode_adb_packet(&format!("reverse:forward:tcp:{ws_port};tcp:{ws_port}"));
    tokio::time::timeout(ADB_IO_TIMEOUT, stream.write_all(&reverse_pkt))
        .await
        .map_err(|_| "ADB reverse yazma zaman aşımı".to_string())?
        .map_err(|e| format!("ADB reverse gönderilemedi: {e}"))?;

    // AOSP ADB protocol sends TWO status responses for `reverse:*` commands:
    // 1st OKAY from host adb server, 2nd OKAY/FAIL from device adbd.
    read_adb_status(&mut stream).await?;
    read_adb_status(&mut stream).await?;
    Ok(())
}

pub async fn remove_adb_reverse_on_addr(
    adb_addr: &str,
    serial: &str,
    ws_port: u16,
) -> Result<(), String> {
    let mut stream = tokio::time::timeout(ADB_CONNECT_TIMEOUT, TcpStream::connect(adb_addr))
        .await
        .map_err(|_| "ADB bağlantı zaman aşımı".to_string())?
        .map_err(|e| format!("ADB sunucusuna bağlanılamadı: {e}"))?;
    let _ = stream.set_nodelay(true);

    let transport_pkt = encode_adb_packet(&format!("host:transport:{serial}"));
    tokio::time::timeout(ADB_IO_TIMEOUT, stream.write_all(&transport_pkt))
        .await
        .map_err(|_| "ADB transport yazma zaman aşımı".to_string())?
        .map_err(|e| format!("ADB transport gönderilemedi: {e}"))?;
    read_adb_status(&mut stream).await?;

    let kill_pkt = encode_adb_packet(&format!("reverse:killforward:tcp:{ws_port}"));
    tokio::time::timeout(ADB_IO_TIMEOUT, stream.write_all(&kill_pkt))
        .await
        .map_err(|_| "ADB killforward yazma zaman aşımı".to_string())?
        .map_err(|e| format!("ADB killforward gönderilemedi: {e}"))?;

    read_adb_status(&mut stream).await?;
    read_adb_status(&mut stream).await?;
    Ok(())
}

fn update_adb_status(
    slot: &Arc<StdMutex<AdbReverseStatus>>,
    next: AdbReverseStatus,
    on_device_changed: &Arc<dyn Fn(bool) + Send + Sync>,
) {
    let changed = if let Ok(mut guard) = slot.lock() {
        if *guard != next {
            *guard = next.clone();
            true
        } else {
            false
        }
    } else {
        false
    };
    if changed {
        on_device_changed(!next.reversed_serials.is_empty());
    }
}

async fn sleep_interruptible(total: Duration, stop: &AtomicBool, enabled: &AtomicBool) {
    let step = Duration::from_millis(250);
    let mut elapsed = Duration::ZERO;
    while elapsed < total {
        if stop.load(Ordering::Relaxed) || !enabled.load(Ordering::Relaxed) {
            break;
        }
        let nap = (total - elapsed).min(step);
        tokio::time::sleep(nap).await;
        elapsed += nap;
    }
}

pub fn spawn_adb_reverse_bridge(
    ws_port: u16,
    enabled: Arc<AtomicBool>,
    status: Arc<StdMutex<AdbReverseStatus>>,
    on_device_changed: Arc<dyn Fn(bool) + Send + Sync>,
    stop: Arc<AtomicBool>,
) {
    tokio::spawn(async move {
        let mut active_reversed: Vec<String> = Vec::new();

        while !stop.load(Ordering::Relaxed) {
            if !enabled.load(Ordering::Relaxed) {
                if !active_reversed.is_empty() {
                    for serial in active_reversed.drain(..) {
                        let _ = remove_adb_reverse_on_addr(ADB_SERVER_ADDR, &serial, ws_port).await;
                    }
                }
                update_adb_status(&status, AdbReverseStatus::default(), &on_device_changed);
                tokio::time::sleep(Duration::from_millis(500)).await;
                continue;
            }

            let conn =
                tokio::time::timeout(ADB_CONNECT_TIMEOUT, TcpStream::connect(ADB_SERVER_ADDR))
                    .await;
            let Ok(Ok(mut track_stream)) = conn else {
                active_reversed.clear();
                update_adb_status(&status, AdbReverseStatus::default(), &on_device_changed);
                sleep_interruptible(Duration::from_secs(4), &stop, &enabled).await;
                continue;
            };
            let _ = track_stream.set_nodelay(true);

            let track_pkt = encode_adb_packet("host:track-devices");
            if track_stream.write_all(&track_pkt).await.is_err()
                || read_adb_status(&mut track_stream).await.is_err()
            {
                active_reversed.clear();
                update_adb_status(&status, AdbReverseStatus::default(), &on_device_changed);
                sleep_interruptible(Duration::from_secs(4), &stop, &enabled).await;
                continue;
            }

            update_adb_status(
                &status,
                AdbReverseStatus {
                    daemon_reachable: true,
                    connected_serials: Vec::new(),
                    reversed_serials: Vec::new(),
                },
                &on_device_changed,
            );

            let mut peek_buf = [0u8; 1];
            loop {
                if stop.load(Ordering::Relaxed) || !enabled.load(Ordering::Relaxed) {
                    break;
                }
                match tokio::time::timeout(
                    Duration::from_millis(600),
                    track_stream.peek(&mut peek_buf),
                )
                .await
                {
                    Ok(Ok(0)) | Ok(Err(_)) => {
                        // ADB daemon disconnected or closed track-devices stream
                        active_reversed.clear();
                        update_adb_status(&status, AdbReverseStatus::default(), &on_device_changed);
                        break;
                    }
                    Ok(Ok(_)) => match read_adb_len_prefixed_payload(&mut track_stream).await {
                        Ok(payload) => {
                            let connected = parse_adb_track_devices(&payload);
                            active_reversed.retain(|s| connected.contains(s));
                            for serial in &connected {
                                if !active_reversed.contains(serial)
                                    && setup_adb_reverse_on_addr(ADB_SERVER_ADDR, serial, ws_port)
                                        .await
                                        .is_ok()
                                {
                                    active_reversed.push(serial.clone());
                                }
                            }
                            active_reversed.sort();
                            update_adb_status(
                                &status,
                                AdbReverseStatus {
                                    daemon_reachable: true,
                                    connected_serials: connected,
                                    reversed_serials: active_reversed.clone(),
                                },
                                &on_device_changed,
                            );
                        }
                        Err(_) => {
                            active_reversed.clear();
                            update_adb_status(
                                &status,
                                AdbReverseStatus::default(),
                                &on_device_changed,
                            );
                            break;
                        }
                    },
                    Err(_) => {
                        // Cancel-safe timeout tick to re-check `stop` / `enabled`
                    }
                }
            }

            if (!enabled.load(Ordering::Relaxed) || stop.load(Ordering::Relaxed))
                && !active_reversed.is_empty()
            {
                for serial in active_reversed.drain(..) {
                    let _ = remove_adb_reverse_on_addr(ADB_SERVER_ADDR, &serial, ws_port).await;
                }
                update_adb_status(&status, AdbReverseStatus::default(), &on_device_changed);
            }
            if !stop.load(Ordering::Relaxed) && enabled.load(Ordering::Relaxed) {
                sleep_interruptible(Duration::from_secs(2), &stop, &enabled).await;
            }
        }
    });
}

pub async fn remove_all_adb_reverses(
    status: &Arc<StdMutex<AdbReverseStatus>>,
    ws_port: u16,
) {
    if ws_port == 0 {
        return;
    }
    let serials: Vec<String> = {
        let mut guard = match status.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        let list = guard.reversed_serials.clone();
        guard.reversed_serials.clear();
        list
    };
    for serial in serials {
        let _ = tokio::time::timeout(
            Duration::from_millis(400),
            remove_adb_reverse_on_addr(ADB_SERVER_ADDR, &serial, ws_port),
        )
        .await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    #[test]
    fn classifies_rndis_and_ncm_adapters_and_excludes_virtual() {
        assert_eq!(
            classify_usb_adapter("Ethernet 3", "Remote NDIS based Internet Sharing Device"),
            Some(UsbInterfaceMode::Rndis)
        );
        assert_eq!(
            classify_usb_adapter("Ethernet 4", "USB NCM Host Device"),
            Some(UsbInterfaceMode::Ncm)
        );
        assert_eq!(
            classify_usb_adapter("USB Ethernet/NCM", ""),
            Some(UsbInterfaceMode::Ncm)
        );
        assert_eq!(
            classify_usb_adapter("Android USB Ethernet", "Android Network Adapter"),
            Some(UsbInterfaceMode::Rndis)
        );
        assert_eq!(
            classify_usb_adapter("vEthernet (WSL)", "Hyper-V Virtual Ethernet Adapter"),
            None
        );
        assert_eq!(classify_usb_adapter("Tailscale", "Tailscale Tunnel"), None);
        assert_eq!(
            classify_usb_adapter(
                "Bluetooth Network Connection",
                "Bluetooth Device (Personal Area Network)"
            ),
            None
        );
        assert_eq!(
            classify_usb_adapter("Wi-Fi", "Intel(R) Wi-Fi 6E AX211 160MHz"),
            None
        );
    }

    #[test]
    fn is_usb_peer_ipv4_matches_loopback_and_usb_subnets() {
        let ifaces = vec![
            UsbInterfaceInfo {
                name: "Remote NDIS".to_string(),
                ip: Ipv4Addr::new(192, 168, 42, 10),
                broadcast: Ipv4Addr::new(192, 168, 42, 255),
                netmask: Ipv4Addr::new(255, 255, 255, 0),
                speed_mbps: Some(425),
                mode: UsbInterfaceMode::Rndis,
            },
            UsbInterfaceInfo {
                name: "USB NCM Host Device".to_string(),
                ip: Ipv4Addr::new(192, 168, 137, 1),
                broadcast: Ipv4Addr::new(192, 168, 137, 255),
                netmask: Ipv4Addr::new(255, 255, 255, 0),
                speed_mbps: Some(5000),
                mode: UsbInterfaceMode::Ncm,
            },
        ];

        assert_eq!(
            is_usb_peer_ipv4(Ipv4Addr::LOCALHOST, &ifaces),
            Some(UsbInterfaceMode::Adb)
        );
        assert_eq!(
            is_usb_peer_ipv4(Ipv4Addr::new(192, 168, 42, 129), &ifaces),
            Some(UsbInterfaceMode::Rndis)
        );
        assert_eq!(
            is_usb_peer_ipv4(Ipv4Addr::new(192, 168, 137, 88), &ifaces),
            Some(UsbInterfaceMode::Ncm)
        );
        assert_eq!(
            is_usb_peer_ipv4(Ipv4Addr::new(192, 168, 1, 50), &ifaces),
            None
        );
        assert_eq!(
            is_usb_peer_ipv4_with_adb(Ipv4Addr::LOCALHOST, &ifaces, false),
            None
        );
    }

    #[test]
    fn adb_packet_framing_and_track_devices_parsing() {
        assert_eq!(
            encode_adb_packet("host:track-devices"),
            b"0012host:track-devices"
        );
        assert_eq!(
            encode_adb_packet("reverse:forward:tcp:45872;tcp:45872"),
            b"0023reverse:forward:tcp:45872;tcp:45872"
        );

        let sample = "TESTDEV000123456\tdevice\nFA7910300001\tunauthorized\nemulator-5554\toffline\nabc123\tdevice\n";
        assert_eq!(
            parse_adb_track_devices(sample),
            vec!["TESTDEV000123456".to_string(), "abc123".to_string()]
        );
    }

    #[test]
    fn detect_usb_interfaces_runs_safely_on_host() {
        let ifaces = detect_usb_interfaces();
        for iface in ifaces {
            assert!(!iface.ip.is_loopback());
            assert!(!iface.ip.is_unspecified());
        }
    }

    #[tokio::test]
    async fn adb_reverse_handles_double_okay_and_device_fail() {
        // Case 1: Happy path with Double-OKAY (host OKAY + device adbd OKAY)
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock adb");
        let addr = listener.local_addr().unwrap().to_string();

        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.expect("accept");
            let mut hdr = [0u8; 4];

            sock.read_exact(&mut hdr).await.unwrap();
            let len1 = usize::from_str_radix(std::str::from_utf8(&hdr).unwrap(), 16).unwrap();
            let mut cmd1 = vec![0u8; len1];
            sock.read_exact(&mut cmd1).await.unwrap();
            assert_eq!(cmd1, b"host:transport:TESTDEV000123456");
            sock.write_all(b"OKAY").await.unwrap();

            sock.read_exact(&mut hdr).await.unwrap();
            let len2 = usize::from_str_radix(std::str::from_utf8(&hdr).unwrap(), 16).unwrap();
            let mut cmd2 = vec![0u8; len2];
            sock.read_exact(&mut cmd2).await.unwrap();
            assert_eq!(cmd2, b"reverse:forward:tcp:45872;tcp:45872");
            // Send BOTH OKAY responses back-to-back (host + adbd)
            sock.write_all(b"OKAYOKAY").await.unwrap();
        });

        setup_adb_reverse_on_addr(&addr, "TESTDEV000123456", 45872)
            .await
            .expect("double-OKAY reverse should succeed");
        server.await.unwrap();

        // Case 2: Host returns OKAY, device adbd returns FAIL
        let listener_fail = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock adb fail");
        let addr_fail = listener_fail.local_addr().unwrap().to_string();

        let server_fail = tokio::spawn(async move {
            let (mut sock, _) = listener_fail.accept().await.expect("accept");
            let mut hdr = [0u8; 4];

            sock.read_exact(&mut hdr).await.unwrap();
            let len1 = usize::from_str_radix(std::str::from_utf8(&hdr).unwrap(), 16).unwrap();
            let mut cmd1 = vec![0u8; len1];
            sock.read_exact(&mut cmd1).await.unwrap();
            sock.write_all(b"OKAY").await.unwrap();

            sock.read_exact(&mut hdr).await.unwrap();
            let len2 = usize::from_str_radix(std::str::from_utf8(&hdr).unwrap(), 16).unwrap();
            let mut cmd2 = vec![0u8; len2];
            sock.read_exact(&mut cmd2).await.unwrap();
            // Host OKAY followed by device FAIL
            sock.write_all(b"OKAYFAIL000fdevice rejected")
                .await
                .unwrap();
        });

        let err = setup_adb_reverse_on_addr(&addr_fail, "TESTDEV000123456", 45872)
            .await
            .expect_err("device FAIL on 2nd status must return Err");
        assert!(err.contains("device rejected"), "unexpected error: {err}");
        server_fail.await.unwrap();
    }
}
