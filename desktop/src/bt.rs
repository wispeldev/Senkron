//! Zero-bloat Windows Bluetooth Classic RFCOMM/SPP server (`AF_BTH` WinSock2 FFI).
//!
//! Uses only inbox `ws2_32.dll` (zero extra crates, zero WinRT ABI bloat, zero external DLLs).
//! Framing is 4-byte big-endian length-prefixed (`[len: u32 BE][payload]`), carrying pre-trust
//! JSON (`hello`, `pair_*`, `ping`, `pong`) and mandatory post-trust `SKEN` AES-256-GCM frames.

use std::collections::VecDeque;
use std::io::{self, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex as StdMutex};
use std::time::Duration;
use tokio::sync::{mpsc, Notify};

pub const SENKRON_BT_SERVICE_UUID_STR: &str = "7e5e4b01-9c3a-4b7d-8f12-53454e4b524f";
pub const BT_FRAME_MAX_BYTES: usize = 6 * 1024 * 1024; // 6 MiB
const BT_CTRL_QUEUE_CAP: usize = 128;
const BT_BULK_QUEUE_CAP: usize = 16;

pub const AF_BTH: i32 = 32;
pub const BTHPROTO_RFCOMM: i32 = 3;
pub const BT_PORT_ANY: u32 = 0xFFFF_FFFF;
pub const NS_BTH: u32 = 16;
pub const RNRSERVICE_REGISTER: u32 = 0;
pub const RNRSERVICE_DELETE: u32 = 2;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

pub const SENKRON_BT_SERVICE_GUID: Guid = Guid {
    data1: 0x7e5e_4b01,
    data2: 0x9c3a,
    data3: 0x4b7d,
    data4: [0x8f, 0x12, 0x53, 0x45, 0x4e, 0x4b, 0x52, 0x4f],
};

/// Windows `<ws2bth.h>` `SOCKADDR_BTH` (`#pragma pack(1)`, exact size = 30 bytes).
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, Default)]
pub struct SockAddrBth {
    pub address_family: u16,
    pub bt_addr: u64,
    pub service_class_id: Guid,
    pub port: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BtServerAvailability {
    Listening { rfcomm_channel: u32 },
    Unavailable { reason: String },
}

pub enum BtTxItem {
    Json {
        payload: Vec<u8>,
        require_e2ee: bool,
    },
    Binary {
        inner_type: u8,
        payload: Vec<u8>,
        require_e2ee: bool,
    },
}

struct BtTxQueueState {
    ctrl: VecDeque<BtTxItem>,
    bulk: VecDeque<BtTxItem>,
    closed: bool,
}

/// Dual-lane bounded Bluetooth TX queue: control frames strictly preempt bulk frames,
/// and encryption happens inside the single writer OS thread right before `send()` so
/// `SKEN` `tx_counter` values are strictly monotonic on the wire.
pub struct BtTxQueue {
    state: StdMutex<BtTxQueueState>,
    tx_wake: Condvar,
    bulk_space: Notify,
}

impl Default for BtTxQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl BtTxQueue {
    pub fn new() -> Self {
        Self {
            state: StdMutex::new(BtTxQueueState {
                ctrl: VecDeque::with_capacity(32),
                bulk: VecDeque::with_capacity(BT_BULK_QUEUE_CAP),
                closed: false,
            }),
            tx_wake: Condvar::new(),
            bulk_space: Notify::new(),
        }
    }

    #[allow(clippy::result_unit_err)]
    pub fn push_ctrl(&self, item: BtTxItem) -> Result<(), ()> {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if st.closed || st.ctrl.len() >= BT_CTRL_QUEUE_CAP {
            return Err(());
        }
        st.ctrl.push_back(item);
        drop(st);
        self.tx_wake.notify_one();
        Ok(())
    }

    pub fn try_push_bulk(&self, item: BtTxItem) -> bool {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if st.closed || st.bulk.len() >= BT_BULK_QUEUE_CAP {
            return false;
        }
        st.bulk.push_back(item);
        drop(st);
        self.tx_wake.notify_one();
        true
    }

    #[allow(clippy::result_unit_err)]
    pub async fn push_bulk(&self, item: BtTxItem) -> Result<(), ()> {
        let mut pending = Some(item);
        loop {
            let notified = self.bulk_space.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            {
                let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
                if st.closed {
                    return Err(());
                }
                if st.bulk.len() < BT_BULK_QUEUE_CAP {
                    if let Some(it) = pending.take() {
                        st.bulk.push_back(it);
                        drop(st);
                        self.tx_wake.notify_one();
                    }
                    return Ok(());
                }
            }
            notified.await;
        }
    }

    pub fn close(&self) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.closed = true;
        drop(st);
        self.tx_wake.notify_all();
        self.bulk_space.notify_waiters();
    }

    fn pop_next_blocking(&self, timeout: Duration) -> Result<Option<BtTxItem>, ()> {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(item) = st.ctrl.pop_front() {
            return Ok(Some(item));
        }
        if let Some(item) = st.bulk.pop_front() {
            drop(st);
            self.bulk_space.notify_one();
            return Ok(Some(item));
        }
        if st.closed {
            return Err(());
        }
        let (mut st, _) = self
            .tx_wake
            .wait_timeout(st, timeout)
            .unwrap_or_else(|e| e.into_inner());
        if let Some(item) = st.ctrl.pop_front() {
            return Ok(Some(item));
        }
        if let Some(item) = st.bulk.pop_front() {
            drop(st);
            self.bulk_space.notify_one();
            return Ok(Some(item));
        }
        if st.closed {
            return Err(());
        }
        Ok(None)
    }
}

fn prepare_bt_wire_payload(
    item: BtTxItem,
    e2ee_slot: &StdMutex<Option<crate::crypto::E2eeSession>>,
) -> Option<Vec<u8>> {
    let (inner_type, payload, require_e2ee) = match item {
        BtTxItem::Json {
            payload,
            require_e2ee,
        } => (crate::protocol::E2EE_INNER_JSON, payload, require_e2ee),
        BtTxItem::Binary {
            inner_type,
            payload,
            require_e2ee,
        } => (inner_type, payload, require_e2ee),
    };
    let mut guard = e2ee_slot.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(ref mut e2ee) = *guard {
        e2ee.encrypt_frame(inner_type, &payload).ok()
    } else if require_e2ee {
        None
    } else {
        Some(payload)
    }
}

pub struct BtIncomingSession {
    pub peer_mac: String,
    pub rx: mpsc::Receiver<Vec<u8>>,
    pub tx: Arc<BtTxQueue>,
    pub e2ee_slot: Arc<StdMutex<Option<crate::crypto::E2eeSession>>>,
    pub close_signal: Arc<AtomicBool>,
}

/// Formats a Windows 48-bit `BTH_ADDR` (`u64`) as `"AA:BB:CC:DD:EE:FF"`.
pub fn format_bt_mac(bt_addr: u64) -> String {
    format!(
        "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
        (bt_addr >> 40) & 0xFF,
        (bt_addr >> 32) & 0xFF,
        (bt_addr >> 24) & 0xFF,
        (bt_addr >> 16) & 0xFF,
        (bt_addr >> 8) & 0xFF,
        bt_addr & 0xFF,
    )
}

/// Encodes a payload with a 4-byte big-endian length prefix (`1 <= len <= BT_FRAME_MAX_BYTES`).
pub fn encode_bt_frame(payload: &[u8]) -> Result<Vec<u8>, String> {
    let len = payload.len();
    if len == 0 {
        return Err("Bluetooth çerçevesi boş olamaz".to_string());
    }
    if len > BT_FRAME_MAX_BYTES {
        return Err(format!(
            "Bluetooth çerçevesi azami sınırı aşıyor ({len} > {BT_FRAME_MAX_BYTES})"
        ));
    }
    let mut out = Vec::with_capacity(4 + len);
    out.extend_from_slice(&(len as u32).to_be_bytes());
    out.extend_from_slice(payload);
    Ok(out)
}

/// Decodes a single 4-byte big-endian length-prefixed frame from any `std::io::Read`.
/// Rejects `len == 0` or `len > BT_FRAME_MAX_BYTES` with `io::ErrorKind::InvalidData`.
pub fn read_bt_frame_from_reader<R: Read>(r: &mut R) -> io::Result<Vec<u8>> {
    let mut hdr = [0u8; 4];
    r.read_exact(&mut hdr)?;
    let len = u32::from_be_bytes(hdr) as usize;
    if len == 0 || len > BT_FRAME_MAX_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Geçersiz Bluetooth çerçeve uzunluğu: {len}"),
        ));
    }
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf)?;
    Ok(buf)
}

#[cfg(windows)]
mod win_rfcomm {
    use super::*;
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::ptr::null_mut;
    use std::sync::atomic::AtomicUsize;

    const SOCK_STREAM: i32 = 1;
    const SOL_SOCKET: i32 = 0xFFFF;
    const SO_SNDBUF: i32 = 0x1001;
    const SO_RCVBUF: i32 = 0x1002;
    const SO_SNDTIMEO: i32 = 0x1005;
    const SD_BOTH: i32 = 2;
    const INVALID_SOCKET: usize = usize::MAX;
    const SOCKET_ERROR: i32 = -1;

    const WSAEAFNOSUPPORT: i32 = 10047;
    const WSAEPROTONOSUPPORT: i32 = 10043;
    const WSAENETDOWN: i32 = 10050;
    const WSAEADDRNOTAVAIL: i32 = 10049;
    const WSAEACCES: i32 = 10013;
    const WSASERVICE_NOT_FOUND: i32 = 10108;

    #[repr(C, align(8))]
    struct WsaData {
        _raw: [u8; 512],
    }

    #[repr(C)]
    struct SocketAddress {
        lp_sockaddr: *mut u8,
        i_sockaddr_length: i32,
    }

    #[repr(C)]
    struct CsAddrInfo {
        local_addr: SocketAddress,
        remote_addr: SocketAddress,
        i_socket_type: i32,
        i_protocol: i32,
    }

    #[repr(C)]
    struct WsaQuerySetW {
        dw_size: u32,
        lpsz_service_instance_name: *mut u16,
        lp_service_class_id: *mut Guid,
        lp_version: *mut c_void,
        lpsz_comment: *mut u16,
        dw_name_space: u32,
        lp_ns_provider_id: *mut Guid,
        lpsz_context: *mut u16,
        dw_number_of_protocols: u32,
        lpafp_protocols: *mut c_void,
        lpsz_query_string: *mut u16,
        dw_number_of_cs_addrs: u32,
        lpcsa_buffer: *mut CsAddrInfo,
        dw_output_flags: u32,
        lp_blob: *mut c_void,
    }

    #[repr(C)]
    struct FdSet {
        fd_count: u32,
        fd_array: [usize; 64],
    }

    #[repr(C)]
    struct TimeVal {
        tv_sec: i32,
        tv_usec: i32,
    }

    #[link(name = "ws2_32")]
    extern "system" {
        fn WSAStartup(w_version_requested: u16, lp_wsa_data: *mut WsaData) -> i32;
        fn WSACleanup() -> i32;
        fn WSAGetLastError() -> i32;
        fn socket(af: i32, sock_type: i32, protocol: i32) -> usize;
        fn bind(s: usize, name: *const u8, namelen: i32) -> i32;
        fn listen(s: usize, backlog: i32) -> i32;
        fn accept(s: usize, addr: *mut u8, addrlen: *mut i32) -> usize;
        fn getsockname(s: usize, name: *mut u8, namelen: *mut i32) -> i32;
        fn setsockopt(s: usize, level: i32, optname: i32, optval: *const u8, optlen: i32) -> i32;
        fn recv(s: usize, buf: *mut u8, len: i32, flags: i32) -> i32;
        fn send(s: usize, buf: *const u8, len: i32, flags: i32) -> i32;
        fn shutdown(s: usize, how: i32) -> i32;
        fn closesocket(s: usize) -> i32;
        fn select(
            nfds: i32,
            readfds: *mut FdSet,
            writefds: *mut FdSet,
            exceptfds: *mut FdSet,
            timeout: *const TimeVal,
        ) -> i32;
        fn WSASetServiceW(
            lpqs_reg_info: *const WsaQuerySetW,
            ess_operation: u32,
            dw_control_flags: u32,
        ) -> i32;
    }

    struct WsaGuard;

    impl WsaGuard {
        fn init() -> Result<Self, i32> {
            let mut data = WsaData { _raw: [0u8; 512] };
            let rc = unsafe { WSAStartup(0x0202, &mut data) };
            if rc != 0 {
                return Err(rc);
            }
            Ok(Self)
        }
    }

    impl Drop for WsaGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = WSACleanup();
            }
        }
    }

    /// Reference-counted WinSock handle: `shutdown_io()` wakes blocked I/O safely without
    /// freeing the handle; `closesocket()` runs once when all reader/writer threads exit.
    struct OwnedBtSocket {
        raw: AtomicUsize,
    }

    impl OwnedBtSocket {
        fn new(sock: usize) -> Self {
            Self {
                raw: AtomicUsize::new(sock),
            }
        }

        fn raw(&self) -> usize {
            self.raw.load(Ordering::Acquire)
        }

        fn shutdown_io(&self) {
            let s = self.raw.load(Ordering::Acquire);
            if s != INVALID_SOCKET {
                unsafe {
                    let _ = shutdown(s, SD_BOTH);
                }
            }
        }
    }

    impl Drop for OwnedBtSocket {
        fn drop(&mut self) {
            let s = self.raw.swap(INVALID_SOCKET, Ordering::AcqRel);
            if s != INVALID_SOCKET {
                unsafe {
                    let _ = shutdown(s, SD_BOTH);
                    let _ = closesocket(s);
                }
            }
        }
    }

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// RAII guard for Windows Bluetooth SDP registration (`WSASetServiceW`).
    /// Reconstructs pointers on the stack from owned fields so it is safely `Send` with
    /// zero self-referential pointers.
    struct SdpRegistrationGuard {
        service_name_w: Vec<u16>,
        comment_w: Vec<u16>,
        service_guid: Guid,
        local_addr: SockAddrBth,
        registered: bool,
    }

    impl SdpRegistrationGuard {
        fn register(local_addr: SockAddrBth) -> Result<Self, i32> {
            let mut guard = Self {
                service_name_w: to_wide_null("Senkron"),
                comment_w: to_wide_null("Senkron RFCOMM Sync"),
                service_guid: SENKRON_BT_SERVICE_GUID,
                local_addr,
                registered: false,
            };
            guard.call_wsa_set_service(RNRSERVICE_REGISTER)?;
            guard.registered = true;
            Ok(guard)
        }

        fn call_wsa_set_service(&mut self, operation: u32) -> Result<(), i32> {
            let mut addr_copy = self.local_addr;
            let mut csaddr = CsAddrInfo {
                local_addr: SocketAddress {
                    lp_sockaddr: (&mut addr_copy as *mut SockAddrBth).cast::<u8>(),
                    i_sockaddr_length: size_of::<SockAddrBth>() as i32,
                },
                remote_addr: SocketAddress {
                    lp_sockaddr: null_mut(),
                    i_sockaddr_length: 0,
                },
                i_socket_type: SOCK_STREAM,
                i_protocol: BTHPROTO_RFCOMM,
            };
            let mut guid_copy = self.service_guid;
            let qs = WsaQuerySetW {
                dw_size: size_of::<WsaQuerySetW>() as u32,
                lpsz_service_instance_name: self.service_name_w.as_mut_ptr(),
                lp_service_class_id: &mut guid_copy,
                lp_version: null_mut(),
                lpsz_comment: self.comment_w.as_mut_ptr(),
                dw_name_space: NS_BTH,
                lp_ns_provider_id: null_mut(),
                lpsz_context: null_mut(),
                dw_number_of_protocols: 0,
                lpafp_protocols: null_mut(),
                lpsz_query_string: null_mut(),
                dw_number_of_cs_addrs: 1,
                lpcsa_buffer: &mut csaddr,
                dw_output_flags: 0,
                lp_blob: null_mut(),
            };
            let rc = unsafe { WSASetServiceW(&qs, operation, 0) };
            if rc == SOCKET_ERROR {
                return Err(unsafe { WSAGetLastError() });
            }
            Ok(())
        }
    }

    impl Drop for SdpRegistrationGuard {
        fn drop(&mut self) {
            if self.registered {
                let _ = self.call_wsa_set_service(RNRSERVICE_DELETE);
                self.registered = false;
            }
        }
    }

    fn wait_readable(sock: usize, timeout_ms: i32) -> io::Result<bool> {
        let mut rfds = FdSet {
            fd_count: 1,
            fd_array: [0; 64],
        };
        rfds.fd_array[0] = sock;
        let tv = TimeVal {
            tv_sec: timeout_ms / 1000,
            tv_usec: (timeout_ms % 1000) * 1000,
        };
        let rc = unsafe { select(0, &mut rfds, null_mut(), null_mut(), &tv) };
        if rc == SOCKET_ERROR {
            let err = unsafe { WSAGetLastError() };
            return Err(io::Error::from_raw_os_error(err));
        }
        Ok(rc > 0)
    }

    struct BtSocketReader {
        sock: Arc<OwnedBtSocket>,
        close_signal: Arc<AtomicBool>,
    }

    impl Read for BtSocketReader {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if buf.is_empty() {
                return Ok(0);
            }
            loop {
                if self.close_signal.load(Ordering::Relaxed) {
                    return Err(io::Error::new(
                        io::ErrorKind::ConnectionAborted,
                        "Bluetooth oturumu kapatıldı",
                    ));
                }
                let s = self.sock.raw();
                if s == INVALID_SOCKET {
                    return Ok(0);
                }
                if !wait_readable(s, 100)? {
                    continue;
                }
                let to_read = buf.len().min(i32::MAX as usize) as i32;
                let n = unsafe { recv(s, buf.as_mut_ptr(), to_read, 0) };
                if n == 0 {
                    return Ok(0);
                }
                if n < 0 {
                    let err = unsafe { WSAGetLastError() };
                    return Err(io::Error::from_raw_os_error(err));
                }
                return Ok(n as usize);
            }
        }
    }

    fn send_all_socket(sock: &OwnedBtSocket, data: &[u8]) -> io::Result<()> {
        let s = sock.raw();
        if s == INVALID_SOCKET {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "Bluetooth soketi kapalı",
            ));
        }
        let mut offset = 0usize;
        while offset < data.len() {
            let remaining = (data.len() - offset).min(i32::MAX as usize) as i32;
            let n = unsafe { send(s, data.as_ptr().add(offset), remaining, 0) };
            if n <= 0 {
                let err = unsafe { WSAGetLastError() };
                return Err(io::Error::from_raw_os_error(err));
            }
            offset += n as usize;
        }
        Ok(())
    }

    fn tune_bt_client_socket(sock: usize) {
        let buf_sz: i32 = 64 * 1024;
        let snd_timeout_ms: u32 = 5000;
        unsafe {
            let _ = setsockopt(
                sock,
                SOL_SOCKET,
                SO_SNDBUF,
                (&buf_sz as *const i32).cast::<u8>(),
                size_of::<i32>() as i32,
            );
            let _ = setsockopt(
                sock,
                SOL_SOCKET,
                SO_RCVBUF,
                (&buf_sz as *const i32).cast::<u8>(),
                size_of::<i32>() as i32,
            );
            let _ = setsockopt(
                sock,
                SOL_SOCKET,
                SO_SNDTIMEO,
                (&snd_timeout_ms as *const u32).cast::<u8>(),
                size_of::<u32>() as i32,
            );
        }
    }

    fn spawn_bt_session_threads(client_sock: usize, peer_mac: String) -> BtIncomingSession {
        tune_bt_client_socket(client_sock);
        let shared_sock = Arc::new(OwnedBtSocket::new(client_sock));
        let close_signal = Arc::new(AtomicBool::new(false));
        let tx_queue = Arc::new(BtTxQueue::new());
        let e2ee_slot: Arc<StdMutex<Option<crate::crypto::E2eeSession>>> =
            Arc::new(StdMutex::new(None));

        let (rx_tx, rx) = mpsc::channel::<Vec<u8>>(32);

        // Reader thread: decodes 4B BE length-prefixed frames into `rx`
        let rx_sock = Arc::clone(&shared_sock);
        let rx_close = Arc::clone(&close_signal);
        let rx_tx_queue = Arc::clone(&tx_queue);
        let rx_wsa = WsaGuard::init().ok();
        let _ = std::thread::Builder::new()
            .name("senkron_bt_rx".to_string())
            .spawn(move || {
                let _wsa = rx_wsa;
                let mut reader = BtSocketReader {
                    sock: Arc::clone(&rx_sock),
                    close_signal: Arc::clone(&rx_close),
                };
                while !rx_close.load(Ordering::Relaxed) {
                    match read_bt_frame_from_reader(&mut reader) {
                        Ok(frame) => {
                            if rx_tx.blocking_send(frame).is_err() {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
                rx_close.store(true, Ordering::SeqCst);
                rx_tx_queue.close();
                rx_sock.shutdown_io();
                drop(reader);
                drop(rx_sock);
            });

        // Dual-lane writer thread: strictly prioritizes `ctrl` before `bulk` using Condvar
        // (zero Tokio `block_on`) and encrypts SKEN frames right before wire transmission.
        let tx_sock = Arc::clone(&shared_sock);
        let tx_close = Arc::clone(&close_signal);
        let tx_queue_worker = Arc::clone(&tx_queue);
        let tx_e2ee = Arc::clone(&e2ee_slot);
        let tx_wsa = WsaGuard::init().ok();
        let _ = std::thread::Builder::new()
            .name("senkron_bt_tx".to_string())
            .spawn(move || {
                let _wsa = tx_wsa;
                while !tx_close.load(Ordering::Relaxed) {
                    let item = match tx_queue_worker.pop_next_blocking(Duration::from_millis(120)) {
                        Ok(Some(it)) => it,
                        Ok(None) => continue,
                        Err(()) => break,
                    };
                    let Some(wire_payload) = prepare_bt_wire_payload(item, &tx_e2ee) else {
                        continue;
                    };
                    let Ok(framed) = encode_bt_frame(&wire_payload) else {
                        continue;
                    };
                    if send_all_socket(&tx_sock, &framed).is_err() {
                        break;
                    }
                }
                tx_queue_worker.close();
                tx_close.store(true, Ordering::SeqCst);
                tx_sock.shutdown_io();
                drop(tx_sock);
            });

        BtIncomingSession {
            peer_mac,
            rx,
            tx: tx_queue,
            e2ee_slot,
            close_signal,
        }
    }

    fn classify_unavailable_reason(wsa_err: i32, stage: &str) -> String {
        match wsa_err {
            WSAEAFNOSUPPORT | WSAEPROTONOSUPPORT => {
                "Bluetooth adaptörü veya RFCOMM desteği bulunamadı".to_string()
            }
            WSAENETDOWN | WSAEADDRNOTAVAIL | WSASERVICE_NOT_FOUND => {
                "Bluetooth radyosu kapalı veya hazır değil".to_string()
            }
            WSAEACCES => "Bluetooth servis erişimine izin verilmedi".to_string(),
            code => format!("Bluetooth başlatılamadı ({stage}, WSA {code})"),
        }
    }

    pub struct BtServerHandle {
        availability: BtServerAvailability,
        stop_flag: Arc<AtomicBool>,
        accept_thread: StdMutex<Option<std::thread::JoinHandle<()>>>,
        listen_sock: Option<Arc<OwnedBtSocket>>,
        // Dropped last so `closesocket` & `WSASetServiceW(DELETE)` always run before `WSACleanup`
        _wsa_guard: Option<WsaGuard>,
    }

    impl BtServerHandle {
        fn unavailable(reason: String, stop_flag: Arc<AtomicBool>) -> Self {
            Self {
                availability: BtServerAvailability::Unavailable { reason },
                stop_flag,
                accept_thread: StdMutex::new(None),
                listen_sock: None,
                _wsa_guard: None,
            }
        }

        pub fn availability(&self) -> &BtServerAvailability {
            &self.availability
        }

        pub fn is_available(&self) -> bool {
            matches!(self.availability, BtServerAvailability::Listening { .. })
        }

        pub fn rfcomm_channel(&self) -> Option<u32> {
            match self.availability {
                BtServerAvailability::Listening { rfcomm_channel } => Some(rfcomm_channel),
                BtServerAvailability::Unavailable { .. } => None,
            }
        }

        pub fn stop(&self) {
            self.stop_flag.store(true, Ordering::SeqCst);
            if let Some(ref s) = self.listen_sock {
                s.shutdown_io();
            }
            if let Ok(mut guard) = self.accept_thread.lock() {
                if let Some(handle) = guard.take() {
                    let _ = handle.join();
                }
            }
        }
    }

    impl Drop for BtServerHandle {
        fn drop(&mut self) {
            self.stop();
        }
    }

    pub fn start_bt_rfcomm_server(
        incoming_tx: mpsc::UnboundedSender<BtIncomingSession>,
        stop_flag: Arc<AtomicBool>,
    ) -> Result<BtServerHandle, String> {
        let wsa_guard = WsaGuard::init().map_err(|e| format!("WSAStartup başarısız (WSA {e})"))?;

        let sock = unsafe { socket(AF_BTH, SOCK_STREAM, BTHPROTO_RFCOMM) };
        if sock == INVALID_SOCKET {
            let err = unsafe { WSAGetLastError() };
            return Ok(BtServerHandle::unavailable(
                classify_unavailable_reason(err, "socket"),
                stop_flag,
            ));
        }
        let listen_sock = Arc::new(OwnedBtSocket::new(sock));

        // Do NOT force RFCOMM link-layer SO_BTH_AUTHENTICATE / SO_BTH_ENCRYPT on the listener
        // so Android's `createInsecureRfcommSocketToServiceRecord` fallback connects smoothly on
        // OEM stacks (e.g. Xiaomi/HyperOS). Senkron enforces mandatory SKEN AES-256-GCM at the app layer.

        let bind_addr = SockAddrBth {
            address_family: AF_BTH as u16,
            bt_addr: 0,
            service_class_id: Guid::default(),
            port: BT_PORT_ANY,
        };
        let bind_rc = unsafe {
            bind(
                sock,
                (&bind_addr as *const SockAddrBth).cast::<u8>(),
                size_of::<SockAddrBth>() as i32,
            )
        };
        if bind_rc == SOCKET_ERROR {
            let err = unsafe { WSAGetLastError() };
            return Ok(BtServerHandle::unavailable(
                classify_unavailable_reason(err, "bind"),
                stop_flag,
            ));
        }

        let mut local_addr = SockAddrBth::default();
        let mut local_len = size_of::<SockAddrBth>() as i32;
        let gsn_rc = unsafe {
            getsockname(
                sock,
                (&mut local_addr as *mut SockAddrBth).cast::<u8>(),
                &mut local_len,
            )
        };
        if gsn_rc == SOCKET_ERROR {
            let err = unsafe { WSAGetLastError() };
            return Ok(BtServerHandle::unavailable(
                classify_unavailable_reason(err, "getsockname"),
                stop_flag,
            ));
        }
        let rfcomm_channel = local_addr.port;

        let listen_rc = unsafe { listen(sock, 4) };
        if listen_rc == SOCKET_ERROR {
            let err = unsafe { WSAGetLastError() };
            return Ok(BtServerHandle::unavailable(
                classify_unavailable_reason(err, "listen"),
                stop_flag,
            ));
        }

        let sdp_guard = match SdpRegistrationGuard::register(local_addr) {
            Ok(g) => g,
            Err(err) => {
                return Ok(BtServerHandle::unavailable(
                    classify_unavailable_reason(err, "sdp"),
                    stop_flag,
                ));
            }
        };

        let thread_stop = Arc::clone(&stop_flag);
        let thread_sock = Arc::clone(&listen_sock);

        let accept_thread = std::thread::Builder::new()
            .name("senkron_bt_accept".to_string())
            .spawn(move || {
                // Keep SDP registration alive for the exact lifetime of the accept loop
                let _sdp = sdp_guard;
                let s = thread_sock.raw();

                while !thread_stop.load(Ordering::Relaxed) {
                    match wait_readable(s, 100) {
                        Ok(false) => continue,
                        Ok(true) => {}
                        Err(_) => break,
                    }
                    if thread_stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let mut peer_addr = SockAddrBth::default();
                    let mut peer_len = size_of::<SockAddrBth>() as i32;
                    let client = unsafe {
                        accept(
                            s,
                            (&mut peer_addr as *mut SockAddrBth).cast::<u8>(),
                            &mut peer_len,
                        )
                    };
                    if client == INVALID_SOCKET {
                        if thread_stop.load(Ordering::Relaxed) {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(50));
                        continue;
                    }
                    let peer_bt_addr = peer_addr.bt_addr;
                    let peer_mac = format_bt_mac(peer_bt_addr);
                    let session = spawn_bt_session_threads(client, peer_mac);
                    if let Err(e) = incoming_tx.send(session) {
                        e.0.close_signal.store(true, Ordering::SeqCst);
                        e.0.tx.close();
                        break;
                    }
                }
            })
            .map_err(|e| format!("Bluetooth dinleme iş parçacığı başlatılamadı: {e}"))?;

        Ok(BtServerHandle {
            availability: BtServerAvailability::Listening { rfcomm_channel },
            stop_flag,
            accept_thread: StdMutex::new(Some(accept_thread)),
            listen_sock: Some(listen_sock),
            _wsa_guard: Some(wsa_guard),
        })
    }
}

#[cfg(not(windows))]
mod non_win_rfcomm {
    use super::*;

    pub struct BtServerHandle {
        availability: BtServerAvailability,
        stop_flag: Arc<AtomicBool>,
    }

    impl BtServerHandle {
        pub fn availability(&self) -> &BtServerAvailability {
            &self.availability
        }

        pub fn is_available(&self) -> bool {
            false
        }

        pub fn rfcomm_channel(&self) -> Option<u32> {
            None
        }

        pub fn stop(&self) {
            self.stop_flag.store(true, Ordering::SeqCst);
        }
    }

    pub fn start_bt_rfcomm_server(
        _incoming_tx: mpsc::UnboundedSender<BtIncomingSession>,
        _stop_flag: Arc<AtomicBool>,
    ) -> Result<BtServerHandle, String> {
        Err("Yalnızca Windows üzerinde desteklenir".to_string())
    }
}

#[cfg(windows)]
pub use win_rfcomm::{start_bt_rfcomm_server, BtServerHandle};

#[cfg(not(windows))]
pub use non_win_rfcomm::{start_bt_rfcomm_server, BtServerHandle};

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn sockaddr_bth_packed_size_is_exact_30_bytes() {
        assert_eq!(std::mem::size_of::<Guid>(), 16);
        assert_eq!(std::mem::size_of::<SockAddrBth>(), 30);
        assert_eq!(BT_PORT_ANY, 0xFFFF_FFFF);
        assert_eq!(AF_BTH, 32);
        assert_eq!(BTHPROTO_RFCOMM, 3);
    }

    #[test]
    fn bt_frame_encode_decode_roundtrip_and_bounds() {
        let payload = br#"{"type":"hello","transport":"bt"}"#;
        let encoded = encode_bt_frame(payload).expect("valid frame");
        assert_eq!(&encoded[0..4], &(payload.len() as u32).to_be_bytes());
        assert_eq!(&encoded[4..], payload);

        let mut cursor = Cursor::new(encoded);
        let decoded = read_bt_frame_from_reader(&mut cursor).expect("decode roundtrip");
        assert_eq!(decoded, payload);

        // Multiple concatenated frames in one stream
        let f1 = encode_bt_frame(b"SKEN_FRAME_1").unwrap();
        let f2 = encode_bt_frame(b"SKEN_FRAME_2_LONGER").unwrap();
        let mut combined = Vec::new();
        combined.extend_from_slice(&f1);
        combined.extend_from_slice(&f2);
        let mut multi = Cursor::new(combined);
        assert_eq!(read_bt_frame_from_reader(&mut multi).unwrap(), b"SKEN_FRAME_1");
        assert_eq!(
            read_bt_frame_from_reader(&mut multi).unwrap(),
            b"SKEN_FRAME_2_LONGER"
        );

        // Empty payload rejected on encode & decode
        assert!(encode_bt_frame(&[]).is_err());
        let mut zero_cursor = Cursor::new(0u32.to_be_bytes());
        let err = read_bt_frame_from_reader(&mut zero_cursor).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);

        // > 6 MiB payload rejected on encode & decode
        let oversized = vec![0xAAu8; BT_FRAME_MAX_BYTES + 1];
        assert!(encode_bt_frame(&oversized).is_err());
        let mut over_cursor = Cursor::new(((BT_FRAME_MAX_BYTES + 1) as u32).to_be_bytes());
        let err = read_bt_frame_from_reader(&mut over_cursor).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);

        // Exact 6 MiB boundary accepted
        let max_ok = vec![0x55u8; BT_FRAME_MAX_BYTES];
        let encoded_max = encode_bt_frame(&max_ok).expect("6 MiB exact allowed");
        assert_eq!(encoded_max.len(), 4 + BT_FRAME_MAX_BYTES);
    }

    #[test]
    fn senkron_bt_uuid_guid_layout_matches_rfc4122() {
        let g = SENKRON_BT_SERVICE_GUID;
        let formatted = format!(
            "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            g.data1,
            g.data2,
            g.data3,
            g.data4[0],
            g.data4[1],
            g.data4[2],
            g.data4[3],
            g.data4[4],
            g.data4[5],
            g.data4[6],
            g.data4[7],
        );
        assert_eq!(formatted, SENKRON_BT_SERVICE_UUID_STR);
        assert_eq!(&g.data4[2..8], b"SENKRO");
    }

    #[test]
    fn format_bt_mac_formats_48bit_address_uppercase() {
        assert_eq!(format_bt_mac(0x0011_2233_4455), "00:11:22:33:44:55");
        assert_eq!(format_bt_mac(0xAA_BB_CC_DD_EE_FF), "AA:BB:CC:DD:EE:FF");
        assert_eq!(format_bt_mac(0), "00:00:00:00:00:00");
        // Upper 16 bits ignored cleanly
        assert_eq!(format_bt_mac(0xFFFF_0102_0304_0506), "01:02:03:04:05:06");
    }

    #[test]
    fn bt_tx_queue_ctrl_preempts_bulk_and_preserves_strict_sken_counter_order() {
        let queue = BtTxQueue::new();
        let token = "senkron-bt-test-token-0123456789";
        let n_a = "00112233445566778899aabbccddeeff";
        let n_b = "ffeeddccbbaa99887766554433221100";
        let tx_e2ee = crate::crypto::E2eeSession::derive(token, n_a, n_b).unwrap();
        let mut rx_e2ee = crate::crypto::E2eeSession::derive(token, n_b, n_a).unwrap();
        let e2ee_slot = StdMutex::new(Some(tx_e2ee));

        // Enqueue 3 bulk items first, then 2 control items
        assert!(queue.try_push_bulk(BtTxItem::Binary {
            inner_type: crate::protocol::E2EE_INNER_FILE_CHUNK,
            payload: b"bulk-1".to_vec(),
            require_e2ee: true,
        }));
        assert!(queue.try_push_bulk(BtTxItem::Binary {
            inner_type: crate::protocol::E2EE_INNER_FILE_CHUNK,
            payload: b"bulk-2".to_vec(),
            require_e2ee: true,
        }));
        assert!(queue.try_push_bulk(BtTxItem::Binary {
            inner_type: crate::protocol::E2EE_INNER_FILE_CHUNK,
            payload: b"bulk-3".to_vec(),
            require_e2ee: true,
        }));
        queue
            .push_ctrl(BtTxItem::Json {
                payload: br#"{"type":"ping","seq":1}"#.to_vec(),
                require_e2ee: true,
            })
            .unwrap();
        queue
            .push_ctrl(BtTxItem::Json {
                payload: br#"{"type":"ping","seq":2}"#.to_vec(),
                require_e2ee: true,
            })
            .unwrap();
        queue.close();

        let mut decrypted_order = Vec::new();
        let mut wire_counters = Vec::new();
        while let Ok(Some(item)) = queue.pop_next_blocking(Duration::from_millis(10)) {
            let wire = prepare_bt_wire_payload(item, &e2ee_slot).expect("encrypted SKEN");
            assert!(crate::crypto::is_sken_frame(&wire));
            let ctr = u64::from_be_bytes(wire[9..17].try_into().unwrap());
            wire_counters.push(ctr);
            let (inner_type, pt) = rx_e2ee.decrypt_frame(&wire).expect("in-order decrypt");
            decrypted_order.push((inner_type, pt));
        }

        // Strict monotonic SKEN counters 1..=5 despite ctrl preempting bulk
        assert_eq!(wire_counters, vec![1, 2, 3, 4, 5]);
        assert_eq!(
            decrypted_order,
            vec![
                (
                    crate::protocol::E2EE_INNER_JSON,
                    br#"{"type":"ping","seq":1}"#.to_vec()
                ),
                (
                    crate::protocol::E2EE_INNER_JSON,
                    br#"{"type":"ping","seq":2}"#.to_vec()
                ),
                (crate::protocol::E2EE_INNER_FILE_CHUNK, b"bulk-1".to_vec()),
                (crate::protocol::E2EE_INNER_FILE_CHUNK, b"bulk-2".to_vec()),
                (crate::protocol::E2EE_INNER_FILE_CHUNK, b"bulk-3".to_vec()),
            ]
        );

        // require_e2ee=true with no E2eeSession must drop safely
        let empty_slot = StdMutex::new(None);
        assert!(prepare_bt_wire_payload(
            BtTxItem::Json {
                payload: b"{}".to_vec(),
                require_e2ee: true,
            },
            &empty_slot,
        )
        .is_none());
        assert_eq!(
            prepare_bt_wire_payload(
                BtTxItem::Json {
                    payload: b"{\"type\":\"hello\"}".to_vec(),
                    require_e2ee: false,
                },
                &empty_slot,
            ),
            Some(b"{\"type\":\"hello\"}".to_vec())
        );
    }
}
