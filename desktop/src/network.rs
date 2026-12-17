use crate::audio::WasapiLoopbackController;
use crate::crypto::{generate_e2ee_nonce, is_sken_frame, is_valid_e2ee_nonce, E2eeSession};
use crate::p2p::{
    build_punch_targets, build_signed_nostr_event, decode_skp2_packet, encode_skp2_packet,
    fragment_media_frame, fragment_reliable_message, probe_stun_with_socket,
    publish_nostr_event_to_relays, punch_udp_peer, run_nostr_offer_listener, run_suitability_test,
    IncomingOffer, MediaReassembler, NostrTicket, ReliableReassembler, Skp2Packet,
    SuitabilityReport, NOSTR_RELAYS, SKP2_MEDIA_KIND_SKAU, SKP2_MEDIA_KIND_SKSC,
};
use crate::protocol::{
    aimd_bitrate_step, decode_file_chunk, decode_screen_frame, encode_file_chunk,
    encode_rgba_clipboard_image, encode_rgba_clipboard_image_jpeg, encode_screen_frame,
    generate_pair_token, generate_pairing_challenge, guess_mime_type, initial_bitrate_for_link,
    is_screen_frame, now_epoch_ms, sanitize_file_name, transport_rank, CaptureRect,
    ClipboardItem, NoteCard, RemoteInputEvent, UdpBeacon, WifiLinkInfo, WsMessage,
    AUDIO_FRAME_HEADER_LEN, AUDIO_FRAME_MAGIC, BT_FILE_CHUNK_BYTES, BT_MAX_VIDEO_BITRATE_KBPS,
    BT_MAX_VIDEO_FPS, E2EE_INNER_FILE_CHUNK, E2EE_INNER_JSON, E2EE_INNER_SKAU, E2EE_INNER_SKSC,
    E2EE_PROTO_ALG, FILE_CHUNK_MAX_BYTES, PROTO_VERSION, SCREEN_CODEC_H264, SCREEN_CODEC_JPEG,
    SCREEN_SOURCE_WINDOWS, UDP_DISCOVERY_PORT, WS_PATH, WS_SERVER_PORT,
};
use crate::store::{NoteStore, PairedDevice, TransferRecord};
use futures_util::{SinkExt, StreamExt};
use serde::Serialize;
use sha2::{Digest, Sha256};
use socket2::{Domain, Protocol, SockRef, Socket, Type};
use std::collections::{HashMap, VecDeque};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex, OnceLock};
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::{mpsc, Mutex, Notify};
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::StatusCode;
use tokio_tungstenite::tungstenite::Message;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
pub struct ConnectedPeerView {
    pub device_id: String,
    pub device_name: String,
    pub platform: String,
    pub addr: String,
    pub transport: String,
    pub rtt_ms: Option<i64>,
    pub wifi_band: Option<String>,
    pub link_speed_mbps: Option<u32>,
    pub wifi_standard: Option<String>,
    pub trusted: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiscoveredPeerView {
    pub device_id: String,
    pub device_name: String,
    pub platform: String,
    pub ip: String,
    pub ws_port: u16,
    pub note_count: usize,
    pub connected: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PairedDeviceView {
    pub device_id: String,
    pub device_name: String,
    pub platform: String,
    pub last_ip: String,
    pub paired_at: i64,
    pub online: bool,
    pub rtt_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TransferView {
    pub record: TransferRecord,
    pub bytes_transferred: u64,
    pub speed_bps: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum UiEvent {
    Snapshot {
        device_id: String,
        device_name: String,
        local_ips: Vec<String>,
        ws_port: u16,
        data_dir: String,
        downloads_dir: String,
        clipboard_images_dir: String,
        auto_accept_files: bool,
        remote_access_enabled: bool,
        bluetooth_enabled: bool,
        adb_usb_bridge_enabled: bool,
        usb_detected: bool,
        adb_bridge_active: bool,
        bluetooth_available: bool,
        audio_enabled: bool,
        notes: Vec<NoteCard>,
        clipboard_items: Vec<ClipboardItem>,
        transfers: Vec<TransferView>,
        peers: Vec<ConnectedPeerView>,
        discovered: Vec<DiscoveredPeerView>,
        paired_devices: Vec<PairedDeviceView>,
    },
    NotesUpdated {
        notes: Vec<NoteCard>,
        source: String,
    },
    ClipboardUpdated {
        items: Vec<ClipboardItem>,
        remote_applied: Option<ClipboardItem>,
    },
    TransfersUpdated {
        transfers: Vec<TransferView>,
    },
    PeersUpdated {
        local_ips: Vec<String>,
        ws_port: u16,
        peers: Vec<ConnectedPeerView>,
        discovered: Vec<DiscoveredPeerView>,
        paired_devices: Vec<PairedDeviceView>,
    },
    ConnectStatus {
        ok: bool,
        message: String,
    },
    PairingChallenge {
        challenge_id: String,
        device_id: String,
        device_name: String,
        platform: String,
        peer_ip: String,
        correct_number: u8,
        expires_at: i64,
        ttl_ms: i64,
    },
    PairingFinished {
        challenge_id: String,
        status: String,
        reason: Option<String>,
    },
    ScreenFrame {
        source: u8,
        width: u16,
        height: u16,
        timestamp_ms: u64,
        rgba_bytes: Vec<u8>,
    },
    ScreenStatus {
        active: bool,
        direction: String,
        width: Option<u16>,
        height: Option<u16>,
        fps: Option<u8>,
        codec: Option<String>,
        bitrate_kbps: Option<u32>,
        wifi_band: Option<String>,
        link_speed_mbps: Option<u32>,
        wifi_standard: Option<String>,
        rtt_ms: Option<u32>,
        message: Option<String>,
    },
    ScreenDimChanged {
        pc_dimmed: bool,
    },
    SuitabilityResult {
        report: SuitabilityReport,
    },
    RemoteAccessChanged {
        enabled: bool,
    },
    AudioStateChanged {
        enabled: bool,
    },
    TransportStateChanged {
        usb_detected: bool,
        adb_bridge_active: bool,
        bluetooth_available: bool,
        bluetooth_enabled: bool,
        adb_usb_bridge_enabled: bool,
    },
}

#[derive(Clone)]
struct ActivePairingChallenge {
    challenge_id: String,
    device_id: String,
    device_name: String,
    platform: String,
    correct_number: u8,
    expires_at: i64,
}

#[derive(Clone)]
enum OutboundBinItem {
    FileChunk(Vec<u8>),
    OrderedCtrl(Box<WsMessage>),
}

#[derive(Clone)]
struct PeerSession {
    ctrl_tx: mpsc::UnboundedSender<WsMessage>,
    bin_tx: mpsc::Sender<OutboundBinItem>,
    screen_tx: mpsc::Sender<Vec<u8>>,
    audio_tx: mpsc::Sender<Vec<u8>>,
    device_id: Option<String>,
    device_name: String,
    platform: String,
    addr: String,
    transport: String,
    rtt_ms: Option<i64>,
    wifi_band: Option<String>,
    link_speed_mbps: Option<u32>,
    wifi_standard: Option<String>,
    trusted: bool,
    local_e2ee_nonce: String,
    remote_e2ee_nonce: Option<String>,
    e2ee: Arc<StdMutex<Option<E2eeSession>>>,
    active_challenge: Option<ActivePairingChallenge>,
    disconnect_notify: Arc<Notify>,
    connected_at: std::time::Instant,
    last_rx_at: std::time::Instant,
    draining: bool,
}

fn tune_tcp_stream_for_transport(stream: &TcpStream, is_usb: bool) {
    let _ = stream.set_nodelay(true);
    let sock_ref = SockRef::from(stream);
    let _ = sock_ref.set_nodelay(true);
    let buf_bytes = if is_usb { 512 * 1024 } else { 256 * 1024 };
    let _ = sock_ref.set_send_buffer_size(buf_bytes);
    let _ = sock_ref.set_recv_buffer_size(buf_bytes);
}

#[derive(Clone)]
struct DiscoveredEntry {
    device_id: String,
    device_name: String,
    platform: String,
    ip: String,
    ws_port: u16,
    note_count: usize,
    last_seen_ms: i64,
    last_dial_ms: i64,
}

#[derive(Clone, Default)]
struct LiveTransferProgress {
    bytes_transferred: u64,
    speed_bps: f64,
    last_emit_ms: i64,
}

struct OutboundTransferState {
    conn_id: u64,
    transfer_uuid: Uuid,
    file_path: PathBuf,
    file_size: u64,
    ctrl_tx: mpsc::UnboundedSender<WsMessage>,
    bin_tx: mpsc::Sender<OutboundBinItem>,
    cancel_flag: Arc<AtomicBool>,
}

struct InboundTransferState {
    conn_id: u64,
    transfer_id: String,
    file_name: String,
    file_size: u64,
    expected_sha256: String,
    accepted: bool,
    bytes_received: u64,
    part_path: PathBuf,
    file_handle: Option<File>,
    hasher: Sha256,
    started_at_ms: i64,
    ctrl_tx: mpsc::UnboundedSender<WsMessage>,
}

struct RawIncomingScreenFrame {
    codec: u8,
    source: u8,
    width: u16,
    height: u16,
    timestamp_ms: u64,
    payload: Vec<u8>,
}

fn default_bitrate_for_width(max_width: u16) -> u32 {
    if max_width <= 1280 {
        4500
    } else if max_width <= 1600 {
        7000
    } else {
        10_000
    }
}

type RepaintCallback = Arc<dyn Fn() + Send + Sync>;
type ClipboardCallback = Arc<dyn Fn(ClipboardItem) + Send + Sync>;
type SecondDisplayMeta = (Option<String>, Option<String>, bool, bool);
type LocalIpCacheEntry = (std::time::Instant, Vec<String>);

struct ChunkWriteJob {
    file: File,
    hasher: Sha256,
    prev_bytes: u64,
    file_size: u64,
    started_at_ms: i64,
    ctrl: mpsc::UnboundedSender<WsMessage>,
    part: PathBuf,
}

pub struct SyncEngine {
    pub store: Arc<Mutex<NoteStore>>,
    pub ws_port: u16,
    pub log_pairing_for_test: bool,
    pub pairing_ttl_ms: i64,
    pub auto_accept_files: Arc<AtomicBool>,
    pub remote_access_enabled: Arc<AtomicBool>,
    pub bluetooth_enabled: Arc<AtomicBool>,
    pub adb_usb_bridge_enabled: Arc<AtomicBool>,
    pub usb_detected: Arc<AtomicBool>,
    pub adb_bridge_active: Arc<AtomicBool>,
    pub bluetooth_available: Arc<AtomicBool>,
    pub audio_enabled: Arc<AtomicBool>,
    audio_ctrl: StdMutex<WasapiLoopbackController>,
    audio_senders: Arc<StdMutex<HashMap<u64, mpsc::Sender<Vec<u8>>>>>,
    usb_ifaces: Arc<StdMutex<Vec<crate::usb::UsbInterfaceInfo>>>,
    adb_status: Arc<StdMutex<crate::usb::AdbReverseStatus>>,
    usb_listeners_started: AtomicBool,
    usb_stop_flag: Arc<AtomicBool>,
    usb_burst_notify: Arc<Notify>,
    bt_listener_started: AtomicBool,
    bt_probe_started: AtomicBool,
    bt_stop_flag: Arc<AtomicBool>,
    bt_server_handle: StdMutex<Option<crate::bt::BtServerHandle>>,
    nostr_rooms: Arc<Mutex<Vec<(String, String)>>>,
    nostr_rooms_notify: Arc<Notify>,
    p2p_listener_started: AtomicBool,
    p2p_stop_flag: StdMutex<Arc<AtomicBool>>,
    shutdown_notify: Arc<Notify>,
    sessions: Arc<Mutex<HashMap<u64, PeerSession>>>,
    discovered: Arc<Mutex<HashMap<String, DiscoveredEntry>>>,
    outbound_files: Arc<Mutex<HashMap<String, OutboundTransferState>>>,
    inbound_files: Arc<Mutex<HashMap<String, InboundTransferState>>>,
    live_progress: Arc<Mutex<HashMap<String, LiveTransferProgress>>>,
    next_conn_id: AtomicU64,
    pc_share_gen: AtomicU64,
    pc_share_active: AtomicBool,
    media_grace_gen: AtomicU64,
    second_display_extend_epoch: AtomicU64,
    pc_keyframe_requested: Arc<AtomicBool>,
    rx_keyframe_needed: AtomicBool,
    active_share_direction: StdMutex<String>,
    active_second_display_meta: StdMutex<Option<SecondDisplayMeta>>,
    active_second_display_source: StdMutex<Option<SecondDisplaySource>>,
    active_input_target_rect: Arc<StdMutex<Option<CaptureRect>>>,
    active_input_target_hwnd: Arc<StdMutex<Option<isize>>>,
    window_focus_and_return: Arc<AtomicBool>,
    latest_rx_screen: Arc<StdMutex<VecDeque<RawIncomingScreenFrame>>>,
    rx_screen_notify: Arc<Notify>,
    screen_decoder_started: AtomicBool,
    ui_tx: mpsc::UnboundedSender<UiEvent>,
    repaint_cb: Arc<StdMutex<Option<RepaintCallback>>>,
    pair_wake_cb: StdMutex<Option<RepaintCallback>>,
    ui_hidden: Arc<AtomicBool>,
    remote_clipboard_cb: StdMutex<Option<ClipboardCallback>>,
}

#[derive(Debug, Clone)]
pub enum SecondDisplaySource {
    Monitor {
        device_name: String,
        label: String,
        rect: CaptureRect,
    },
    Window {
        hwnd: isize,
        title: String,
        rect: CaptureRect,
    },
}

impl SyncEngine {
    pub fn new_with_options(
        store: NoteStore,
        ws_port: u16,
        ui_tx: mpsc::UnboundedSender<UiEvent>,
        log_pairing_for_test: bool,
        pairing_ttl_ms: i64,
    ) -> Arc<Self> {
        let remote_enabled = store.remote_access_enabled;
        let bt_enabled = store.bluetooth_enabled;
        let adb_enabled = store.adb_usb_bridge_enabled;
        let initial_rooms: Vec<(String, String)> = store
            .paired_devices
            .values()
            .map(|d| (d.device_id.clone(), d.pair_token.clone()))
            .collect();
        Arc::new(Self {
            store: Arc::new(Mutex::new(store)),
            ws_port,
            log_pairing_for_test,
            pairing_ttl_ms,
            auto_accept_files: Arc::new(AtomicBool::new(true)),
            remote_access_enabled: Arc::new(AtomicBool::new(remote_enabled)),
            bluetooth_enabled: Arc::new(AtomicBool::new(bt_enabled)),
            adb_usb_bridge_enabled: Arc::new(AtomicBool::new(adb_enabled)),
            usb_detected: Arc::new(AtomicBool::new(false)),
            adb_bridge_active: Arc::new(AtomicBool::new(false)),
            bluetooth_available: Arc::new(AtomicBool::new(cfg!(windows))),
            audio_enabled: Arc::new(AtomicBool::new(false)),
            audio_ctrl: StdMutex::new(WasapiLoopbackController::new()),
            audio_senders: Arc::new(StdMutex::new(HashMap::new())),
            usb_ifaces: Arc::new(StdMutex::new(Vec::new())),
            adb_status: Arc::new(StdMutex::new(crate::usb::AdbReverseStatus::default())),
            usb_listeners_started: AtomicBool::new(false),
            usb_stop_flag: Arc::new(AtomicBool::new(false)),
            usb_burst_notify: Arc::new(Notify::new()),
            bt_listener_started: AtomicBool::new(false),
            bt_probe_started: AtomicBool::new(false),
            bt_stop_flag: Arc::new(AtomicBool::new(false)),
            bt_server_handle: StdMutex::new(None),
            nostr_rooms: Arc::new(Mutex::new(initial_rooms)),
            nostr_rooms_notify: Arc::new(Notify::new()),
            p2p_listener_started: AtomicBool::new(false),
            p2p_stop_flag: StdMutex::new(Arc::new(AtomicBool::new(false))),
            shutdown_notify: Arc::new(Notify::new()),
            sessions: Arc::new(Mutex::new(HashMap::new())),
            discovered: Arc::new(Mutex::new(HashMap::new())),
            outbound_files: Arc::new(Mutex::new(HashMap::new())),
            inbound_files: Arc::new(Mutex::new(HashMap::new())),
            live_progress: Arc::new(Mutex::new(HashMap::new())),
            next_conn_id: AtomicU64::new(1),
            pc_share_gen: AtomicU64::new(0),
            pc_share_active: AtomicBool::new(false),
            media_grace_gen: AtomicU64::new(0),
            second_display_extend_epoch: AtomicU64::new(0),
            pc_keyframe_requested: Arc::new(AtomicBool::new(false)),
            rx_keyframe_needed: AtomicBool::new(false),
            active_share_direction: StdMutex::new("pc_to_phone".to_string()),
            active_second_display_meta: StdMutex::new(None),
            active_second_display_source: StdMutex::new(None),
            active_input_target_rect: Arc::new(StdMutex::new(None)),
            active_input_target_hwnd: Arc::new(StdMutex::new(None)),
            window_focus_and_return: Arc::new(AtomicBool::new(false)),
            latest_rx_screen: Arc::new(StdMutex::new(VecDeque::with_capacity(8))),
            rx_screen_notify: Arc::new(Notify::new()),
            screen_decoder_started: AtomicBool::new(false),
            ui_tx,
            repaint_cb: Arc::new(StdMutex::new(None)),
            pair_wake_cb: StdMutex::new(None),
            ui_hidden: Arc::new(AtomicBool::new(false)),
            remote_clipboard_cb: StdMutex::new(None),
        })
    }

    pub fn ui_hidden_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.ui_hidden)
    }

    pub fn set_pair_wake_callback(&self, cb: Arc<dyn Fn() + Send + Sync>) {
        if let Ok(mut guard) = self.pair_wake_cb.lock() {
            *guard = Some(cb);
        }
    }

    pub fn set_repaint_callback(&self, cb: Arc<dyn Fn() + Send + Sync>) {
        if let Ok(mut guard) = self.repaint_cb.lock() {
            *guard = Some(cb);
        }
    }

    /// Registers a background callback invoked immediately whenever a new remote
    /// clipboard item arrives, even if the GUI window is minimized or sleeping.
    pub fn set_remote_clipboard_callback(&self, cb: Arc<dyn Fn(ClipboardItem) + Send + Sync>) {
        if let Ok(mut guard) = self.remote_clipboard_cb.lock() {
            *guard = Some(cb);
        }
    }

    pub fn set_auto_accept_files(&self, enabled: bool) {
        self.auto_accept_files.store(enabled, Ordering::Relaxed);
    }

    pub fn set_window_focus_and_return(&self, enabled: bool) {
        self.window_focus_and_return
            .store(enabled, Ordering::Relaxed);
    }

    pub async fn set_custom_downloads_dir(&self, custom: Option<PathBuf>) -> Result<String, String> {
        let resolved = {
            let mut store = self.store.lock().await;
            store.set_custom_downloads_dir(custom)?
        };
        self.emit_snapshot().await;
        Ok(resolved.to_string_lossy().to_string())
    }

    fn send_ui(&self, ev: UiEvent) {
        let is_pairing = matches!(ev, UiEvent::PairingChallenge { .. });
        let hidden = self.ui_hidden.load(Ordering::Relaxed);
        if hidden && !is_pairing {
            return;
        }
        let _ = self.ui_tx.send(ev);
        if hidden && is_pairing {
            if let Ok(guard) = self.pair_wake_cb.lock() {
                if let Some(cb) = guard.as_ref() {
                    cb();
                    return;
                }
            }
        }
        if let Ok(guard) = self.repaint_cb.lock() {
            if let Some(cb) = guard.as_ref() {
                cb();
            }
        }
    }

    pub async fn snapshot(&self) -> UiEvent {
        let (
            device_id,
            device_name,
            data_dir,
            downloads_dir,
            clipboard_images_dir,
            notes,
            clipboard_items,
            transfers_raw,
            paired_raw,
        ) = {
            let store = self.store.lock().await;
            (
                store.device.device_id.clone(),
                store.device.device_name.clone(),
                store.data_dir().to_string_lossy().to_string(),
                store.downloads_dir.to_string_lossy().to_string(),
                store.clipboard_images_dir.to_string_lossy().to_string(),
                store.visible_notes(),
                store.clipboard_items.clone(),
                store.transfers.clone(),
                store.list_paired_devices(),
            )
        };

        let transfers = self.build_transfer_views(transfers_raw).await;
        let (peers, discovered, paired_devices) = self.collect_peer_views(&paired_raw).await;
        UiEvent::Snapshot {
            device_id,
            device_name,
            local_ips: local_ipv4_addresses(),
            ws_port: self.ws_port,
            data_dir,
            downloads_dir,
            clipboard_images_dir,
            auto_accept_files: self.auto_accept_files.load(Ordering::Relaxed),
            remote_access_enabled: self.remote_access_enabled.load(Ordering::Relaxed),
            bluetooth_enabled: self.bluetooth_enabled.load(Ordering::Relaxed),
            adb_usb_bridge_enabled: self.adb_usb_bridge_enabled.load(Ordering::Relaxed),
            usb_detected: self.usb_detected.load(Ordering::Relaxed),
            adb_bridge_active: self.adb_bridge_active.load(Ordering::Relaxed),
            bluetooth_available: self.bluetooth_available.load(Ordering::Relaxed),
            audio_enabled: self.audio_enabled.load(Ordering::Relaxed),
            notes,
            clipboard_items,
            transfers,
            peers,
            discovered,
            paired_devices,
        }
    }

    pub async fn emit_snapshot(&self) {
        let ev = self.snapshot().await;
        self.send_ui(ev);
    }

    pub async fn emit_peers(&self) {
        let paired_raw = self.store.lock().await.list_paired_devices();
        let (peers, discovered, paired_devices) = self.collect_peer_views(&paired_raw).await;
        self.send_ui(UiEvent::PeersUpdated {
            local_ips: local_ipv4_addresses(),
            ws_port: self.ws_port,
            peers,
            discovered,
            paired_devices,
        });
    }

    pub async fn emit_notes(&self, source: &str) {
        let notes = self.store.lock().await.visible_notes();
        self.send_ui(UiEvent::NotesUpdated {
            notes,
            source: source.to_string(),
        });
    }

    pub async fn emit_clipboard(&self, remote_applied: Option<ClipboardItem>) {
        let (items, local_device_id) = {
            let store = self.store.lock().await;
            (store.clipboard_items.clone(), store.device.device_id.clone())
        };
        if let Some(ref item) = remote_applied {
            if item.source_device_id != local_device_id {
                let cb_opt = self
                    .remote_clipboard_cb
                    .lock()
                    .ok()
                    .and_then(|g| g.clone());
                if let Some(cb) = cb_opt {
                    let item_owned = item.clone();
                    drop(tokio::task::spawn_blocking(move || {
                        cb(item_owned);
                    }));
                }
            }
        }
        self.send_ui(UiEvent::ClipboardUpdated {
            items,
            remote_applied,
        });
    }

    pub async fn emit_transfers(&self) {
        let transfers_raw = self.store.lock().await.transfers.clone();
        let transfers = self.build_transfer_views(transfers_raw).await;
        self.send_ui(UiEvent::TransfersUpdated { transfers });
    }

    async fn build_transfer_views(&self, records: Vec<TransferRecord>) -> Vec<TransferView> {
        let prog = self.live_progress.lock().await;
        records
            .into_iter()
            .map(|record| {
                let p = prog.get(&record.transfer_id);
                let bytes_transferred = p
                    .map(|x| x.bytes_transferred)
                    .unwrap_or_else(|| {
                        if record.status == "verified" {
                            record.file_size
                        } else {
                            0
                        }
                    });
                let speed_bps = p.map(|x| x.speed_bps).unwrap_or(0.0);
                TransferView {
                    record,
                    bytes_transferred,
                    speed_bps,
                }
            })
            .collect()
    }

    async fn collect_peer_views(
        &self,
        paired_raw: &[PairedDevice],
    ) -> (
        Vec<ConnectedPeerView>,
        Vec<DiscoveredPeerView>,
        Vec<PairedDeviceView>,
    ) {
        let sessions = self.sessions.lock().await;
        let mut trusted_map: HashMap<String, (Option<i64>, String)> = HashMap::new();
        let mut connected_ids = std::collections::HashSet::new();
        let mut peers = Vec::new();
        for s in sessions.values() {
            if s.draining {
                continue;
            }
            if let Some(ref did) = s.device_id {
                connected_ids.insert(did.clone());
                if s.trusted {
                    trusted_map.insert(did.clone(), (s.rtt_ms, s.addr.clone()));
                    peers.push(ConnectedPeerView {
                        device_id: did.clone(),
                        device_name: s.device_name.clone(),
                        platform: s.platform.clone(),
                        addr: s.addr.clone(),
                        transport: s.transport.clone(),
                        rtt_ms: s.rtt_ms,
                        wifi_band: s.wifi_band.clone(),
                        link_speed_mbps: s.link_speed_mbps,
                        wifi_standard: s.wifi_standard.clone(),
                        trusted: true,
                    });
                }
            }
        }
        peers.sort_by(|a, b| a.device_name.cmp(&b.device_name));
        drop(sessions);

        let now = now_epoch_ms();
        let mut disc = self.discovered.lock().await;
        disc.retain(|_, v| now - v.last_seen_ms <= 8000);
        let mut discovered: Vec<DiscoveredPeerView> = disc
            .values()
            .map(|d| DiscoveredPeerView {
                device_id: d.device_id.clone(),
                device_name: d.device_name.clone(),
                platform: d.platform.clone(),
                ip: d.ip.clone(),
                ws_port: d.ws_port,
                note_count: d.note_count,
                connected: connected_ids.contains(&d.device_id),
            })
            .collect();
        discovered.sort_by(|a, b| a.device_name.cmp(&b.device_name));

        let paired_devices: Vec<PairedDeviceView> = paired_raw
            .iter()
            .map(|p| {
                let online_info = trusted_map.get(&p.device_id);
                PairedDeviceView {
                    device_id: p.device_id.clone(),
                    device_name: p.device_name.clone(),
                    platform: p.platform.clone(),
                    last_ip: p.last_ip.clone(),
                    paired_at: p.paired_at,
                    online: online_info.is_some(),
                    rtt_ms: online_info.and_then(|(rtt, _)| *rtt),
                }
            })
            .collect();

        (peers, discovered, paired_devices)
    }

    // ---- Note commands ----

    pub async fn local_upsert(
        &self,
        id: Option<String>,
        title: String,
        body: String,
        color: String,
        pinned: bool,
    ) -> Result<NoteCard, String> {
        let card = {
            let mut store = self.store.lock().await;
            store.local_upsert(id, title, body, color, pinned)?
        };
        self.broadcast_to_trusted_peers(WsMessage::NoteUpsert { note: card.clone() }, None)
            .await;
        self.emit_notes("local").await;
        Ok(card)
    }

    pub async fn local_delete(&self, id: &str) -> Result<Option<NoteCard>, String> {
        let tomb = {
            let mut store = self.store.lock().await;
            store.local_delete(id)?
        };
        if let Some(ref t) = tomb {
            self.broadcast_to_trusted_peers(
                WsMessage::NoteDelete {
                    id: t.id.clone(),
                    lamport: t.lamport,
                    updated_at: t.updated_at,
                    updated_by: t.updated_by.clone(),
                },
                None,
            )
            .await;
            self.emit_notes("local").await;
        }
        Ok(tomb)
    }

    // ---- Clipboard commands ----

    pub async fn local_clipboard_push(
        &self,
        content: String,
        pinned: bool,
    ) -> Result<ClipboardItem, String> {
        if content.trim().is_empty() {
            return Err("Boş pano içeriği gönderilemez".to_string());
        }
        let item = {
            let mut store = self.store.lock().await;
            store.local_clipboard_push(content, pinned)?
        };
        self.broadcast_to_trusted_peers(
            WsMessage::ClipboardPush { item: item.clone() },
            None,
        )
        .await;
        self.emit_clipboard(None).await;
        Ok(item)
    }

    pub async fn local_clipboard_push_image_rgba(
        &self,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
        pinned: bool,
    ) -> Result<ClipboardItem, String> {
        let bt_only = self.is_bt_only_session().await;
        let (mime_type, b64, w, h, raw_bytes) = tokio::task::spawn_blocking(move || {
            if bt_only {
                encode_rgba_clipboard_image_jpeg(width, height, &rgba, 78)
            } else {
                encode_rgba_clipboard_image(width, height, &rgba)
            }
        })
        .await
        .map_err(|e| format!("Görsel kodlama görevi başarısız: {e}"))??;

        let item = {
            let mut store = self.store.lock().await;
            store.local_clipboard_push_image(mime_type, w, h, b64, &raw_bytes, pinned)?
        };
        self.broadcast_to_trusted_peers(
            WsMessage::ClipboardPush { item: item.clone() },
            None,
        )
        .await;
        self.emit_clipboard(None).await;
        Ok(item)
    }

    pub async fn local_clipboard_toggle_pin(
        &self,
        id: &str,
    ) -> Result<Option<ClipboardItem>, String> {
        let updated = {
            let mut store = self.store.lock().await;
            store.toggle_clipboard_pin(id)?
        };
        if let Some(ref item) = updated {
            self.broadcast_to_trusted_peers(
                WsMessage::ClipboardPush { item: item.clone() },
                None,
            )
            .await;
            self.emit_clipboard(None).await;
        }
        Ok(updated)
    }

    pub async fn local_clipboard_delete(&self, id: &str) -> Result<bool, String> {
        let removed = {
            let mut store = self.store.lock().await;
            store.delete_clipboard_item(id)?
        };
        if removed {
            self.broadcast_to_trusted_peers(
                WsMessage::ClipboardDelete { id: id.to_string() },
                None,
            )
            .await;
            self.emit_clipboard(None).await;
        }
        Ok(removed)
    }

    pub async fn local_clipboard_clear_unpinned(&self) -> Result<usize, String> {
        let removed_ids = {
            let mut store = self.store.lock().await;
            store.clear_unpinned_clipboard()?
        };
        let count = removed_ids.len();
        for id in removed_ids {
            self.broadcast_to_trusted_peers(WsMessage::ClipboardDelete { id }, None)
                .await;
        }
        if count > 0 {
            self.emit_clipboard(None).await;
        }
        Ok(count)
    }

    // ---- File Transfer commands ----

    pub async fn send_file(
        self: &Arc<Self>,
        path: PathBuf,
        target_device_id: Option<String>,
    ) -> Result<String, String> {
        let meta = tokio::fs::metadata(&path)
            .await
            .map_err(|e| format!("Dosya okunamadı ({}): {e}", path.display()))?;
        if !meta.is_file() {
            return Err("Yalnızca dosyalar aktarılabilir".to_string());
        }
        let file_size = meta.len();
        let raw_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("dosya.bin");
        let file_name = sanitize_file_name(raw_name);
        let mime_type = guess_mime_type(&file_name);

        let (conn_id, peer_device_id, peer_device_name, ctrl_tx, bin_tx) = {
            let sessions = self.sessions.lock().await;
            let chosen = if let Some(ref tid) = target_device_id {
                sessions
                    .iter()
                    .filter(|(_, s)| {
                        s.trusted
                            && !s.draining
                            && s.device_id.as_deref() == Some(tid.as_str())
                    })
                    .max_by_key(|(_, s)| transport_rank(&s.transport))
            } else {
                sessions
                    .iter()
                    .filter(|(_, s)| s.trusted && !s.draining && s.device_id.is_some())
                    .max_by_key(|(_, s)| transport_rank(&s.transport))
            };
            let Some((&cid, s)) = chosen else {
                return Err("Dosya göndermek için çevrimiçi ve eşleşmiş bir cihaz gerekli".to_string());
            };
            (
                cid,
                s.device_id.clone().unwrap_or_default(),
                s.device_name.clone(),
                s.ctrl_tx.clone(),
                s.bin_tx.clone(),
            )
        };

        let hash_path = path.clone();
        let sha256 = tokio::task::spawn_blocking(move || compute_file_sha256(&hash_path))
            .await
            .map_err(|e| format!("SHA-256 görevi başarısız: {e}"))??;

        let transfer_uuid = Uuid::new_v4();
        let transfer_id = transfer_uuid.to_string();
        let created_at = now_epoch_ms();

        let (sender_device_id, sender_device_name) = {
            let mut store = self.store.lock().await;
            let sid = store.device.device_id.clone();
            let sname = store.device.device_name.clone();
            store.upsert_transfer(TransferRecord {
                transfer_id: transfer_id.clone(),
                file_name: file_name.clone(),
                file_size,
                mime_type: mime_type.clone(),
                sha256: sha256.clone(),
                direction: "send".to_string(),
                peer_device_id,
                peer_device_name,
                status: "pending_approval".to_string(),
                saved_path: Some(path.to_string_lossy().to_string()),
                reason: None,
                created_at,
                updated_at: created_at,
            })?;
            (sid, sname)
        };

        {
            let mut outbound = self.outbound_files.lock().await;
            outbound.insert(
                transfer_id.clone(),
                OutboundTransferState {
                    conn_id,
                    transfer_uuid,
                    file_path: path,
                    file_size,
                    ctrl_tx: ctrl_tx.clone(),
                    bin_tx,
                    cancel_flag: Arc::new(AtomicBool::new(false)),
                },
            );
        }

        let _ = ctrl_tx.send(WsMessage::FileOffer {
            transfer_id: transfer_id.clone(),
            file_name,
            file_size,
            mime_type,
            sha256,
            sender_device_id,
            sender_device_name,
            created_at,
        });
        self.emit_transfers().await;
        Ok(transfer_id)
    }

    pub async fn accept_incoming_file(&self, transfer_id: &str) -> Result<(), String> {
        {
            let inbound = self.inbound_files.lock().await;
            let Some(st) = inbound.get(transfer_id) else {
                return Err("Bekleyen dosya teklifi bulunamadı".to_string());
            };
            if st.accepted {
                return Err("Bu dosya aktarımı zaten kabul edildi".to_string());
            }
        }

        let downloads_dir = { self.store.lock().await.downloads_dir.clone() };
        std::fs::create_dir_all(&downloads_dir)
            .map_err(|e| format!("İndirme klasörü oluşturulamadı: {e}"))?;

        let part_path = downloads_dir.join(format!(".{transfer_id}.part"));
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&part_path)
            .map_err(|e| format!("Geçici aktarım dosyası açılamadı: {e}"))?;

        let ctrl_tx = {
            let mut inbound = self.inbound_files.lock().await;
            let Some(st) = inbound.get_mut(transfer_id) else {
                drop(file);
                let _ = std::fs::remove_file(&part_path);
                return Err("Bekleyen dosya teklifi bulunamadı".to_string());
            };
            if st.accepted {
                drop(file);
                return Err("Bu dosya aktarımı zaten kabul edildi".to_string());
            }
            st.accepted = true;
            st.part_path = part_path;
            st.file_handle = Some(file);
            st.started_at_ms = now_epoch_ms();
            st.ctrl_tx.clone()
        };

        {
            let mut store = self.store.lock().await;
            let _ = store.update_transfer_status(transfer_id, "transferring", None, None);
        }
        {
            let mut prog = self.live_progress.lock().await;
            prog.insert(transfer_id.to_string(), LiveTransferProgress::default());
        }
        let _ = ctrl_tx.send(WsMessage::FileAccept {
            transfer_id: transfer_id.to_string(),
        });
        self.emit_transfers().await;
        Ok(())
    }

    pub async fn reject_incoming_file(&self, transfer_id: &str, reason: &str) {
        let removed = { self.inbound_files.lock().await.remove(transfer_id) };
        let removed_conn_id = removed.as_ref().map(|st| st.conn_id);
        if let Some(mut st) = removed {
            drop(st.file_handle.take());
            let _ = std::fs::remove_file(&st.part_path);
            let _ = st.ctrl_tx.send(WsMessage::FileReject {
                transfer_id: transfer_id.to_string(),
                reason: reason.to_string(),
            });
        }
        {
            let mut store = self.store.lock().await;
            let _ = store.update_transfer_status(
                transfer_id,
                "rejected",
                None,
                Some(reason.to_string()),
            );
        }
        self.live_progress.lock().await.remove(transfer_id);
        self.emit_transfers().await;
        if let Some(cid) = removed_conn_id {
            self.close_draining_session_if_idle(cid).await;
        }
    }

    pub async fn cancel_transfer(&self, transfer_id: &str) {
        let mut peer_tx = None;
        let mut affected_conns: Vec<u64> = Vec::new();
        if let Some(out) = self.outbound_files.lock().await.remove(transfer_id) {
            out.cancel_flag.store(true, Ordering::Relaxed);
            affected_conns.push(out.conn_id);
            peer_tx = Some(out.ctrl_tx);
        }
        if let Some(mut inc) = self.inbound_files.lock().await.remove(transfer_id) {
            drop(inc.file_handle.take());
            let _ = std::fs::remove_file(&inc.part_path);
            if !affected_conns.contains(&inc.conn_id) {
                affected_conns.push(inc.conn_id);
            }
            peer_tx = Some(inc.ctrl_tx);
        }
        if let Some(tx) = peer_tx {
            let _ = tx.send(WsMessage::FileCancel {
                transfer_id: transfer_id.to_string(),
            });
        }
        {
            let mut store = self.store.lock().await;
            let _ = store.update_transfer_status(
                transfer_id,
                "cancelled",
                None,
                Some("Kullanıcı iptal etti".to_string()),
            );
        }
        self.live_progress.lock().await.remove(transfer_id);
        self.emit_transfers().await;
        for cid in affected_conns {
            self.close_draining_session_if_idle(cid).await;
        }
    }

    pub async fn clear_completed_transfers(&self) {
        let _ = self.store.lock().await.clear_completed_transfers();
        self.emit_transfers().await;
    }

    // ---- Pairing commands ----

    pub async fn cancel_pairing(&self, challenge_id: &str) {
        let mut target_tx = None;
        {
            let mut sessions = self.sessions.lock().await;
            for s in sessions.values_mut() {
                if s.active_challenge
                    .as_ref()
                    .is_some_and(|c| c.challenge_id == challenge_id)
                {
                    s.active_challenge = None;
                    target_tx = Some(s.ctrl_tx.clone());
                    break;
                }
            }
        }
        if let Some(tx) = target_tx {
            let reason = "Eşleşme iptal edildi".to_string();
            let _ = tx.send(WsMessage::PairResult {
                challenge_id: challenge_id.to_string(),
                status: "cancelled".to_string(),
                pair_token: None,
                device_id: None,
                device_name: None,
                reason: Some(reason.clone()),
            });
            self.send_ui(UiEvent::PairingFinished {
                challenge_id: challenge_id.to_string(),
                status: "cancelled".to_string(),
                reason: Some(reason),
            });
        }
    }

    pub async fn unpair_device(&self, device_id: &str) -> Result<bool, String> {
        let removed = {
            let mut store = self.store.lock().await;
            store.remove_paired_device(device_id)?
        };
        if removed {
            let to_close: Vec<Arc<Notify>> = {
                let mut sessions = self.sessions.lock().await;
                let notifies: Vec<Arc<Notify>> = sessions
                    .values()
                    .filter(|s| s.device_id.as_deref() == Some(device_id))
                    .map(|s| Arc::clone(&s.disconnect_notify))
                    .collect();
                sessions.retain(|_, s| s.device_id.as_deref() != Some(device_id));
                notifies
            };
            for notify in to_close {
                notify.notify_waiters();
            }
            self.refresh_nostr_rooms().await;
            self.emit_peers().await;
        }
        Ok(removed)
    }

    async fn refresh_nostr_rooms(&self) {
        let rooms: Vec<(String, String)> = {
            let store = self.store.lock().await;
            store
                .paired_devices
                .values()
                .map(|d| (d.device_id.clone(), d.pair_token.clone()))
                .collect()
        };
        *self.nostr_rooms.lock().await = rooms;
        self.nostr_rooms_notify.notify_waiters();
    }

    pub async fn set_remote_access_enabled(self: &Arc<Self>, enabled: bool) -> Result<bool, String> {
        {
            let mut store = self.store.lock().await;
            store.set_remote_access_enabled(enabled)?;
        }
        self.remote_access_enabled.store(enabled, Ordering::SeqCst);
        self.send_ui(UiEvent::RemoteAccessChanged { enabled });
        if enabled {
            self.start_p2p_listener().await;
        } else {
            {
                let mut guard = self.p2p_stop_flag.lock().unwrap_or_else(|e| e.into_inner());
                guard.store(true, Ordering::SeqCst);
                *guard = Arc::new(AtomicBool::new(true));
            }
            self.p2p_listener_started.store(false, Ordering::SeqCst);
            self.nostr_rooms_notify.notify_waiters();
            let to_close: Vec<Arc<Notify>> = {
                let mut sessions = self.sessions.lock().await;
                let mut notifies = Vec::new();
                sessions.retain(|_, s| {
                    if s.transport == "p2p" {
                        notifies.push(Arc::clone(&s.disconnect_notify));
                        false
                    } else {
                        true
                    }
                });
                notifies
            };
            for notify in to_close {
                notify.notify_waiters();
            }
            self.emit_peers().await;
        }
        Ok(enabled)
    }

    pub async fn run_connection_suitability_test(&self) {
        let report = run_suitability_test().await;
        self.send_ui(UiEvent::SuitabilityResult { report });
    }

    fn emit_transport_state(&self) {
        self.send_ui(UiEvent::TransportStateChanged {
            usb_detected: self.usb_detected.load(Ordering::Relaxed),
            adb_bridge_active: self.adb_bridge_active.load(Ordering::Relaxed),
            bluetooth_available: self.bluetooth_available.load(Ordering::Relaxed),
            bluetooth_enabled: self.bluetooth_enabled.load(Ordering::Relaxed),
            adb_usb_bridge_enabled: self.adb_usb_bridge_enabled.load(Ordering::Relaxed),
        });
    }

    async fn is_bt_only_session(&self) -> bool {
        let sessions = self.sessions.lock().await;
        let best = sessions
            .values()
            .filter(|s| s.trusted && !s.draining)
            .max_by_key(|s| transport_rank(&s.transport));
        best.is_some_and(|s| s.transport == "bt")
    }

    async fn has_active_transfers_for_conn(&self, conn_id: u64) -> bool {
        let has_out = self
            .outbound_files
            .lock()
            .await
            .values()
            .any(|v| v.conn_id == conn_id);
        if has_out {
            return true;
        }
        self.inbound_files
            .lock()
            .await
            .values()
            .any(|v| v.conn_id == conn_id)
    }

    async fn close_draining_session_if_idle(&self, conn_id: u64) {
        if self.has_active_transfers_for_conn(conn_id).await {
            return;
        }
        let notify = {
            let mut sessions = self.sessions.lock().await;
            if sessions.get(&conn_id).is_some_and(|s| s.draining) {
                sessions.remove(&conn_id).map(|s| s.disconnect_notify)
            } else {
                None
            }
        };
        if let Some(n) = notify {
            n.notify_waiters();
        }
    }

    async fn evict_or_drain_peer_sessions(&self, keep_conn_id: u64, device_id: &str) {
        let candidate_old_ids: Vec<u64> = {
            let sessions = self.sessions.lock().await;
            sessions
                .iter()
                .filter(|(&cid, s)| {
                    cid != keep_conn_id
                        && !s.draining
                        && s.device_id.as_deref() == Some(device_id)
                })
                .map(|(&cid, _)| cid)
                .collect()
        };
        if candidate_old_ids.is_empty() {
            return;
        }
        let mut active_transfer_conns = std::collections::HashSet::new();
        for &old_id in &candidate_old_ids {
            if self.has_active_transfers_for_conn(old_id).await {
                active_transfer_conns.insert(old_id);
            }
        }
        let notifies: Vec<Arc<Notify>> = {
            let mut sessions = self.sessions.lock().await;
            let mut list = Vec::new();
            for &old_id in &candidate_old_ids {
                if active_transfer_conns.contains(&old_id) {
                    if let Some(old_sess) = sessions.get_mut(&old_id) {
                        old_sess.draining = true;
                        old_sess.active_challenge = None;
                    }
                } else if let Some(removed) = sessions.remove(&old_id) {
                    list.push(removed.disconnect_notify);
                }
            }
            list
        };
        if let Ok(mut senders) = self.audio_senders.lock() {
            for old_id in &candidate_old_ids {
                senders.remove(old_id);
            }
        }
        for n in notifies {
            n.notify_waiters();
        }
    }

    async fn resume_media_after_reconnect(
        &self,
        transport: &str,
        ctrl_tx: &mpsc::UnboundedSender<WsMessage>,
    ) {
        self.media_grace_gen.fetch_add(1, Ordering::SeqCst);
        if transport == "bt" {
            let mut stopped_any = false;
            if self.audio_enabled.load(Ordering::Relaxed) {
                self.set_audio_enabled(false, false).await;
                stopped_any = true;
            }
            let _ = ctrl_tx.send(WsMessage::AudioControl { enabled: false });
            if self.pc_share_active.load(Ordering::Relaxed) {
                let dir = self
                    .active_share_direction
                    .lock()
                    .map(|g| g.clone())
                    .unwrap_or_else(|_| "pc_to_phone".to_string());
                if dir == "second_display" || stopped_any {
                    let msg = if dir == "second_display" {
                        "Bluetooth bağlantısına geçildi: 2. Ekran durduruldu".to_string()
                    } else {
                        "Bluetooth bağlantısına geçildi: yüksek hızlı yayın durduruldu".to_string()
                    };
                    self.stop_pc_screen_share(&msg, false).await;
                    let _ = ctrl_tx.send(WsMessage::ScreenStop {
                        reason: msg.clone(),
                    });
                    let _ = ctrl_tx.send(WsMessage::ScreenStatus {
                        active: false,
                        direction: dir,
                        width: None,
                        height: None,
                        fps: None,
                        codec: None,
                        bitrate_kbps: None,
                        wifi_band: None,
                        link_speed_mbps: None,
                        wifi_standard: Some("bt".to_string()),
                        rtt_ms: None,
                        message: Some(msg),
                        source_mode: None,
                        monitor_name: None,
                        keep_screen_on: None,
                        force_landscape: None,
                    });
                    stopped_any = true;
                }
            }
            if stopped_any {
                self.notify_connect_status(
                    false,
                    "Bluetooth bağlantısına geçildi: 2. Ekran ve canlı ses durduruldu".to_string(),
                );
            }
            return;
        }
        if self.pc_share_active.load(Ordering::Relaxed) {
            self.pc_keyframe_requested.store(true, Ordering::SeqCst);
            let dir = self
                .active_share_direction
                .lock()
                .map(|g| g.clone())
                .unwrap_or_else(|_| "pc_to_phone".to_string());
            let (source_mode, monitor_name, keep_screen_on, force_landscape) =
                if dir == "second_display" {
                    self.active_second_display_meta
                        .lock()
                        .ok()
                        .and_then(|g| g.clone())
                        .map(|(sm, mn, kso, fl)| (sm, mn, Some(kso), Some(fl)))
                        .unwrap_or((None, None, Some(true), Some(true)))
                } else {
                    (None, None, None, None)
                };
            let link = self.best_trusted_wifi_link().await;
            let _ = ctrl_tx.send(WsMessage::ScreenStatus {
                active: true,
                direction: dir,
                width: None,
                height: None,
                fps: None,
                codec: None,
                bitrate_kbps: None,
                wifi_band: link.wifi_band,
                link_speed_mbps: link.link_speed_mbps,
                wifi_standard: link.wifi_standard,
                rtt_ms: link.rtt_ms,
                message: None,
                source_mode,
                monitor_name,
                keep_screen_on,
                force_landscape,
            });
        }
        if self.audio_enabled.load(Ordering::Relaxed) {
            let _ = ctrl_tx.send(WsMessage::AudioControl { enabled: true });
        }
    }

    pub async fn set_bluetooth_enabled(self: &Arc<Self>, enabled: bool) -> Result<bool, String> {
        {
            let mut store = self.store.lock().await;
            store.set_bluetooth_enabled(enabled)?;
        }
        self.bluetooth_enabled.store(enabled, Ordering::SeqCst);
        if enabled {
            self.bt_stop_flag.store(false, Ordering::SeqCst);
            self.start_bt_listener();
        } else {
            self.bt_stop_flag.store(true, Ordering::SeqCst);
            self.bt_listener_started.store(false, Ordering::SeqCst);
            let bt_handle = self
                .bt_server_handle
                .lock()
                .ok()
                .and_then(|mut guard| guard.take());
            if let Some(h) = bt_handle {
                let _ = tokio::task::spawn_blocking(move || h.stop()).await;
            }
            let to_close: Vec<Arc<Notify>> = {
                let mut sessions = self.sessions.lock().await;
                let mut notifies = Vec::new();
                sessions.retain(|_, s| {
                    if s.transport == "bt" {
                        notifies.push(Arc::clone(&s.disconnect_notify));
                        false
                    } else {
                        true
                    }
                });
                notifies
            };
            for n in to_close {
                n.notify_waiters();
            }
            self.emit_peers().await;
        }
        self.emit_transport_state();
        Ok(enabled)
    }

    pub async fn set_adb_usb_bridge_enabled(
        self: &Arc<Self>,
        enabled: bool,
    ) -> Result<bool, String> {
        {
            let mut store = self.store.lock().await;
            store.set_adb_usb_bridge_enabled(enabled)?;
        }
        self.adb_usb_bridge_enabled.store(enabled, Ordering::SeqCst);
        if !enabled {
            self.adb_bridge_active.store(false, Ordering::SeqCst);
            let to_close: Vec<Arc<Notify>> = {
                let sessions = self.sessions.lock().await;
                sessions
                    .values()
                    .filter(|s| s.transport == "usb" && s.addr.starts_with("127.0.0.1"))
                    .map(|s| Arc::clone(&s.disconnect_notify))
                    .collect()
            };
            for n in to_close {
                n.notify_waiters();
            }
        }
        self.emit_transport_state();
        Ok(enabled)
    }

    pub fn start_usb_listeners(self: &Arc<Self>) {
        if self
            .usb_listeners_started
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }
        self.usb_stop_flag.store(false, Ordering::SeqCst);

        let eng_iface = Arc::clone(self);
        let on_iface_changed: Arc<dyn Fn(Vec<crate::usb::UsbInterfaceInfo>) + Send + Sync> =
            Arc::new(move |ifaces| {
                invalidate_local_ipv4_cache();
                eng_iface
                    .usb_detected
                    .store(!ifaces.is_empty(), Ordering::SeqCst);
                if !ifaces.is_empty() {
                    let bn = Arc::clone(&eng_iface.usb_burst_notify);
                    let st = Arc::clone(&eng_iface.usb_stop_flag);
                    tokio::spawn(async move {
                        bn.notify_waiters();
                        for _ in 0..2 {
                            tokio::time::sleep(Duration::from_millis(350)).await;
                            if st.load(Ordering::Relaxed) {
                                break;
                            }
                            bn.notify_waiters();
                        }
                    });
                }
                let eng_disc = Arc::clone(&eng_iface);
                let ifaces_snap = ifaces;
                tokio::spawn(async move {
                    let to_close: Vec<Arc<Notify>> = {
                        let sessions = eng_disc.sessions.lock().await;
                        sessions
                            .values()
                            .filter(|s| {
                                if s.transport != "usb" {
                                    return false;
                                }
                                let Ok(sa) = s.addr.parse::<SocketAddr>() else {
                                    return false;
                                };
                                match sa.ip() {
                                    std::net::IpAddr::V4(v4) if !v4.is_loopback() => {
                                        crate::usb::is_usb_peer_ipv4_with_adb(
                                            v4,
                                            &ifaces_snap,
                                            false,
                                        )
                                        .is_none()
                                    }
                                    _ => false,
                                }
                            })
                            .map(|s| Arc::clone(&s.disconnect_notify))
                            .collect()
                    };
                    for n in to_close {
                        n.notify_waiters();
                    }
                });
                eng_iface.emit_transport_state();
            });
        crate::usb::spawn_usb_interface_watcher(
            Arc::clone(&self.usb_ifaces),
            on_iface_changed,
            Arc::clone(&self.usb_stop_flag),
        );

        let eng_adb = Arc::clone(self);
        let on_adb_changed: Arc<dyn Fn(bool) + Send + Sync> = Arc::new(move |active| {
            eng_adb.adb_bridge_active.store(active, Ordering::SeqCst);
            if !active {
                let eng_disc = Arc::clone(&eng_adb);
                tokio::spawn(async move {
                    let to_close: Vec<Arc<Notify>> = {
                        let sessions = eng_disc.sessions.lock().await;
                        sessions
                            .values()
                            .filter(|s| s.transport == "usb" && s.addr.starts_with("127.0.0.1"))
                            .map(|s| Arc::clone(&s.disconnect_notify))
                            .collect()
                    };
                    for n in to_close {
                        n.notify_waiters();
                    }
                });
            }
            eng_adb.emit_transport_state();
        });
        crate::usb::spawn_adb_reverse_bridge(
            self.ws_port,
            Arc::clone(&self.adb_usb_bridge_enabled),
            Arc::clone(&self.adb_status),
            on_adb_changed,
            Arc::clone(&self.usb_stop_flag),
        );
    }

    fn spawn_bt_availability_probe(self: &Arc<Self>) {
        if self
            .bt_probe_started
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }
        let eng = Arc::clone(self);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(5)).await;
                if eng.bt_stop_flag.load(Ordering::Relaxed)
                    || !eng.bluetooth_enabled.load(Ordering::Relaxed)
                    || eng.bt_listener_started.load(Ordering::Relaxed)
                {
                    break;
                }
                eng.start_bt_listener();
                if eng.bt_listener_started.load(Ordering::Relaxed) {
                    break;
                }
            }
            eng.bt_probe_started.store(false, Ordering::SeqCst);
        });
    }

    pub fn start_bt_listener(self: &Arc<Self>) {
        if !self.bluetooth_enabled.load(Ordering::Relaxed) {
            return;
        }
        if self
            .bt_listener_started
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }
        self.bt_stop_flag.store(false, Ordering::SeqCst);
        let (tx, mut rx) = mpsc::unbounded_channel::<crate::bt::BtIncomingSession>();
        match crate::bt::start_bt_rfcomm_server(tx, Arc::clone(&self.bt_stop_flag)) {
            Ok(handle) => {
                let avail = handle.is_available();
                self.bluetooth_available.store(avail, Ordering::SeqCst);
                if let Ok(mut guard) = self.bt_server_handle.lock() {
                    *guard = Some(handle);
                }
                if !avail {
                    self.bt_listener_started.store(false, Ordering::SeqCst);
                    self.emit_transport_state();
                    self.spawn_bt_availability_probe();
                    return;
                }
            }
            Err(_) => {
                self.bluetooth_available.store(false, Ordering::SeqCst);
                self.bt_listener_started.store(false, Ordering::SeqCst);
                self.emit_transport_state();
                self.spawn_bt_availability_probe();
                return;
            }
        }
        self.emit_transport_state();

        let eng = Arc::clone(self);
        let stop = Arc::clone(&self.bt_stop_flag);
        tokio::spawn(async move {
            while !stop.load(Ordering::Relaxed) {
                let Some(sess) = rx.recv().await else {
                    break;
                };
                let eng_c = Arc::clone(&eng);
                tokio::spawn(async move {
                    eng_c.handle_bt_session(sess).await;
                });
            }
            eng.bt_listener_started.store(false, Ordering::SeqCst);
        });
    }

    pub async fn set_audio_enabled(&self, enabled: bool, notify_peers: bool) {
        if enabled && self.is_bt_only_session().await {
            self.audio_enabled.store(false, Ordering::SeqCst);
            self.send_ui(UiEvent::AudioStateChanged { enabled: false });
            self.notify_connect_status(
                false,
                "Canlı ses aktarımı için Ev Wi-Fi veya USB gerekir".to_string(),
            );
            return;
        }
        let prev = self.audio_enabled.swap(enabled, Ordering::SeqCst);
        if enabled {
            let senders = Arc::clone(&self.audio_senders);
            let audio_flag = Arc::clone(&self.audio_enabled);
            let ui_tx = self.ui_tx.clone();
            let repaint_cb = Arc::clone(&self.repaint_cb);
            let ui_hidden = Arc::clone(&self.ui_hidden);
            if let Ok(mut ctrl) = self.audio_ctrl.lock() {
                if !ctrl.is_active() {
                    ctrl.start(
                        move |skau_pkt| {
                            if let Ok(guard) = senders.lock() {
                                for tx in guard.values() {
                                    let _ = tx.try_send(skau_pkt.clone());
                                }
                            }
                        },
                        move || {
                            if audio_flag.swap(false, Ordering::SeqCst)
                                && !ui_hidden.load(Ordering::Relaxed)
                            {
                                let _ = ui_tx.send(UiEvent::AudioStateChanged { enabled: false });
                                if let Ok(guard) = repaint_cb.lock() {
                                    if let Some(cb) = guard.as_ref() {
                                        cb();
                                    }
                                }
                            }
                        },
                    );
                }
            }
        } else if let Ok(mut ctrl) = self.audio_ctrl.lock() {
            ctrl.stop();
        }
        if prev != enabled {
            self.send_ui(UiEvent::AudioStateChanged { enabled });
        }
        if notify_peers {
            self.broadcast_to_trusted_peers(WsMessage::AudioControl { enabled }, None)
                .await;
        }
    }

    pub async fn start_p2p_listener(self: &Arc<Self>) {
        if !self.remote_access_enabled.load(Ordering::Relaxed) {
            return;
        }
        if self
            .p2p_listener_started
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }
        let gen_stop = Arc::new(AtomicBool::new(false));
        {
            let mut guard = self.p2p_stop_flag.lock().unwrap_or_else(|e| e.into_inner());
            guard.store(true, Ordering::SeqCst);
            *guard = Arc::clone(&gen_stop);
        }
        self.refresh_nostr_rooms().await;

        let self_id = self.store.lock().await.device.device_id.clone();
        let (offer_tx, mut offer_rx) = mpsc::unbounded_channel::<IncomingOffer>();

        for relay in NOSTR_RELAYS {
            let rooms = Arc::clone(&self.nostr_rooms);
            let rooms_notify = Arc::clone(&self.nostr_rooms_notify);
            let did = self_id.clone();
            let tx = offer_tx.clone();
            let stop = Arc::clone(&gen_stop);
            tokio::spawn(async move {
                run_nostr_offer_listener(relay, rooms, rooms_notify, did, tx, stop).await;
            });
        }

        let eng = Arc::clone(self);
        let stop = Arc::clone(&gen_stop);
        tokio::spawn(async move {
            let mut recent_nonces: HashMap<String, i64> = HashMap::new();
            while !stop.load(Ordering::Relaxed) {
                let Some(offer) = offer_rx.recv().await else {
                    break;
                };
                if stop.load(Ordering::Relaxed) || !eng.remote_access_enabled.load(Ordering::Relaxed) {
                    continue;
                }
                let now = now_epoch_ms();
                recent_nonces.retain(|_, ts| now - *ts < 150_000);
                if recent_nonces.contains_key(&offer.ticket.session_nonce) {
                    continue;
                }
                recent_nonces.insert(offer.ticket.session_nonce.clone(), now);

                let eng_c = Arc::clone(&eng);
                tokio::spawn(async move {
                    eng_c.handle_incoming_p2p_offer(offer).await;
                });
            }
            if !stop.load(Ordering::Relaxed) {
                eng.p2p_listener_started.store(false, Ordering::SeqCst);
            }
        });
    }

    async fn handle_incoming_p2p_offer(self: &Arc<Self>, offer: IncomingOffer) {
        let Ok(nonce_bytes) = hex::decode(&offer.ticket.session_nonce) else {
            return;
        };
        if nonce_bytes.len() != 16 {
            return;
        }
        let mut session_nonce = [0u8; 16];
        session_nonce.copy_from_slice(&nonce_bytes);

        let Ok(udp) = UdpSocket::bind("0.0.0.0:0").await else {
            return;
        };
        let mappings = probe_stun_with_socket(&udp, Duration::from_millis(1000)).await;
        let Some(first_map) = mappings.first() else {
            return;
        };

        let self_id = self.store.lock().await.device.device_id.clone();
        let now_ms = now_epoch_ms();
        let answer_ticket = NostrTicket {
            v: 1,
            from: self_id,
            role: "answer".to_string(),
            pub_ip: first_map.mapped_addr.ip().to_string(),
            pub_port: first_map.mapped_addr.port(),
            lan_ips: local_ipv4_addresses(),
            ts_ms: now_ms,
            session_nonce: offer.ticket.session_nonce.clone(),
        };

        if let Ok(ev) =
            build_signed_nostr_event(&offer.pair_token, &answer_ticket, (now_ms / 1000).max(0) as u64)
        {
            let _ = publish_nostr_event_to_relays(&ev).await;
        } else {
            return;
        }

        let targets = build_punch_targets(&offer.ticket);
        if let Ok((peer_udp_addr, initial_pkt)) =
            punch_udp_peer(&udp, &targets, session_nonce, Duration::from_secs(10)).await
        {
            self.handle_skp2_session(udp, peer_udp_addr, offer.pair_token, initial_pkt)
            .await;
        }
    }

    async fn broadcast_to_trusted_peers(&self, msg: WsMessage, exclude_conn_id: Option<u64>) {
        let sessions = self.sessions.lock().await;
        for (cid, s) in sessions.iter() {
            if Some(*cid) == exclude_conn_id || !s.trusted || s.draining {
                continue;
            }
            let _ = s.ctrl_tx.send(msg.clone());
        }
    }

    pub async fn start_pc_screen_share(
        self: &Arc<Self>,
        fps: u8,
        max_width: u16,
        quality: u8,
        bitrate_kbps: u32,
        codec: Option<String>,
        preset: Option<String>,
    ) {
        self.start_desktop_stream_internal(
            "pc_to_phone".to_string(),
            None,
            fps,
            max_width,
            quality,
            bitrate_kbps,
            codec,
            preset,
        )
        .await;
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn start_second_display_share(
        self: &Arc<Self>,
        source: SecondDisplaySource,
        fps: u8,
        max_width: u16,
        quality: u8,
        bitrate_kbps: u32,
        codec: Option<String>,
        preset: Option<String>,
    ) {
        self.start_desktop_stream_internal(
            "second_display".to_string(),
            Some(source),
            fps,
            max_width,
            quality,
            bitrate_kbps,
            codec,
            preset,
        )
        .await;
    }

    async fn best_trusted_wifi_link(&self) -> WifiLinkInfo {
        let sessions = self.sessions.lock().await;
        let best = sessions
            .values()
            .filter(|s| s.trusted && !s.draining)
            .max_by_key(|s| transport_rank(&s.transport));
        best.map(|s| WifiLinkInfo {
            wifi_band: s.wifi_band.clone(),
            link_speed_mbps: s.link_speed_mbps,
            wifi_standard: s.wifi_standard.clone().or_else(|| Some(s.transport.clone())),
            rtt_ms: s.rtt_ms.and_then(|r| u32::try_from(r.max(0)).ok()),
        })
        .unwrap_or_default()
    }

    #[allow(clippy::too_many_arguments)]
    async fn start_desktop_stream_internal(
        self: &Arc<Self>,
        direction: String,
        second_source: Option<SecondDisplaySource>,
        fps: u8,
        max_width: u16,
        quality: u8,
        bitrate_kbps: u32,
        codec: Option<String>,
        preset: Option<String>,
    ) {
        let want_h264 = codec.as_deref().unwrap_or("h264") != "jpeg";
        let is_auto_preset = preset.as_deref() == Some("auto");
        let peer_link = self.best_trusted_wifi_link().await;
        let is_bt = peer_link.wifi_standard.as_deref() == Some("bt") || self.is_bt_only_session().await;
        if is_bt && direction == "second_display" {
            let msg = "2. Ekran modu için Ev Wi-Fi veya USB bağlantısı gereklidir.".to_string();
            self.broadcast_to_trusted_peers(
                WsMessage::ScreenStatus {
                    active: false,
                    direction: direction.clone(),
                    width: None,
                    height: None,
                    fps: None,
                    codec: None,
                    bitrate_kbps: None,
                    wifi_band: None,
                    link_speed_mbps: None,
                    wifi_standard: Some("bt".to_string()),
                    rtt_ms: peer_link.rtt_ms,
                    message: Some(msg.clone()),
                    source_mode: None,
                    monitor_name: None,
                    keep_screen_on: None,
                    force_landscape: None,
                },
                None,
            )
            .await;
            self.send_ui(UiEvent::ScreenStatus {
                active: false,
                direction,
                width: None,
                height: None,
                fps: None,
                codec: None,
                bitrate_kbps: None,
                wifi_band: None,
                link_speed_mbps: None,
                wifi_standard: Some("bt".to_string()),
                rtt_ms: peer_link.rtt_ms,
                message: Some(msg),
            });
            return;
        }
        let mut target_fps = if want_h264 {
            fps.clamp(5, 60)
        } else {
            fps.clamp(5, 30)
        };
        let mut target_width = max_width.clamp(480, 1920);
        let target_quality = quality.clamp(25, 95);
        let mut current_bitrate = if is_auto_preset {
            initial_bitrate_for_link(&peer_link)
        } else {
            bitrate_kbps.clamp(300, 25_000)
        };
        if is_bt {
            target_fps = target_fps.min(BT_MAX_VIDEO_FPS);
            target_width = target_width.min(640);
            current_bitrate = current_bitrate.min(BT_MAX_VIDEO_BITRATE_KBPS);
        }
        let my_gen = self.pc_share_gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.pc_share_active.store(true, Ordering::SeqCst);
        self.pc_keyframe_requested.store(true, Ordering::SeqCst);
        if let Ok(mut d) = self.active_share_direction.lock() {
            *d = direction.clone();
        }

        let (source_mode, monitor_name, initial_rect, initial_hwnd) = match &second_source {
            Some(SecondDisplaySource::Monitor {
                device_name,
                label: _,
                rect,
            }) => (
                Some("monitor".to_string()),
                Some(device_name.clone()),
                Some(*rect),
                None,
            ),
            Some(SecondDisplaySource::Window { hwnd, title, rect }) => (
                Some("window".to_string()),
                Some(title.clone()),
                Some(*rect),
                Some(*hwnd),
            ),
            None => (None, None, None, None),
        };
        if let Ok(mut meta) = self.active_second_display_meta.lock() {
            *meta = if direction == "second_display" {
                Some((source_mode.clone(), monitor_name.clone(), true, true))
            } else {
                None
            };
        }
        if let Ok(mut src) = self.active_second_display_source.lock() {
            *src = if direction == "second_display" {
                second_source.clone()
            } else {
                None
            };
        }
        let is_second_monitor = direction == "second_display"
            && matches!(second_source, Some(SecondDisplaySource::Monitor { .. }));
        if is_second_monitor {
            let epoch = crate::screen::begin_second_display_extend_guard();
            self.second_display_extend_epoch
                .store(epoch, Ordering::SeqCst);
        } else {
            let prev_epoch = self.second_display_extend_epoch.swap(0, Ordering::SeqCst);
            if prev_epoch != 0 {
                tokio::task::spawn_blocking(move || {
                    crate::screen::restore_internal_display_for_epoch(prev_epoch);
                });
            }
        }

        if let Ok(mut guard) = self.active_input_target_rect.lock() {
            *guard = initial_rect;
        }
        if let Ok(mut guard) = self.active_input_target_hwnd.lock() {
            *guard = initial_hwnd;
        }

        let initial_codec = if want_h264 { "h264" } else { "jpeg" }.to_string();

        if direction == "second_display" {
            self.broadcast_to_trusted_peers(
                WsMessage::ScreenStart {
                    direction: direction.clone(),
                    fps: target_fps,
                    max_width: target_width,
                    quality: target_quality,
                    codec: Some(initial_codec.clone()),
                    bitrate_kbps: Some(current_bitrate),
                    preset: preset.clone(),
                    source_mode: source_mode.clone(),
                    monitor_name: monitor_name.clone(),
                    keep_screen_on: Some(true),
                    force_landscape: Some(true),
                },
                None,
            )
            .await;
        }

        let start_msg = Some(if direction == "second_display" {
            format!(
                "2. Ekran yayını aktif ({})",
                monitor_name.as_deref().unwrap_or("Ekran")
            )
        } else {
            "PC ekran yayını aktif".to_string()
        });
        self.broadcast_to_trusted_peers(
            WsMessage::ScreenStatus {
                active: true,
                direction: direction.clone(),
                width: None,
                height: None,
                fps: Some(target_fps),
                codec: Some(initial_codec.clone()),
                bitrate_kbps: Some(current_bitrate),
                wifi_band: peer_link.wifi_band.clone(),
                link_speed_mbps: peer_link.link_speed_mbps,
                wifi_standard: peer_link.wifi_standard.clone(),
                rtt_ms: peer_link.rtt_ms,
                message: start_msg.clone(),
                source_mode: source_mode.clone(),
                monitor_name: monitor_name.clone(),
                keep_screen_on: if direction == "second_display" {
                    Some(true)
                } else {
                    None
                },
                force_landscape: if direction == "second_display" {
                    Some(true)
                } else {
                    None
                },
            },
            None,
        )
        .await;
        self.send_ui(UiEvent::ScreenStatus {
            active: true,
            direction: direction.clone(),
            width: None,
            height: None,
            fps: Some(target_fps),
            codec: Some(initial_codec.clone()),
            bitrate_kbps: Some(current_bitrate),
            wifi_band: peer_link.wifi_band.clone(),
            link_speed_mbps: peer_link.link_speed_mbps,
            wifi_standard: peer_link.wifi_standard.clone(),
            rtt_ms: peer_link.rtt_ms,
            message: start_msg,
        });

        let eng = Arc::clone(self);
        tokio::spawn(async move {
            let mut active_fps = target_fps;
            let mut frame_period = Duration::from_micros(1_000_000 / active_fps.max(1) as u64);
            let mut last_dims: Option<(u16, u16)> = None;
            let mut announced_codec: Option<u8> = None;
            let mut last_hash: Option<u64> = None;
            let mut last_sent_at = std::time::Instant::now() - Duration::from_secs(2);
            let mut last_link_probe_at = std::time::Instant::now() - Duration::from_secs(2);
            let mut last_drop_idr_at = std::time::Instant::now() - Duration::from_secs(2);
            let mut queue_congested = false;
            let encoder_holder = Arc::new(StdMutex::new(crate::video_hw::ScreenStreamEncoder::new(
                want_h264,
                target_fps,
                current_bitrate,
                target_quality,
            )));
            let capturer_holder = Arc::new(StdMutex::new(crate::screen::ScreenCapturer::new()));
            loop {
                if eng.pc_share_gen.load(Ordering::SeqCst) != my_gen
                    || !eng.pc_share_active.load(Ordering::SeqCst)
                {
                    break;
                }
                let tick_start = std::time::Instant::now();

                let screen_senders: Vec<mpsc::Sender<Vec<u8>>> = {
                    let sessions = eng.sessions.lock().await;
                    sessions
                        .values()
                        .filter(|s| s.trusted && !s.draining)
                        .map(|s| s.screen_tx.clone())
                        .collect()
                };
                if screen_senders.is_empty() {
                    tokio::time::sleep(Duration::from_millis(60)).await;
                    continue;
                }

                if last_link_probe_at.elapsed() >= Duration::from_secs(2) {
                    last_link_probe_at = std::time::Instant::now();
                    eng.broadcast_to_trusted_peers(
                        WsMessage::LinkPing {
                            ts_ms: now_epoch_ms().max(0) as u64,
                        },
                        None,
                    )
                    .await;
                    if is_auto_preset {
                        let link = eng.best_trusted_wifi_link().await;
                        let next_kbps = aimd_bitrate_step(
                            current_bitrate,
                            link.wifi_band.as_deref(),
                            link.link_speed_mbps,
                            link.wifi_standard.as_deref(),
                            link.rtt_ms,
                            queue_congested,
                        );
                        queue_congested = false;
                        if next_kbps != current_bitrate {
                            current_bitrate = next_kbps;
                            if let Ok(mut enc) = encoder_holder.lock() {
                                enc.set_bitrate_kbps(current_bitrate);
                            }
                            eng.send_ui(UiEvent::ScreenStatus {
                                active: true,
                                direction: direction.clone(),
                                width: last_dims.map(|d| d.0),
                                height: last_dims.map(|d| d.1),
                                fps: Some(active_fps),
                                codec: announced_codec.map(|c| {
                                    if c == SCREEN_CODEC_H264 {
                                        "H.264 HW".to_string()
                                    } else {
                                        "JPEG".to_string()
                                    }
                                }),
                                bitrate_kbps: Some(current_bitrate),
                                wifi_band: link.wifi_band,
                                link_speed_mbps: link.link_speed_mbps,
                                wifi_standard: link.wifi_standard,
                                rtt_ms: link.rtt_ms,
                                message: None,
                            });
                        }
                    }
                }

                let force_keepalive = last_sent_at.elapsed() >= Duration::from_millis(1000);
                let force_keyframe = eng.pc_keyframe_requested.swap(false, Ordering::SeqCst);
                let prev_hash = last_hash;
                let src_clone = second_source.clone();
                let enc_c = Arc::clone(&encoder_holder);
                let cap_c = Arc::clone(&capturer_holder);
                let cap_res = tokio::task::spawn_blocking(move || {
                    let mut enc = enc_c
                        .lock()
                        .map_err(|_| "Encoder kilidi alınamadı".to_string())?;
                    match src_clone {
                        Some(SecondDisplaySource::Monitor { rect, .. }) => {
                            let mut cap = cap_c
                                .lock()
                                .map_err(|_| "DXGI yakalayıcı kilidi alınamadı".to_string())?;
                            cap.capture_rect_if_changed(
                                rect,
                                target_width,
                                prev_hash,
                                force_keepalive,
                                force_keyframe,
                                &mut enc,
                            )
                        }
                        Some(SecondDisplaySource::Window { hwnd, .. }) => {
                            crate::screen::capture_window_encoded_if_changed(
                                hwnd,
                                target_width,
                                prev_hash,
                                force_keepalive,
                                force_keyframe,
                                &mut enc,
                            )
                        }
                        None => {
                            let mut cap = cap_c
                                .lock()
                                .map_err(|_| "DXGI yakalayıcı kilidi alınamadı".to_string())?;
                            cap.capture_rect_if_changed(
                                crate::screen::virtual_screen_rect(),
                                target_width,
                                prev_hash,
                                force_keepalive,
                                force_keyframe,
                                &mut enc,
                            )
                        }
                    }
                })
                .await;

                match cap_res {
                    Ok(Ok(crate::screen::ScreenStreamCaptureOutput::Unchanged(h))) => {
                        last_hash = Some(h);
                    }
                    Ok(Ok(crate::screen::ScreenStreamCaptureOutput::Frame {
                        codec,
                        is_hardware,
                        width: w,
                        height: h,
                        payload,
                        hash,
                        rect,
                    })) => {
                        last_hash = Some(hash);
                        last_sent_at = std::time::Instant::now();
                        if second_source.is_some() {
                            if let Ok(mut guard) = eng.active_input_target_rect.lock() {
                                *guard = Some(rect);
                            }
                        }
                        if codec == SCREEN_CODEC_JPEG && active_fps > 30 {
                            active_fps = 30;
                            frame_period = Duration::from_micros(1_000_000 / 30);
                        }
                        let ts = now_epoch_ms().max(0) as u64;
                        if let Ok(frame) = encode_screen_frame(
                            codec,
                            SCREEN_SOURCE_WINDOWS,
                            w,
                            h,
                            ts,
                            &payload,
                        ) {
                            for tx in screen_senders {
                                // Backpressure: capacity 1 drops stale frames immediately; throttle
                                // drop-induced keyframe requests so congestion doesn't cause an IDR storm.
                                if tx.try_send(frame.clone()).is_err() {
                                    queue_congested = true;
                                    if codec == SCREEN_CODEC_H264
                                        && last_drop_idr_at.elapsed() >= Duration::from_millis(600)
                                    {
                                        last_drop_idr_at = std::time::Instant::now();
                                        eng.pc_keyframe_requested.store(true, Ordering::SeqCst);
                                    }
                                }
                            }
                            if last_dims != Some((w, h)) || announced_codec != Some(codec) {
                                last_dims = Some((w, h));
                                announced_codec = Some(codec);
                                let link = eng.best_trusted_wifi_link().await;
                                let codec_name = if codec == SCREEN_CODEC_H264 {
                                    "h264".to_string()
                                } else {
                                    "jpeg".to_string()
                                };
                                let ui_codec = if codec == SCREEN_CODEC_H264 {
                                    if is_hardware {
                                        "H.264 HW".to_string()
                                    } else {
                                        "H.264 MFT".to_string()
                                    }
                                } else {
                                    "JPEG".to_string()
                                };
                                eng.broadcast_to_trusted_peers(
                                    WsMessage::ScreenStatus {
                                        active: true,
                                        direction: direction.clone(),
                                        width: Some(w),
                                        height: Some(h),
                                        fps: Some(active_fps),
                                        codec: Some(codec_name),
                                        bitrate_kbps: Some(current_bitrate),
                                        wifi_band: link.wifi_band.clone(),
                                        link_speed_mbps: link.link_speed_mbps,
                                        wifi_standard: link.wifi_standard.clone(),
                                        rtt_ms: link.rtt_ms,
                                        message: None,
                                        source_mode: source_mode.clone(),
                                        monitor_name: monitor_name.clone(),
                                        keep_screen_on: if direction == "second_display" {
                                            Some(true)
                                        } else {
                                            None
                                        },
                                        force_landscape: if direction == "second_display" {
                                            Some(true)
                                        } else {
                                            None
                                        },
                                    },
                                    None,
                                )
                                .await;
                                eng.send_ui(UiEvent::ScreenStatus {
                                    active: true,
                                    direction: direction.clone(),
                                    width: Some(w),
                                    height: Some(h),
                                    fps: Some(active_fps),
                                    codec: Some(ui_codec),
                                    bitrate_kbps: Some(current_bitrate),
                                    wifi_band: link.wifi_band,
                                    link_speed_mbps: link.link_speed_mbps,
                                    wifi_standard: link.wifi_standard,
                                    rtt_ms: link.rtt_ms,
                                    message: Some(if direction == "second_display" {
                                        format!("2. Ekran paylaşılıyor ({w}x{h})")
                                    } else {
                                        format!("PC ekranı paylaşılıyor ({w}x{h})")
                                    }),
                                });
                            }
                        }
                    }
                    Ok(Err(err)) => {
                        eng.stop_pc_screen_share(&err, true).await;
                        break;
                    }
                    Err(_) => break,
                }

                let elapsed = tick_start.elapsed();
                if elapsed < frame_period {
                    tokio::time::sleep(frame_period - elapsed).await;
                }
            }
        });
    }

    pub async fn toggle_pc_screen_dim(&self) -> bool {
        let dimmed = tokio::task::spawn_blocking(crate::screen::toggle_pc_screen_dim)
            .await
            .unwrap_or(false);
        self.send_ui(UiEvent::ScreenDimChanged { pc_dimmed: dimmed });
        dimmed
    }

    pub async fn stop_pc_screen_share(&self, reason: &str, notify_peers: bool) {
        let was_active = self.pc_share_active.swap(false, Ordering::SeqCst);
        self.pc_share_gen.fetch_add(1, Ordering::SeqCst);
        let prev_epoch = self.second_display_extend_epoch.swap(0, Ordering::SeqCst);
        if prev_epoch != 0 {
            tokio::task::spawn_blocking(move || {
                crate::screen::restore_internal_display_for_epoch(prev_epoch);
            });
        }

        if let Ok(mut meta) = self.active_second_display_meta.lock() {
            *meta = None;
        }
        if let Ok(mut src) = self.active_second_display_source.lock() {
            *src = None;
        }
        if let Ok(mut guard) = self.active_input_target_rect.lock() {
            *guard = None;
        }
        if let Ok(mut guard) = self.active_input_target_hwnd.lock() {
            *guard = None;
        }
        let dir = self
            .active_share_direction
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| "pc_to_phone".to_string());
        if notify_peers {
            self.broadcast_to_trusted_peers(
                WsMessage::ScreenStop {
                    reason: reason.to_string(),
                },
                None,
            )
            .await;
        }
        if was_active {
            if self.audio_enabled.load(Ordering::Relaxed) {
                self.set_audio_enabled(false, notify_peers).await;
            }
            let msg = if reason.is_empty() {
                "Ekran paylaşımı durduruldu".to_string()
            } else {
                reason.to_string()
            };
            self.broadcast_to_trusted_peers(
                WsMessage::ScreenStatus {
                    active: false,
                    direction: dir.clone(),
                    width: None,
                    height: None,
                    fps: None,
                    codec: None,
                    bitrate_kbps: None,
                    wifi_band: None,
                    link_speed_mbps: None,
                    wifi_standard: None,
                    rtt_ms: None,
                    message: Some(msg.clone()),
                    source_mode: None,
                    monitor_name: None,
                    keep_screen_on: None,
                    force_landscape: None,
                },
                None,
            )
            .await;
            self.send_ui(UiEvent::ScreenStatus {
                active: false,
                direction: dir,
                width: None,
                height: None,
                fps: None,
                codec: None,
                bitrate_kbps: None,
                wifi_band: None,
                link_speed_mbps: None,
                wifi_standard: None,
                rtt_ms: None,
                message: Some(msg),
            });
        }
    }

    pub async fn request_phone_screen_start(
        &self,
        fps: u8,
        max_width: u16,
        quality: u8,
        bitrate_kbps: u32,
        codec: Option<String>,
        preset: Option<String>,
    ) {
        let want_h264 = codec.as_deref().unwrap_or("h264") != "jpeg";
        let bt_only = self.is_bt_only_session().await;
        let mut target_fps = if want_h264 {
            fps.clamp(5, 60)
        } else {
            fps.clamp(5, 30)
        };
        let mut target_width = max_width.clamp(360, 1280);
        let mut target_bitrate = bitrate_kbps.clamp(300, 25_000);
        if bt_only {
            target_fps = target_fps.min(BT_MAX_VIDEO_FPS);
            target_width = target_width.min(480);
            target_bitrate = target_bitrate.clamp(300, BT_MAX_VIDEO_BITRATE_KBPS);
        }
        self.broadcast_to_trusted_peers(
            WsMessage::ScreenStart {
                direction: "phone_to_pc".to_string(),
                fps: target_fps,
                max_width: target_width,
                quality: quality.clamp(25, 95),
                codec: Some(if want_h264 { "h264" } else { "jpeg" }.to_string()),
                bitrate_kbps: Some(target_bitrate),
                preset,
                source_mode: None,
                monitor_name: None,
                keep_screen_on: None,
                force_landscape: None,
            },
            None,
        )
        .await;
    }

    pub async fn request_remote_keyframe(&self) {
        self.broadcast_to_trusted_peers(WsMessage::ScreenKeyframe {}, None)
            .await;
    }

    pub async fn stop_phone_screen_share(&self, reason: &str) {
        self.broadcast_to_trusted_peers(
            WsMessage::ScreenStop {
                reason: reason.to_string(),
            },
            None,
        )
        .await;
        self.send_ui(UiEvent::ScreenStatus {
            active: false,
            direction: "phone_to_pc".to_string(),
            width: None,
            height: None,
            fps: None,
            codec: None,
            bitrate_kbps: None,
            wifi_band: None,
            link_speed_mbps: None,
            wifi_standard: None,
            rtt_ms: None,
            message: Some("Telefon ekranı izleme durduruldu".to_string()),
        });
    }

    pub async fn send_remote_input(&self, ev: RemoteInputEvent) {
        self.broadcast_to_trusted_peers(ev.into_ws_message(), None)
            .await;
    }

    fn ensure_screen_decoder_started(self: &Arc<Self>) {
        if self
            .screen_decoder_started
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }
        let slot = Arc::clone(&self.latest_rx_screen);
        let notify = Arc::clone(&self.rx_screen_notify);
        let ui_tx = self.ui_tx.clone();
        let repaint_cb = Arc::clone(&self.repaint_cb);
        let ui_hidden = Arc::clone(&self.ui_hidden);
        let eng_weak = Arc::downgrade(self);
        tokio::spawn(async move {
            let h264_dec: Arc<StdMutex<Option<crate::video_hw::H264HwDecoder>>> =
                Arc::new(StdMutex::new(None));
            let mut last_codec_seen: Option<u8> = None;
            let mut h264_seeded = false;
            let mut h264_waiting_idr = false;
            let mut last_idr_req_at = std::time::Instant::now() - Duration::from_secs(5);
            let mut fps_window_start = std::time::Instant::now();
            let mut fps_frames = 0u32;
            let mut measured_fps: Option<u8> = None;
            let mut last_reported_fps: Option<u8> = None;

            let emit_decoded = |codec: u8,
                                codec_label: String,
                                width: u16,
                                height: u16,
                                source: u8,
                                timestamp_ms: u64,
                                rgba: Vec<u8>,
                                last_codec: &mut Option<u8>,
                                fps_start: &mut std::time::Instant,
                                fps_cnt: &mut u32,
                                cur_fps: &mut Option<u8>,
                                rep_fps: &mut Option<u8>| {
                if ui_hidden.load(Ordering::Relaxed) {
                    return;
                }
                *fps_cnt = fps_cnt.saturating_add(1);
                let elapsed = fps_start.elapsed();
                if elapsed >= Duration::from_secs(1) {
                    let est = ((*fps_cnt as f64) / elapsed.as_secs_f64())
                        .round()
                        .clamp(1.0, 120.0) as u8;
                    *cur_fps = Some(est);
                    *fps_cnt = 0;
                    *fps_start = std::time::Instant::now();
                }
                if *last_codec != Some(codec) || (*cur_fps).is_some() && *rep_fps != *cur_fps {
                    *last_codec = Some(codec);
                    *rep_fps = *cur_fps;
                    let _ = ui_tx.send(UiEvent::ScreenStatus {
                        active: true,
                        direction: "phone_to_pc".to_string(),
                        width: Some(width),
                        height: Some(height),
                        fps: *cur_fps,
                        codec: Some(codec_label),
                        bitrate_kbps: None,
                        wifi_band: None,
                        link_speed_mbps: None,
                        wifi_standard: None,
                        rtt_ms: None,
                        message: None,
                    });
                }
                let _ = ui_tx.send(UiEvent::ScreenFrame {
                    source,
                    width,
                    height,
                    timestamp_ms,
                    rgba_bytes: rgba,
                });
                if let Ok(guard) = repaint_cb.lock() {
                    if let Some(cb) = guard.as_ref() {
                        cb();
                    }
                }
            };

            loop {
                let next = {
                    let mut guard = slot.lock().unwrap_or_else(|e| e.into_inner());
                    guard.pop_front()
                };
                let Some(raw) = next else {
                    notify.notified().await;
                    continue;
                };

                if raw.codec == SCREEN_CODEC_H264 {
                    let is_idr_sps = crate::video_hw::has_annex_b_idr_with_sps_pps(&raw.payload);
                    if let Some(eng) = eng_weak.upgrade() {
                        if eng.rx_keyframe_needed.swap(false, Ordering::SeqCst) && !is_idr_sps {
                            h264_seeded = false;
                            last_codec_seen = None;
                        }
                    }
                    if !h264_seeded && !is_idr_sps {
                        if !h264_waiting_idr || last_idr_req_at.elapsed() >= Duration::from_millis(800) {
                            h264_waiting_idr = true;
                            last_idr_req_at = std::time::Instant::now();
                            if let Some(eng) = eng_weak.upgrade() {
                                eng.request_remote_keyframe().await;
                            }
                        }
                        continue;
                    }
                    h264_waiting_idr = false;
                    let dec_holder = Arc::clone(&h264_dec);
                    let w_hint = raw.width;
                    let h_hint = raw.height;
                    let payload = raw.payload;
                    let decoded = tokio::task::spawn_blocking(move || {
                        let mut guard = dec_holder
                            .lock()
                            .map_err(|_| "H.264 decoder kilit hatası".to_string())?;
                        let even_w = (w_hint & !1).max(16);
                        let even_h = (h_hint & !1).max(16);
                        let recreate = match guard.as_ref() {
                            Some(d) => {
                                (d.width != even_w || d.height != even_h) && is_idr_sps
                            }
                            None => true,
                        };
                        if recreate {
                            *guard = Some(crate::video_hw::H264HwDecoder::new(even_w, even_h)?);
                        }
                        let dec = guard.as_mut().unwrap();
                        let is_hw = dec.is_hardware;
                        let res = dec.decode_annex_b(&payload)?;
                        Ok::<_, String>((is_hw, res))
                    })
                    .await;

                    match decoded {
                        Ok(Ok((is_hw, Some((dw, dh, rgba))))) => {
                            h264_seeded = true;
                            let label = if is_hw {
                                "H.264 HW".to_string()
                            } else {
                                "H.264 MFT".to_string()
                            };
                            emit_decoded(
                                SCREEN_CODEC_H264,
                                label,
                                dw,
                                dh,
                                raw.source,
                                raw.timestamp_ms,
                                rgba,
                                &mut last_codec_seen,
                                &mut fps_window_start,
                                &mut fps_frames,
                                &mut measured_fps,
                                &mut last_reported_fps,
                            );
                        }
                        Ok(Ok((_is_hw, None))) => {
                            // WMF H.264 MFT often buffers the first 1-2 frames (NEED_MORE_INPUT)
                            // before producing output; mark seeded so subsequent P-frames are NOT dropped.
                            if is_idr_sps {
                                h264_seeded = true;
                            }
                        }
                        Ok(Err(_)) | Err(_) => {
                            if let Ok(mut g) = h264_dec.lock() {
                                *g = None;
                            }
                            h264_seeded = false;
                            last_codec_seen = None;
                            if let Some(eng) = eng_weak.upgrade() {
                                eng.request_phone_screen_start(
                                    30,
                                    900,
                                    76,
                                    7000,
                                    Some("jpeg".to_string()),
                                    None,
                                )
                                .await;
                            }
                        }
                    }
                } else {
                    h264_seeded = false;
                    let jpeg = raw.payload;
                    let decoded = tokio::task::spawn_blocking(move || {
                        crate::protocol::decode_screen_jpeg_to_rgba(&jpeg)
                    })
                    .await;
                    if let Ok(Ok((dec_w, dec_h, rgba))) = decoded {
                        let w = (dec_w.min(u16::MAX as u32) as u16).max(raw.width.min(1));
                        let h = (dec_h.min(u16::MAX as u32) as u16).max(raw.height.min(1));
                        emit_decoded(
                            SCREEN_CODEC_JPEG,
                            "JPEG".to_string(),
                            w,
                            h,
                            raw.source,
                            raw.timestamp_ms,
                            rgba,
                            &mut last_codec_seen,
                            &mut fps_window_start,
                            &mut fps_frames,
                            &mut measured_fps,
                            &mut last_reported_fps,
                        );
                    }
                }
            }
        });
    }

    fn handle_screen_frame(self: &Arc<Self>, frame: &[u8]) {
        if let Ok((hdr, payload)) = decode_screen_frame(frame) {
            self.ensure_screen_decoder_started();
            if let Ok(mut guard) = self.latest_rx_screen.lock() {
                if hdr.codec == SCREEN_CODEC_JPEG {
                    guard.clear();
                } else if hdr.codec == SCREEN_CODEC_H264 {
                    let has_idr = crate::video_hw::has_annex_b_idr(payload);
                    if has_idr || guard.len() >= 8 {
                        if !has_idr && !guard.is_empty() {
                            self.rx_keyframe_needed.store(true, Ordering::SeqCst);
                        }
                        guard.clear();
                    }
                }
                guard.push_back(RawIncomingScreenFrame {
                    codec: hdr.codec,
                    source: hdr.source,
                    width: hdr.width,
                    height: hdr.height,
                    timestamp_ms: hdr.timestamp_ms,
                    payload: payload.to_vec(),
                });
            }
            self.rx_screen_notify.notify_one();
        }
    }

    pub async fn shutdown_all(&self) {
        {
            let guard = self.p2p_stop_flag.lock().unwrap_or_else(|e| e.into_inner());
            guard.store(true, Ordering::SeqCst);
        }
        self.p2p_listener_started.store(false, Ordering::SeqCst);
        self.usb_stop_flag.store(true, Ordering::SeqCst);
        self.usb_listeners_started.store(false, Ordering::SeqCst);
        self.bt_stop_flag.store(true, Ordering::SeqCst);
        self.bt_listener_started.store(false, Ordering::SeqCst);
        let bt_handle = self
            .bt_server_handle
            .lock()
            .ok()
            .and_then(|mut guard| guard.take());
        if let Some(h) = bt_handle {
            let _ = tokio::task::spawn_blocking(move || h.stop()).await;
        }
        crate::usb::remove_all_adb_reverses(&self.adb_status, self.ws_port).await;
        self.nostr_rooms_notify.notify_waiters();
        self.shutdown_notify.notify_waiters();
        if self.audio_enabled.load(Ordering::Relaxed) {
            self.set_audio_enabled(false, false).await;
        }
        if self.pc_share_active.load(Ordering::Relaxed) {
            self.stop_pc_screen_share("Hizmet durduruldu", false).await;
        }
        {
            let mut outbound = self.outbound_files.lock().await;
            for (_, st) in outbound.drain() {
                st.cancel_flag.store(true, Ordering::Relaxed);
            }
        }
        {
            let mut inbound = self.inbound_files.lock().await;
            for (_, mut st) in inbound.drain() {
                drop(st.file_handle.take());
                let _ = std::fs::remove_file(&st.part_path);
            }
        }
        let notifies: Vec<Arc<Notify>> = {
            let mut sessions = self.sessions.lock().await;
            let list = sessions
                .values()
                .map(|s| Arc::clone(&s.disconnect_notify))
                .collect();
            sessions.clear();
            list
        };
        if let Ok(mut senders) = self.audio_senders.lock() {
            senders.clear();
        }
        for n in notifies {
            n.notify_waiters();
        }
    }

    pub async fn start_ws_server(self: &Arc<Self>) -> Result<u16, String> {
        let addr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, self.ws_port));
        let mut bound_listener: Option<TcpListener> = None;
        let mut last_err = String::new();
        for attempt in 0..8 {
            let socket = Socket::new(Domain::IPV4, Type::STREAM, Some(Protocol::TCP))
                .map_err(|e| format!("TCP soketi oluşturulamadı: {e}"))?;
            #[cfg(windows)]
            set_exclusive_addr_use(&socket)
                .map_err(|e| format!("SO_EXCLUSIVEADDRUSE ayarlanamadı: {e}"))?;
            #[cfg(not(windows))]
            socket
                .set_reuse_address(true)
                .map_err(|e| format!("SO_REUSEADDR ayarlanamadı: {e}"))?;
            socket
                .set_nodelay(true)
                .map_err(|e| format!("TCP_NODELAY ayarlanamadı: {e}"))?;
            socket
                .set_nonblocking(true)
                .map_err(|e| format!("Non-blocking ayarlanamadı: {e}"))?;
            match socket.bind(&addr.into()) {
                Ok(()) => {
                    socket
                        .listen(128)
                        .map_err(|e| format!("TCP listen hatası: {e}"))?;
                    let std_listener: std::net::TcpListener = socket.into();
                    let listener = TcpListener::from_std(std_listener)
                        .map_err(|e| format!("Tokio TcpListener hatası: {e}"))?;
                    bound_listener = Some(listener);
                    break;
                }
                Err(e) => {
                    last_err = format!("WS portu {} dinlenemedi: {e}", self.ws_port);
                    if attempt == 0 && self.ws_port != 0 {
                        let _ = crate::service::send_helper_request(
                            &crate::service::HelperRequest::YieldWsPort,
                        );
                    }
                    if self.ws_port == 0 {
                        return Err(last_err);
                    }
                    tokio::time::sleep(Duration::from_millis(180)).await;
                }
            }
        }
        let listener = bound_listener.ok_or(last_err)?;
        let bound_port = listener
            .local_addr()
            .map(|a| a.port())
            .unwrap_or(self.ws_port);

        if self.ws_port != 0 {
            self.start_usb_listeners();
            self.start_bt_listener();
        }

        let engine = Arc::clone(self);
        let shutdown_ws = Arc::clone(&self.shutdown_notify);
        tokio::spawn(async move {
            loop {
                let accepted = tokio::select! {
                    _ = shutdown_ws.notified() => break,
                    res = listener.accept() => res,
                };
                match accepted {
                    Ok((stream, peer_addr)) => {
                        let usb_info = engine.resolve_usb_peer_info(peer_addr.ip());
                        tune_tcp_stream_for_transport(&stream, usb_info.is_some());
                        let eng = Arc::clone(&engine);
                        tokio::spawn(async move {
                            #[allow(clippy::result_large_err)]
                            let ws_res = tokio_tungstenite::accept_hdr_async(
                                stream,
                                |req: &Request, resp: Response| -> Result<Response, ErrorResponse> {
                                    if req.uri().path() == WS_PATH {
                                        Ok(resp)
                                    } else {
                                        let mut err =
                                            ErrorResponse::new(Some("Not Found".to_string()));
                                        *err.status_mut() = StatusCode::NOT_FOUND;
                                        Err(err)
                                    }
                                },
                            )
                            .await;

                            if let Ok(ws_stream) = ws_res {
                                let transport = if usb_info.is_some() { "usb" } else { "lan" };
                                eng.handle_ws_session_with_mode(
                                    ws_stream,
                                    peer_addr.to_string(),
                                    true,
                                    None,
                                    transport,
                                    usb_info,
                                )
                                .await;
                            }
                        });
                    }
                    Err(e) => {
                        eprintln!("WS accept hatası: {e}");
                        tokio::time::sleep(Duration::from_millis(50)).await;
                    }
                }
            }
        });

        Ok(bound_port)
    }

    pub async fn start_udp_discovery(self: &Arc<Self>, udp_port: u16) -> Result<(), String> {
        let addr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, udp_port));
        let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))
            .map_err(|e| format!("UDP soketi oluşturulamadı: {e}"))?;
        socket
            .set_reuse_address(true)
            .map_err(|e| format!("UDP SO_REUSEADDR ayarlanamadı: {e}"))?;
        socket
            .set_broadcast(true)
            .map_err(|e| format!("UDP SO_BROADCAST ayarlanamadı: {e}"))?;
        socket
            .set_nonblocking(true)
            .map_err(|e| format!("UDP nonblocking ayarlanamadı: {e}"))?;
        socket
            .bind(&addr.into())
            .map_err(|e| format!("UDP port {} bağlanamadı: {e}", udp_port))?;

        let std_udp: std::net::UdpSocket = socket.into();
        let udp = Arc::new(
            UdpSocket::from_std(std_udp).map_err(|e| format!("Tokio UdpSocket hatası: {e}"))?,
        );

        let eng_tx = Arc::clone(self);
        let udp_tx = Arc::clone(&udp);
        let shutdown_tx = Arc::clone(&self.shutdown_notify);
        let burst_notify = Arc::clone(&self.usb_burst_notify);
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_millis(1500));
            loop {
                tokio::select! {
                    _ = shutdown_tx.notified() => break,
                    _ = interval.tick() => {}
                    _ = burst_notify.notified() => {}
                }
                let (device_id, device_name, note_count) = {
                    let s = eng_tx.store.lock().await;
                    (
                        s.device.device_id.clone(),
                        s.device.device_name.clone(),
                        s.active_note_count(),
                    )
                };
                let usb_bcasts: Vec<Ipv4Addr> = eng_tx
                    .usb_ifaces
                    .lock()
                    .map(|g| g.iter().map(|i| i.broadcast).collect())
                    .unwrap_or_default();
                let ts = now_epoch_ms();
                let lan_beacon = UdpBeacon {
                    proto: PROTO_VERSION.to_string(),
                    device_id: device_id.clone(),
                    device_name: device_name.clone(),
                    platform: "windows".to_string(),
                    ws_port: eng_tx.ws_port,
                    note_count,
                    ts,
                    transport_hint: None,
                };
                let usb_beacon = UdpBeacon {
                    transport_hint: Some("usb".to_string()),
                    ..lan_beacon.clone()
                };
                let lan_bytes = serde_json::to_vec(&lan_beacon).ok();
                let usb_bytes = serde_json::to_vec(&usb_beacon).ok();
                let mut targets = broadcast_ipv4_addresses();
                for b in &usb_bcasts {
                    if !targets.contains(b) {
                        targets.push(*b);
                    }
                }
                for bcast_ip in targets {
                    let target = SocketAddrV4::new(bcast_ip, udp_port);
                    let payload = if usb_bcasts.contains(&bcast_ip) {
                        usb_bytes.as_ref().or(lan_bytes.as_ref())
                    } else {
                        lan_bytes.as_ref()
                    };
                    if let Some(bytes) = payload {
                        let _ = udp_tx.send_to(bytes, target).await;
                    }
                }
            }
        });

        let eng_rx = Arc::clone(self);
        let shutdown_rx = Arc::clone(&self.shutdown_notify);
        tokio::spawn(async move {
            let mut buf = vec![0u8; 4096];
            loop {
                let recv = tokio::select! {
                    _ = shutdown_rx.notified() => break,
                    res = udp.recv_from(&mut buf) => res,
                };
                match recv {
                    Ok((len, src)) => {
                        if let Ok(beacon) = serde_json::from_slice::<UdpBeacon>(&buf[..len]) {
                            if beacon.proto != PROTO_VERSION {
                                continue;
                            }
                            let self_id = eng_rx.store.lock().await.device.device_id.clone();
                            if beacon.device_id == self_id {
                                continue;
                            }
                            let ip = src.ip().to_string();
                            let now = now_epoch_ms();
                            let mut should_dial = false;
                            let mut dial_pair_token: Option<String> = None;
                            let dial_addr = format!("{}:{}", ip, beacon.ws_port);

                            {
                                let mut disc = eng_rx.discovered.lock().await;
                                let entry = disc
                                    .entry(beacon.device_id.clone())
                                    .or_insert_with(|| DiscoveredEntry {
                                        device_id: beacon.device_id.clone(),
                                        device_name: beacon.device_name.clone(),
                                        platform: beacon.platform.clone(),
                                        ip: ip.clone(),
                                        ws_port: beacon.ws_port,
                                        note_count: beacon.note_count,
                                        last_seen_ms: now,
                                        last_dial_ms: 0,
                                    });
                                entry.device_name = beacon.device_name.clone();
                                entry.platform = beacon.platform.clone();
                                entry.ip = ip;
                                entry.ws_port = beacon.ws_port;
                                entry.note_count = beacon.note_count;
                                entry.last_seen_ms = now;

                                if beacon.ws_port > 0
                                    && self_id < beacon.device_id
                                    && now - entry.last_dial_ms > 5000
                                {
                                    let paired_tok = eng_rx
                                        .store
                                        .lock()
                                        .await
                                        .paired_devices
                                        .get(&beacon.device_id)
                                        .map(|d| d.pair_token.clone())
                                        .filter(|t| !t.is_empty());
                                    if paired_tok.is_some() {
                                        let already_connected = eng_rx
                                            .sessions
                                            .lock()
                                            .await
                                            .values()
                                            .any(|s| s.device_id.as_deref() == Some(&beacon.device_id));
                                        if !already_connected {
                                            entry.last_dial_ms = now;
                                            dial_pair_token = paired_tok;
                                            should_dial = true;
                                        }
                                    }
                                }
                            }

                            eng_rx.emit_peers().await;

                            if should_dial {
                                let eng_dial = Arc::clone(&eng_rx);
                                let tok = dial_pair_token;
                                tokio::spawn(async move {
                                    let _ = eng_dial
                                        .connect_to_addr_with_token(&dial_addr, tok)
                                        .await;
                                });
                            }
                        }
                    }
                    Err(_) => {
                        tokio::time::sleep(Duration::from_millis(50)).await;
                    }
                }
            }
        });

        Ok(())
    }

    pub async fn connect_to_addr(self: &Arc<Self>, raw_addr: &str) -> Result<(), String> {
        self.connect_to_addr_with_token(raw_addr, None).await
    }

    fn resolve_usb_peer_info(
        &self,
        ip: std::net::IpAddr,
    ) -> Option<(crate::usb::UsbInterfaceMode, Option<u32>)> {
        let std::net::IpAddr::V4(v4) = ip else {
            return None;
        };
        let adb_enabled = self.adb_usb_bridge_enabled.load(Ordering::Relaxed);
        let guard = self.usb_ifaces.lock().ok()?;
        let mode = crate::usb::is_usb_peer_ipv4_with_adb(v4, &guard, adb_enabled)?;
        let speed_mbps = if mode == crate::usb::UsbInterfaceMode::Adb {
            Some(480)
        } else {
            let peer_u32 = u32::from(v4);
            guard
                .iter()
                .find(|i| {
                    let mask = u32::from(i.netmask);
                    mask != 0 && (peer_u32 & mask) == (u32::from(i.ip) & mask)
                })
                .and_then(|i| i.speed_mbps)
                .or(Some(480))
        };
        Some((mode, speed_mbps))
    }

    pub async fn connect_to_addr_with_token(
        self: &Arc<Self>,
        raw_addr: &str,
        pair_token: Option<String>,
    ) -> Result<(), String> {
        let trimmed = raw_addr.trim();
        if trimmed.is_empty() {
            return Err("Geçerli bir IP adresi girin".to_string());
        }
        let host_port = if trimmed.contains(':') {
            trimmed.to_string()
        } else {
            format!("{trimmed}:{WS_SERVER_PORT}")
        };
        let stream = TcpStream::connect(&host_port)
            .await
            .map_err(|e| format!("Bağlanılamadı ({host_port}): {e}"))?;
        let usb_info = stream
            .peer_addr()
            .ok()
            .and_then(|sa| self.resolve_usb_peer_info(sa.ip()));
        tune_tcp_stream_for_transport(&stream, usb_info.is_some());
        let url = format!("ws://{host_port}{WS_PATH}");
        let (ws_stream, _) = tokio_tungstenite::client_async(&url, stream)
            .await
            .map_err(|e| format!("WebSocket el sıkışması başarısız ({url}): {e}"))?;

        let eng = Arc::clone(self);
        tokio::spawn(async move {
            let transport = if usb_info.is_some() { "usb" } else { "lan" };
            eng.handle_ws_session_with_mode(
                ws_stream,
                host_port,
                false,
                pair_token,
                transport,
                usb_info,
            )
            .await;
        });
        Ok(())
    }

    async fn handle_ws_session_with_mode<S>(
        self: &Arc<Self>,
        ws_stream: tokio_tungstenite::WebSocketStream<S>,
        peer_addr: String,
        is_inbound: bool,
        outbound_pair_token: Option<String>,
        transport: &str,
        usb_info: Option<(crate::usb::UsbInterfaceMode, Option<u32>)>,
    ) where
        S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    {
        let conn_id = self.next_conn_id.fetch_add(1, Ordering::Relaxed);
        let (mut ws_write, mut ws_read) = ws_stream.split();
        let (ctrl_tx, mut ctrl_rx) = mpsc::unbounded_channel::<WsMessage>();
        let (bin_tx, mut bin_rx) = mpsc::channel::<OutboundBinItem>(8);
        let (screen_tx, mut screen_rx) = mpsc::channel::<Vec<u8>>(1);
        let (audio_tx, mut audio_rx) = mpsc::channel::<Vec<u8>>(4);
        let disconnect_notify = Arc::new(Notify::new());
        let local_e2ee_nonce = generate_e2ee_nonce();
        let e2ee_slot: Arc<StdMutex<Option<E2eeSession>>> = Arc::new(StdMutex::new(None));
        let usb_std = usb_info.map(|(m, _)| m.wifi_standard_tag().to_string());
        let usb_speed = usb_info.and_then(|(_, spd)| spd.or(Some(480)));
        let now_inst = std::time::Instant::now();

        {
            let mut sessions = self.sessions.lock().await;
            sessions.insert(
                conn_id,
                PeerSession {
                    ctrl_tx: ctrl_tx.clone(),
                    bin_tx: bin_tx.clone(),
                    screen_tx,
                    audio_tx,
                    device_id: None,
                    device_name: peer_addr.clone(),
                    platform: "unknown".to_string(),
                    addr: peer_addr.clone(),
                    transport: transport.to_string(),
                    rtt_ms: None,
                    wifi_band: None,
                    link_speed_mbps: usb_speed,
                    wifi_standard: usb_std.clone(),
                    trusted: false,
                    local_e2ee_nonce: local_e2ee_nonce.clone(),
                    remote_e2ee_nonce: None,
                    e2ee: Arc::clone(&e2ee_slot),
                    active_challenge: None,
                    disconnect_notify: Arc::clone(&disconnect_notify),
                    connected_at: now_inst,
                    last_rx_at: now_inst,
                    draining: false,
                },
            );
        }

        // Send Hello immediately (DO NOT send sync_request until session becomes trusted)
        {
            let store = self.store.lock().await;
            let hello = WsMessage::Hello {
                device_id: store.device.device_id.clone(),
                device_name: store.device.device_name.clone(),
                platform: "windows".to_string(),
                proto: PROTO_VERSION.to_string(),
                pair_token: outbound_pair_token.clone(),
                wifi_band: None,
                link_speed_mbps: usb_speed,
                wifi_standard: usb_std,
                rtt_ms: None,
                e2ee: Some(E2EE_PROTO_ALG.to_string()),
                e2ee_nonce: Some(local_e2ee_nonce),
                transport: Some(transport.to_string()),
            };
            let _ = ctrl_tx.send(hello);
        }

        let e2ee_write = Arc::clone(&e2ee_slot);
        let write_handle = tokio::spawn(async move {
            loop {
                tokio::select! {
                    biased;
                    maybe_msg = ctrl_rx.recv() => {
                        match maybe_msg {
                            Some(msg) => {
                                match encode_outbound_ws_msg(&msg, &e2ee_write, false) {
                                    Ok(OutboundWsWire::Text(txt)) => {
                                        if ws_write.send(Message::Text(txt)).await.is_err() {
                                            break;
                                        }
                                    }
                                    Ok(OutboundWsWire::Binary(bin)) => {
                                        if ws_write.send(Message::Binary(bin)).await.is_err() {
                                            break;
                                        }
                                    }
                                    Err(_) => break,
                                }
                            }
                            None => break,
                        }
                    }
                    maybe_audio = audio_rx.recv() => {
                        match maybe_audio {
                            Some(bytes) => {
                                let wire = encode_outbound_binary(E2EE_INNER_SKAU, bytes, &e2ee_write, false);
                                if let Ok(frame) = wire {
                                    if ws_write.send(Message::Binary(frame)).await.is_err() {
                                        break;
                                    }
                                }
                            }
                            None => break,
                        }
                    }
                    maybe_screen = screen_rx.recv() => {
                        match maybe_screen {
                            Some(bytes) => {
                                if let Ok(frame) = encode_outbound_binary(E2EE_INNER_SKSC, bytes, &e2ee_write, false) {
                                    if ws_write.send(Message::Binary(frame)).await.is_err() {
                                        break;
                                    }
                                }
                            }
                            None => break,
                        }
                    }
                    maybe_bin = bin_rx.recv() => {
                        match maybe_bin {
                            Some(OutboundBinItem::FileChunk(bytes)) => {
                                if let Ok(frame) = encode_outbound_binary(E2EE_INNER_FILE_CHUNK, bytes, &e2ee_write, false) {
                                    if ws_write.send(Message::Binary(frame)).await.is_err() {
                                        break;
                                    }
                                }
                            }
                            Some(OutboundBinItem::OrderedCtrl(msg)) => {
                                match encode_outbound_ws_msg(&msg, &e2ee_write, false) {
                                    Ok(OutboundWsWire::Text(txt)) => {
                                        if ws_write.send(Message::Text(txt)).await.is_err() {
                                            break;
                                        }
                                    }
                                    Ok(OutboundWsWire::Binary(bin)) => {
                                        if ws_write.send(Message::Binary(bin)).await.is_err() {
                                            break;
                                        }
                                    }
                                    Err(_) => break,
                                }
                            }
                            None => break,
                        }
                    }
                }
            }
            let _ = ws_write.close().await;
        });

        let ping_tx = ctrl_tx.clone();
        let ping_handle = tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_millis(2500));
            interval.tick().await;
            loop {
                interval.tick().await;
                if ping_tx
                    .send(WsMessage::Ping {
                        ts: now_epoch_ms(),
                    })
                    .is_err()
                {
                    break;
                }
            }
        });

        let mut active_challenge_id: Option<String> = None;
        let idle_timeout = if transport == "usb" {
            Duration::from_secs(4)
        } else {
            Duration::from_secs(9)
        };
        let mut idle_tick = tokio::time::interval(Duration::from_secs(1));
        idle_tick.tick().await;
        let mut last_rx = std::time::Instant::now();

        loop {
            let frame = tokio::select! {
                _ = disconnect_notify.notified() => break,
                _ = idle_tick.tick() => {
                    if last_rx.elapsed() >= idle_timeout {
                        break;
                    }
                    continue;
                }
                maybe = ws_read.next() => match maybe {
                    Some(f) => f,
                    None => break,
                }
            };
            if let Ok(ref ok_f) = frame {
                if !matches!(ok_f, Message::Close(_)) {
                    last_rx = std::time::Instant::now();
                }
            }
            let is_trusted = {
                let mut sessions = self.sessions.lock().await;
                if let Some(s) = sessions.get_mut(&conn_id) {
                    s.last_rx_at = last_rx;
                    s.trusted
                } else {
                    false
                }
            };
            let e2ee_active = e2ee_slot
                .lock()
                .map(|g| g.is_some())
                .unwrap_or(false);

            let msg = match frame {
                Ok(Message::Text(txt)) => match serde_json::from_str::<WsMessage>(&txt) {
                    Ok(m) => {
                        if e2ee_active && !is_pretrust_ws_message(&m) {
                            continue;
                        }
                        m
                    }
                    Err(_) => continue,
                },
                Ok(Message::Binary(bin)) => {
                    if !is_trusted {
                        continue;
                    }
                    if is_sken_frame(&bin) {
                        let dec = {
                            let mut guard = e2ee_slot.lock().unwrap_or_else(|e| e.into_inner());
                            guard.as_mut().and_then(|sess| sess.decrypt_frame(&bin).ok())
                        };
                        let Some((inner_type, pt)) = dec else {
                            continue;
                        };
                        match inner_type {
                            E2EE_INNER_JSON => {
                                if let Ok(m) = serde_json::from_slice::<WsMessage>(&pt) {
                                    m
                                } else {
                                    continue;
                                }
                            }
                            E2EE_INNER_FILE_CHUNK => {
                                self.handle_binary_chunk(conn_id, &pt).await;
                                continue;
                            }
                            E2EE_INNER_SKSC => {
                                self.handle_screen_frame(&pt);
                                continue;
                            }
                            E2EE_INNER_SKAU => {
                                // Desktop is audio source in Phase 1
                                continue;
                            }
                            _ => continue,
                        }
                    } else if e2ee_active {
                        // Once E2EE is negotiated, unencrypted binary frames are rejected
                        continue;
                    } else if is_screen_frame(&bin) {
                        self.handle_screen_frame(&bin);
                        continue;
                    } else if bin.len() >= AUDIO_FRAME_HEADER_LEN && &bin[0..4] == AUDIO_FRAME_MAGIC {
                        continue;
                    } else {
                        self.handle_binary_chunk(conn_id, &bin).await;
                        continue;
                    }
                }
                Ok(Message::Ping(_)) => continue,
                Ok(Message::Close(_)) | Err(_) => break,
                _ => continue,
            };

            if !self
                .dispatch_inbound_message(
                    conn_id,
                    &peer_addr,
                    is_inbound,
                    transport,
                    outbound_pair_token.as_deref(),
                    is_trusted,
                    &ctrl_tx,
                    &mut active_challenge_id,
                    msg,
                )
                .await
            {
                break;
            }
        }

        ping_handle.abort();
        self.cleanup_session(conn_id, active_challenge_id).await;
        drop(ctrl_tx);
        drop(bin_tx);
        let _ = write_handle.await;
    }

    async fn cleanup_session(self: &Arc<Self>, conn_id: u64, active_challenge_id: Option<String>) {
        if let Ok(mut senders) = self.audio_senders.lock() {
            senders.remove(&conn_id);
        }
        let (had_pending, has_any_trusted) = {
            let mut sessions = self.sessions.lock().await;
            let removed = sessions.remove(&conn_id);
            let any_trusted = sessions.values().any(|s| s.trusted && !s.draining);
            (
                removed.and_then(|s| s.active_challenge.map(|c| c.challenge_id)),
                any_trusted,
            )
        };

        self.cleanup_connection_transfers(conn_id).await;

        if !has_any_trusted
            && (self.audio_enabled.load(Ordering::Relaxed)
                || self.pc_share_active.load(Ordering::Relaxed))
        {
            // 3.0s media failover grace so USB unplug -> LAN/P2P reconnect keeps 2nd Display & Audio alive
            let grace_gen = self.media_grace_gen.fetch_add(1, Ordering::SeqCst) + 1;
            let eng_grace = Arc::clone(self);
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_secs(3)).await;
                if eng_grace.media_grace_gen.load(Ordering::SeqCst) != grace_gen {
                    return;
                }
                let still_trusted = {
                    let sessions = eng_grace.sessions.lock().await;
                    sessions.values().any(|s| s.trusted && !s.draining)
                };
                if !still_trusted {
                    if eng_grace.audio_enabled.load(Ordering::Relaxed) {
                        eng_grace.set_audio_enabled(false, false).await;
                    }
                    if eng_grace.pc_share_active.load(Ordering::Relaxed) {
                        eng_grace.stop_pc_screen_share("Bağlantı kesildi", false).await;
                    }
                }
            });
        }
        if let Some(ch_id) = had_pending.or(active_challenge_id) {
            self.send_ui(UiEvent::PairingFinished {
                challenge_id: ch_id,
                status: "closed".to_string(),
                reason: None,
            });
        }
        self.emit_peers().await;
    }

    async fn handle_bt_session(self: &Arc<Self>, mut bt_sess: crate::bt::BtIncomingSession) {
        let conn_id = self.next_conn_id.fetch_add(1, Ordering::Relaxed);
        let peer_addr = bt_sess.peer_mac.clone();
        let (ctrl_tx, mut ctrl_rx) = mpsc::unbounded_channel::<WsMessage>();
        let (bin_tx, mut bin_rx) = mpsc::channel::<OutboundBinItem>(8);
        let (screen_tx, mut screen_rx) = mpsc::channel::<Vec<u8>>(1);
        let (audio_tx, mut audio_rx) = mpsc::channel::<Vec<u8>>(4);
        let disconnect_notify = Arc::new(Notify::new());
        let local_e2ee_nonce = generate_e2ee_nonce();
        let e2ee_slot = Arc::clone(&bt_sess.e2ee_slot);
        let bt_tx = Arc::clone(&bt_sess.tx);

        {
            let mut sessions = self.sessions.lock().await;
            sessions.insert(
                conn_id,
                PeerSession {
                    ctrl_tx: ctrl_tx.clone(),
                    bin_tx: bin_tx.clone(),
                    screen_tx,
                    audio_tx,
                    device_id: None,
                    device_name: peer_addr.clone(),
                    platform: "android".to_string(),
                    addr: peer_addr.clone(),
                    transport: "bt".to_string(),
                    rtt_ms: None,
                    wifi_band: None,
                    link_speed_mbps: Some(2),
                    wifi_standard: Some("bt".to_string()),
                    trusted: false,
                    local_e2ee_nonce: local_e2ee_nonce.clone(),
                    remote_e2ee_nonce: None,
                    e2ee: Arc::clone(&e2ee_slot),
                    active_challenge: None,
                    disconnect_notify: Arc::clone(&disconnect_notify),
                    connected_at: std::time::Instant::now(),
                    last_rx_at: std::time::Instant::now(),
                    draining: false,
                },
            );
        }

        {
            let store = self.store.lock().await;
            let hello = WsMessage::Hello {
                device_id: store.device.device_id.clone(),
                device_name: store.device.device_name.clone(),
                platform: "windows".to_string(),
                proto: PROTO_VERSION.to_string(),
                pair_token: None,
                wifi_band: None,
                link_speed_mbps: Some(2),
                wifi_standard: Some("bt".to_string()),
                rtt_ms: None,
                e2ee: Some(E2EE_PROTO_ALG.to_string()),
                e2ee_nonce: Some(local_e2ee_nonce),
                transport: Some("bt".to_string()),
            };
            let _ = ctrl_tx.send(hello);
        }

        let bt_tx_ctrl = Arc::clone(&bt_tx);
        let bt_close_ctrl = Arc::clone(&bt_sess.close_signal);
        let ctrl_write_handle = tokio::spawn(async move {
            while let Some(msg) = ctrl_rx.recv().await {
                let require_e2ee = !is_pretrust_ws_message(&msg);
                let Ok(payload) = serde_json::to_vec(&msg) else {
                    break;
                };
                if bt_tx_ctrl
                    .push_ctrl(crate::bt::BtTxItem::Json {
                        payload,
                        require_e2ee,
                    })
                    .is_err()
                {
                    break;
                }
            }
            bt_close_ctrl.store(true, Ordering::SeqCst);
        });

        let bt_tx_bulk = Arc::clone(&bt_tx);
        let bt_close_bulk = Arc::clone(&bt_sess.close_signal);
        let bulk_write_handle = tokio::spawn(async move {
            loop {
                tokio::select! {
                    biased;
                    maybe_audio = audio_rx.recv() => {
                        if maybe_audio.is_none() { break; }
                        // Live audio is blocked on Bluetooth transport
                    }
                    maybe_screen = screen_rx.recv() => {
                        let Some(bytes) = maybe_screen else { break; };
                        // Drop stale preview frame if bulk lane is congested so control/file queues stay clean
                        let _ = bt_tx_bulk.try_push_bulk(crate::bt::BtTxItem::Binary {
                            inner_type: E2EE_INNER_SKSC,
                            payload: bytes,
                            require_e2ee: true,
                        });
                    }
                    maybe_bin = bin_rx.recv() => {
                        let Some(item) = maybe_bin else { break; };
                        let bt_item = match item {
                            OutboundBinItem::FileChunk(bytes) => crate::bt::BtTxItem::Binary {
                                inner_type: E2EE_INNER_FILE_CHUNK,
                                payload: bytes,
                                require_e2ee: true,
                            },
                            OutboundBinItem::OrderedCtrl(msg) => {
                                let require_e2ee = !is_pretrust_ws_message(&msg);
                                let Ok(payload) = serde_json::to_vec(&msg) else {
                                    break;
                                };
                                crate::bt::BtTxItem::Json {
                                    payload,
                                    require_e2ee,
                                }
                            }
                        };
                        if bt_tx_bulk.push_bulk(bt_item).await.is_err() {
                            break;
                        }
                    }
                }
            }
            bt_close_bulk.store(true, Ordering::SeqCst);
        });

        let ping_tx = ctrl_tx.clone();
        let ping_handle = tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_millis(2500));
            interval.tick().await;
            loop {
                interval.tick().await;
                if ping_tx
                    .send(WsMessage::Ping { ts: now_epoch_ms() })
                    .is_err()
                {
                    break;
                }
            }
        });

        let mut active_challenge_id: Option<String> = None;
        let mut last_rx = std::time::Instant::now();
        let mut idle_tick = tokio::time::interval(Duration::from_secs(1));
        idle_tick.tick().await;
        loop {
            let raw = tokio::select! {
                _ = disconnect_notify.notified() => break,
                _ = idle_tick.tick() => {
                    if last_rx.elapsed() >= Duration::from_secs(12) {
                        break;
                    }
                    continue;
                }
                maybe = bt_sess.rx.recv() => match maybe {
                    Some(b) => b,
                    None => break,
                }
            };
            last_rx = std::time::Instant::now();
            let is_trusted = {
                let mut sessions = self.sessions.lock().await;
                if let Some(s) = sessions.get_mut(&conn_id) {
                    s.last_rx_at = last_rx;
                    s.trusted
                } else {
                    false
                }
            };

            let msg = if is_sken_frame(&raw) {
                if !is_trusted {
                    continue;
                }
                let dec = {
                    let mut guard = e2ee_slot.lock().unwrap_or_else(|e| e.into_inner());
                    guard.as_mut().and_then(|sess| sess.decrypt_frame(&raw).ok())
                };
                let Some((inner_type, pt)) = dec else {
                    continue;
                };
                match inner_type {
                    E2EE_INNER_JSON => {
                        if let Ok(m) = serde_json::from_slice::<WsMessage>(&pt) {
                            m
                        } else {
                            continue;
                        }
                    }
                    E2EE_INNER_FILE_CHUNK => {
                        self.handle_binary_chunk(conn_id, &pt).await;
                        continue;
                    }
                    E2EE_INNER_SKSC => {
                        self.handle_screen_frame(&pt);
                        continue;
                    }
                    _ => continue,
                }
            } else if let Ok(m) = serde_json::from_slice::<WsMessage>(&raw) {
                if !is_pretrust_ws_message(&m) {
                    continue;
                }
                m
            } else {
                continue;
            };

            if !self
                .dispatch_inbound_message(
                    conn_id,
                    &peer_addr,
                    true,
                    "bt",
                    None,
                    is_trusted,
                    &ctrl_tx,
                    &mut active_challenge_id,
                    msg,
                )
                .await
            {
                break;
            }
        }

        bt_sess.close_signal.store(true, Ordering::SeqCst);
        bt_tx.close();
        ping_handle.abort();
        self.cleanup_session(conn_id, active_challenge_id).await;
        drop(ctrl_tx);
        drop(bin_tx);
        ctrl_write_handle.abort();
        bulk_write_handle.abort();
        let _ = ctrl_write_handle.await;
        let _ = bulk_write_handle.await;
    }

    async fn handle_skp2_session(
        self: &Arc<Self>,
        udp: UdpSocket,
        mut peer_udp_addr: SocketAddr,
        pair_token: String,
        initial_pkt: Option<Skp2Packet>,
    ) {
        let conn_id = self.next_conn_id.fetch_add(1, Ordering::Relaxed);
        let peer_addr_str = peer_udp_addr.to_string();
        let (ctrl_tx, mut ctrl_rx) = mpsc::unbounded_channel::<WsMessage>();
        let (bin_tx, mut bin_rx) = mpsc::channel::<OutboundBinItem>(8);
        let (screen_tx, mut screen_rx) = mpsc::channel::<Vec<u8>>(1);
        let (audio_tx, mut audio_rx) = mpsc::channel::<Vec<u8>>(4);
        let disconnect_notify = Arc::new(Notify::new());
        let local_e2ee_nonce = generate_e2ee_nonce();
        let e2ee_slot: Arc<StdMutex<Option<E2eeSession>>> = Arc::new(StdMutex::new(None));

        {
            let mut sessions = self.sessions.lock().await;
            sessions.insert(
                conn_id,
                PeerSession {
                    ctrl_tx: ctrl_tx.clone(),
                    bin_tx: bin_tx.clone(),
                    screen_tx,
                    audio_tx,
                    device_id: None,
                    device_name: peer_addr_str.clone(),
                    platform: "unknown".to_string(),
                    addr: peer_addr_str.clone(),
                    transport: "p2p".to_string(),
                    rtt_ms: None,
                    wifi_band: None,
                    link_speed_mbps: None,
                    wifi_standard: None,
                    trusted: false,
                    local_e2ee_nonce: local_e2ee_nonce.clone(),
                    remote_e2ee_nonce: None,
                    e2ee: Arc::clone(&e2ee_slot),
                    active_challenge: None,
                    disconnect_notify: Arc::clone(&disconnect_notify),
                    connected_at: std::time::Instant::now(),
                    last_rx_at: std::time::Instant::now(),
                    draining: false,
                },
            );
        }

        {
            let store = self.store.lock().await;
            let hello = WsMessage::Hello {
                device_id: store.device.device_id.clone(),
                device_name: store.device.device_name.clone(),
                platform: "windows".to_string(),
                proto: PROTO_VERSION.to_string(),
                pair_token: Some(pair_token.clone()),
                wifi_band: None,
                link_speed_mbps: None,
                wifi_standard: None,
                rtt_ms: None,
                e2ee: Some(E2EE_PROTO_ALG.to_string()),
                e2ee_nonce: Some(local_e2ee_nonce),
                transport: Some("p2p".to_string()),
            };
            let _ = ctrl_tx.send(hello);
        }

        struct InflightReliable {
            wire_bytes: Vec<u8>,
            last_sent_at: std::time::Instant,
            retries: u32,
        }

        let mut next_seq: u32 = 1;
        let mut next_frame_id: u32 = 1;
        let mut last_rx_ack: u32 = 0;
        let mut inflight: std::collections::BTreeMap<u32, InflightReliable> =
            std::collections::BTreeMap::new();
        let mut pending_bin_pkts: VecDeque<Skp2Packet> = VecDeque::new();
        let mut rel_reasm = ReliableReassembler::new();
        let mut media_reasm = MediaReassembler::new();
        let mut udp_buf = [0u8; 2048];
        let mut tick = tokio::time::interval(Duration::from_millis(120));
        let mut last_rx = std::time::Instant::now();
        let mut last_keepalive = std::time::Instant::now();
        let mut last_ping = std::time::Instant::now();
        let mut active_challenge_id: Option<String> = None;
        let mut pending_initial = initial_pkt;

        loop {
            while inflight.len() < 64 {
                let Some(pkt) = pending_bin_pkts.pop_front() else {
                    break;
                };
                let seq_id = match &pkt {
                    Skp2Packet::Reliable { seq, .. } => *seq,
                    _ => 0,
                };
                let wire = encode_skp2_packet(&pkt);
                let _ = udp.send_to(&wire, peer_udp_addr).await;
                inflight.insert(
                    seq_id,
                    InflightReliable {
                        wire_bytes: wire,
                        last_sent_at: std::time::Instant::now(),
                        retries: 0,
                    },
                );
            }
            let (pkt, src) = if let Some(pkt) = pending_initial.take() {
                (pkt, peer_udp_addr)
            } else {
                tokio::select! {
                    biased;
                    _ = disconnect_notify.notified() => break,
                    maybe_msg = ctrl_rx.recv() => {
                        let Some(msg) = maybe_msg else { break; };
                        let raw_bytes = match encode_outbound_ws_msg(&msg, &e2ee_slot, true) {
                            Ok(OutboundWsWire::Text(txt)) => txt.into_bytes(),
                            Ok(OutboundWsWire::Binary(bin)) => bin,
                            Err(_) => continue,
                        };
                        if let Ok(pkts) = fragment_reliable_message(&raw_bytes, &mut next_seq, last_rx_ack) {
                            let now_inst = std::time::Instant::now();
                            for pkt in pkts {
                                let seq_id = match &pkt {
                                    Skp2Packet::Reliable { seq, .. } => *seq,
                                    _ => 0,
                                };
                                let wire = encode_skp2_packet(&pkt);
                                let _ = udp.send_to(&wire, peer_udp_addr).await;
                                inflight.insert(seq_id, InflightReliable {
                                    wire_bytes: wire,
                                    last_sent_at: now_inst,
                                    retries: 0,
                                });
                            }
                        }
                        continue;
                    }
                    maybe_audio = audio_rx.recv() => {
                        let Some(bytes) = maybe_audio else { break; };
                        if let Ok(sken) = encode_outbound_binary(E2EE_INNER_SKAU, bytes, &e2ee_slot, true) {
                            let fid = next_frame_id;
                            next_frame_id = next_frame_id.wrapping_add(1).max(1);
                            if let Ok(pkts) = fragment_media_frame(fid, SKP2_MEDIA_KIND_SKAU, &sken) {
                                for pkt in pkts {
                                    let wire = encode_skp2_packet(&pkt);
                                    let _ = udp.send_to(&wire, peer_udp_addr).await;
                                }
                            }
                        }
                        continue;
                    }
                    maybe_screen = screen_rx.recv() => {
                        let Some(bytes) = maybe_screen else { break; };
                        if let Ok(sken) = encode_outbound_binary(E2EE_INNER_SKSC, bytes, &e2ee_slot, true) {
                            let fid = next_frame_id;
                            next_frame_id = next_frame_id.wrapping_add(1).max(1);
                            if let Ok(pkts) = fragment_media_frame(fid, SKP2_MEDIA_KIND_SKSC, &sken) {
                                for pkt in pkts {
                                    let wire = encode_skp2_packet(&pkt);
                                    let _ = udp.send_to(&wire, peer_udp_addr).await;
                                }
                            }
                        }
                        continue;
                    }
                    maybe_bin = bin_rx.recv(), if pending_bin_pkts.is_empty() && inflight.len() < 64 => {
                        let Some(item) = maybe_bin else { break; };
                        let wire_res = match item {
                            OutboundBinItem::FileChunk(bytes) => {
                                encode_outbound_binary(E2EE_INNER_FILE_CHUNK, bytes, &e2ee_slot, true)
                            }
                            OutboundBinItem::OrderedCtrl(msg) => {
                                encode_outbound_ws_msg(&msg, &e2ee_slot, true).map(|w| match w {
                                    OutboundWsWire::Text(txt) => txt.into_bytes(),
                                    OutboundWsWire::Binary(bin) => bin,
                                })
                            }
                        };
                        if let Ok(sken) = wire_res {
                            if let Ok(pkts) = fragment_reliable_message(&sken, &mut next_seq, last_rx_ack) {
                                pending_bin_pkts.extend(pkts);
                            }
                        }
                        continue;
                    }
                    recv_res = udp.recv_from(&mut udp_buf) => {
                        let Ok((len, src)) = recv_res else { break; };
                        if src.ip() != peer_udp_addr.ip() {
                            continue;
                        }
                        let Ok(pkt) = decode_skp2_packet(&udp_buf[..len]) else {
                            continue;
                        };
                        (pkt, src)
                    }
                    _ = tick.tick() => {
                        if last_rx.elapsed() >= Duration::from_secs(15) {
                            break;
                        }
                        let now_inst = std::time::Instant::now();
                        let mut dead = false;
                        for entry in inflight.values_mut() {
                            if now_inst.duration_since(entry.last_sent_at) >= Duration::from_millis(200) {
                                if entry.retries >= 50 {
                                    dead = true;
                                    break;
                                }
                                entry.retries += 1;
                                entry.last_sent_at = now_inst;
                                let _ = udp.send_to(&entry.wire_bytes, peer_udp_addr).await;
                            }
                        }
                        if dead {
                            break;
                        }
                        if last_keepalive.elapsed() >= Duration::from_secs(5) {
                            last_keepalive = now_inst;
                            let ka = encode_skp2_packet(&Skp2Packet::Keepalive {
                                ts_ms: now_epoch_ms().max(0) as u64,
                            });
                            let _ = udp.send_to(&ka, peer_udp_addr).await;
                        }
                        if last_ping.elapsed() >= Duration::from_millis(2500) {
                            last_ping = now_inst;
                            let _ = ctrl_tx.send(WsMessage::Ping { ts: now_epoch_ms() });
                        }
                        continue;
                    }
                }
            };

            if src != peer_udp_addr {
                peer_udp_addr = src;
            }
            last_rx = std::time::Instant::now();
            let is_trusted = {
                let mut sessions = self.sessions.lock().await;
                if let Some(s) = sessions.get_mut(&conn_id) {
                    s.last_rx_at = last_rx;
                    s.trusted
                } else {
                    false
                }
            };

            match pkt {
                Skp2Packet::Punch { session_nonce } => {
                    let ack = encode_skp2_packet(&Skp2Packet::PunchAck { session_nonce });
                    let _ = udp.send_to(&ack, src).await;
                }
                Skp2Packet::PunchAck { .. } | Skp2Packet::Keepalive { .. } => {}
                Skp2Packet::Ack { ack_seq, .. } => {
                    if let Some(entry) = inflight.remove(&ack_seq) {
                        if let Some(rtt) =
                            compute_karn_rtt_ms(entry.retries, entry.last_sent_at.elapsed().as_millis())
                        {
                            let mut sessions = self.sessions.lock().await;
                            if let Some(s) = sessions.get_mut(&conn_id) {
                                s.rtt_ms = Some(rtt);
                            }
                        }
                    }
                }
                Skp2Packet::Reliable { seq, ack, frag_idx, frag_cnt, flags: _, payload } => {
                    if ack > 0 {
                        inflight.retain(|&s, _| s > ack);
                    }
                    rel_reasm.mark_seq_received(seq);
                    last_rx_ack = rel_reasm.highest_contiguous_seq();
                    let ack_pkt = encode_skp2_packet(&Skp2Packet::Ack {
                        ack_seq: seq,
                        echo_ts_ms: now_epoch_ms().max(0) as u64,
                    });
                    let _ = udp.send_to(&ack_pkt, peer_udp_addr).await;

                    let Some(full) = rel_reasm.push(seq, frag_idx, frag_cnt, payload) else {
                        continue;
                    };
                    if is_sken_frame(&full) {
                        if !is_trusted {
                            continue;
                        }
                        let dec = {
                            let mut guard = e2ee_slot.lock().unwrap_or_else(|e| e.into_inner());
                            guard.as_mut().and_then(|sess| sess.decrypt_frame(&full).ok())
                        };
                        let Some((inner_type, pt)) = dec else { continue; };
                        match inner_type {
                            E2EE_INNER_JSON => {
                                if let Ok(m) = serde_json::from_slice::<WsMessage>(&pt) {
                                    if !self.dispatch_inbound_message(
                                        conn_id,
                                        &peer_addr_str,
                                        false,
                                        "p2p",
                                        Some(&pair_token),
                                        is_trusted,
                                        &ctrl_tx,
                                        &mut active_challenge_id,
                                        m,
                                    ).await {
                                        break;
                                    }
                                }
                            }
                            E2EE_INNER_FILE_CHUNK => {
                                self.handle_binary_chunk(conn_id, &pt).await;
                            }
                            _ => {}
                        }
                    } else if let Ok(m) = serde_json::from_slice::<WsMessage>(&full) {
                        if is_pretrust_ws_message(&m)
                            && !self.dispatch_inbound_message(
                                conn_id,
                                &peer_addr_str,
                                false,
                                "p2p",
                                Some(&pair_token),
                                is_trusted,
                                &ctrl_tx,
                                &mut active_challenge_id,
                                m,
                            ).await
                        {
                            break;
                        }
                    }
                }
                Skp2Packet::MediaFrag { frame_id, frag_idx, frag_cnt, kind, payload } => {
                    let (completed, video_lost) =
                        media_reasm.push(frame_id, frag_idx, frag_cnt, kind, payload);
                    if video_lost && is_trusted {
                        self.request_remote_keyframe().await;
                    }
                    if let Some((mkind, sken_bytes)) = completed {
                        if !is_trusted || !is_sken_frame(&sken_bytes) {
                            continue;
                        }
                        let dec = {
                            let mut guard = e2ee_slot.lock().unwrap_or_else(|e| e.into_inner());
                            guard.as_mut().and_then(|sess| sess.decrypt_frame(&sken_bytes).ok())
                        };
                        if let Some((inner_type, pt)) = dec {
                            if mkind == SKP2_MEDIA_KIND_SKSC && inner_type == E2EE_INNER_SKSC {
                                self.handle_screen_frame(&pt);
                            }
                        }
                    }
                }
            }
        }

        self.cleanup_session(conn_id, active_challenge_id).await;
    }

    #[allow(clippy::too_many_arguments)]
    async fn dispatch_inbound_message(
        self: &Arc<Self>,
        conn_id: u64,
        peer_addr: &str,
        is_inbound: bool,
        transport: &str,
        outbound_pair_token: Option<&str>,
        is_trusted: bool,
        ctrl_tx: &mpsc::UnboundedSender<WsMessage>,
        active_challenge_id: &mut Option<String>,
        msg: WsMessage,
    ) -> bool {
        if !is_trusted && !is_pretrust_ws_message(&msg) {
            return true;
        }
        match msg {
            WsMessage::Hello {
                device_id,
                device_name,
                platform,
                proto,
                pair_token,
                wifi_band,
                link_speed_mbps,
                wifi_standard,
                rtt_ms,
                e2ee,
                e2ee_nonce,
                transport: _,
            } => {
                let raw_ip = peer_addr
                    .split(':')
                    .next()
                    .unwrap_or(peer_addr);
                let verify_ip = if transport == "bt" || raw_ip == "127.0.0.1" {
                    ""
                } else {
                    raw_ip
                };
                let challenge_peer_ip = if transport == "bt" {
                    "Bluetooth".to_string()
                } else {
                    raw_ip.to_string()
                };
                let (self_id, self_name, known_map, clip_known, matched, stored_token) = {
                    let mut store = self.store.lock().await;
                    if proto != PROTO_VERSION || device_id == store.device.device_id {
                        return false;
                    }
                    let matched = store.verify_paired_token(
                        &device_id,
                        pair_token.as_deref(),
                        &device_name,
                        &platform,
                        verify_ip,
                    );
                    if matched && transport == "bt" {
                        let _ = store.update_paired_bt_addr(&device_id, peer_addr);
                    }
                    let tok = store
                        .paired_devices
                        .get(&device_id)
                        .map(|d| d.pair_token.clone())
                        .or_else(|| outbound_pair_token.map(|s| s.to_string()));
                    (
                        store.device.device_id.clone(),
                        store.device.device_name.clone(),
                        store.build_known_map(),
                        store.clipboard_known_ids(),
                        matched,
                        tok,
                    )
                };

                let parsed_remote_nonce = if e2ee.as_deref() == Some(E2EE_PROTO_ALG) {
                    e2ee_nonce.filter(|rn| is_valid_e2ee_nonce(rn))
                } else {
                    None
                };

                if matched {
                    let mut derived_e2ee: Option<E2eeSession> = None;
                    if let (Some(ref tok), Some(ref rn)) = (&stored_token, &parsed_remote_nonce) {
                        if let Ok(sess) = {
                            let sessions = self.sessions.lock().await;
                            sessions
                                .get(&conn_id)
                                .ok_or(())
                                .and_then(|s| E2eeSession::derive(tok, &s.local_e2ee_nonce, rn).map_err(|_| ()))
                        } {
                            derived_e2ee = Some(sess);
                        }
                    }
                    if (transport == "bt" || transport == "p2p") && derived_e2ee.is_none() {
                        return false;
                    }

                    let incoming_rank = transport_rank(transport);
                    let candidate_old_ids: Vec<u64> = {
                        let sessions = self.sessions.lock().await;
                        let reject_incoming = sessions.iter().any(|(&cid, s)| {
                            cid != conn_id
                                && s.device_id.as_deref() == Some(&device_id)
                                && s.trusted
                                && !s.draining
                                && s.last_rx_at.elapsed() < Duration::from_secs(5)
                                && (transport_rank(&s.transport) > incoming_rank
                                    || (transport_rank(&s.transport) == incoming_rank
                                        && s.connected_at.elapsed() < Duration::from_millis(1500)))
                        });
                        if reject_incoming {
                            return false;
                        }
                        sessions
                            .iter()
                            .filter(|(&cid, s)| {
                                cid != conn_id
                                    && !s.draining
                                    && s.device_id.as_deref() == Some(&device_id)
                            })
                            .map(|(&cid, _)| cid)
                            .collect()
                    };
                    let mut active_transfer_conns = std::collections::HashSet::new();
                    for &old_id in &candidate_old_ids {
                        if self.has_active_transfers_for_conn(old_id).await {
                            active_transfer_conns.insert(old_id);
                        }
                    }
                    let mut audio_tx_reg: Option<mpsc::Sender<Vec<u8>>> = None;
                    let (evicted_ids, evicted_notifies) = {
                        let mut sessions = self.sessions.lock().await;
                        let mut notifies = Vec::with_capacity(candidate_old_ids.len());
                        for &old in &candidate_old_ids {
                            if active_transfer_conns.contains(&old) {
                                if let Some(old_s) = sessions.get_mut(&old) {
                                    old_s.draining = true;
                                    old_s.active_challenge = None;
                                }
                            } else if let Some(removed) = sessions.remove(&old) {
                                notifies.push(removed.disconnect_notify);
                            }
                        }
                        if let Some(s) = sessions.get_mut(&conn_id) {
                            s.device_id = Some(device_id.clone());
                            s.device_name = device_name.clone();
                            s.platform = platform.clone();
                            if s.transport != "usb" && s.transport != "bt" {
                                if wifi_band.is_some() {
                                    s.wifi_band = wifi_band;
                                }
                                if link_speed_mbps.is_some() {
                                    s.link_speed_mbps = link_speed_mbps;
                                }
                                if wifi_standard.is_some() {
                                    s.wifi_standard = wifi_standard;
                                }
                            }
                            if let Some(r) = rtt_ms {
                                s.rtt_ms = Some(r as i64);
                            }
                            if let Some(rn) = parsed_remote_nonce {
                                s.remote_e2ee_nonce = Some(rn);
                            }
                            if let Some(sess) = derived_e2ee {
                                if let Ok(mut g) = s.e2ee.lock() {
                                    *g = Some(sess);
                                }
                            }
                            s.trusted = true;
                            if s.transport != "bt" {
                                audio_tx_reg = Some(s.audio_tx.clone());
                            }
                        }
                        (candidate_old_ids, notifies)
                    };
                    if let Ok(mut senders) = self.audio_senders.lock() {
                        for old in evicted_ids {
                            senders.remove(&old);
                        }
                        if let Some(tx) = audio_tx_reg {
                            senders.insert(conn_id, tx);
                        }
                    }
                    for n in evicted_notifies {
                        n.notify_waiters();
                    }

                    let _ = ctrl_tx.send(WsMessage::PairStatus {
                        status: "trusted".to_string(),
                        device_id: self_id,
                        device_name: self_name,
                    });
                    let _ = ctrl_tx.send(WsMessage::SyncRequest { known: known_map });
                    let _ = ctrl_tx.send(WsMessage::ClipboardSyncRequest {
                        known_ids: clip_known,
                    });
                    self.resume_media_after_reconnect(transport, ctrl_tx).await;
                    self.emit_peers().await;
                } else {
                    {
                        let mut sessions = self.sessions.lock().await;
                        if let Some(s) = sessions.get_mut(&conn_id) {
                            s.device_id = Some(device_id.clone());
                            s.device_name = device_name.clone();
                            s.platform = platform.clone();
                            if s.transport != "usb" && s.transport != "bt" {
                                if wifi_band.is_some() {
                                    s.wifi_band = wifi_band;
                                }
                                if link_speed_mbps.is_some() {
                                    s.link_speed_mbps = link_speed_mbps;
                                }
                                if wifi_standard.is_some() {
                                    s.wifi_standard = wifi_standard;
                                }
                            }
                            if let Some(r) = rtt_ms {
                                s.rtt_ms = Some(r as i64);
                            }
                            if let Some(rn) = parsed_remote_nonce {
                                s.remote_e2ee_nonce = Some(rn);
                            }
                            s.trusted = false;
                        }
                    }
                    if transport == "p2p" {
                        return false;
                    }
                    if is_inbound {
                        let challenge = generate_pairing_challenge(self.pairing_ttl_ms);
                        let ch_id = challenge.challenge_id.clone();
                        *active_challenge_id = Some(ch_id.clone());

                        {
                            let mut sessions = self.sessions.lock().await;
                            if let Some(s) = sessions.get_mut(&conn_id) {
                                s.active_challenge = Some(ActivePairingChallenge {
                                    challenge_id: ch_id.clone(),
                                    device_id: device_id.clone(),
                                    device_name: device_name.clone(),
                                    platform: platform.clone(),
                                    correct_number: challenge.correct_number,
                                    expires_at: challenge.expires_at,
                                });
                            }
                        }

                        if self.log_pairing_for_test {
                            let test_line = serde_json::json!({
                                "challenge_id": ch_id,
                                "device_id": device_id,
                                "correct_number": challenge.correct_number,
                                "options": challenge.options,
                                "expires_at": challenge.expires_at,
                            });
                            println!("SENKRON_PAIR_TEST {test_line}");
                            let _ = std::io::stdout().flush();
                        }

                        let _ = ctrl_tx.send(WsMessage::PairChallenge {
                            challenge_id: ch_id.clone(),
                            device_id: self_id,
                            device_name: self_name,
                            platform: "windows".to_string(),
                            options: challenge.options,
                            expires_at: challenge.expires_at,
                            ttl_ms: challenge.ttl_ms,
                        });

                        self.send_ui(UiEvent::PairingChallenge {
                            challenge_id: ch_id.clone(),
                            device_id,
                            device_name,
                            platform,
                            peer_ip: challenge_peer_ip,
                            correct_number: challenge.correct_number,
                            expires_at: challenge.expires_at,
                            ttl_ms: challenge.ttl_ms,
                        });

                        // Enforce server-side pairing timeout
                        let eng_exp = Arc::clone(self);
                        let ttl_u64 = challenge.ttl_ms.max(1) as u64;
                        let exp_tx = ctrl_tx.clone();
                        tokio::spawn(async move {
                            tokio::time::sleep(Duration::from_millis(ttl_u64)).await;
                            let mut still_pending = false;
                            {
                                let mut sessions = eng_exp.sessions.lock().await;
                                if let Some(s) = sessions.get_mut(&conn_id) {
                                    if s.active_challenge
                                        .as_ref()
                                        .is_some_and(|c| c.challenge_id == ch_id)
                                    {
                                        s.active_challenge = None;
                                        still_pending = true;
                                    }
                                }
                            }
                            if still_pending {
                                let reason = "3 dakikalık onay süresi doldu".to_string();
                                let _ = exp_tx.send(WsMessage::PairResult {
                                    challenge_id: ch_id.clone(),
                                    status: "expired".to_string(),
                                    pair_token: None,
                                    device_id: None,
                                    device_name: None,
                                    reason: Some(reason.clone()),
                                });
                                eng_exp.send_ui(UiEvent::PairingFinished {
                                    challenge_id: ch_id,
                                    status: "expired".to_string(),
                                    reason: Some(reason),
                                });
                            }
                        });
                    }
                }
            }
                WsMessage::PairStatus {
                    status, device_id, ..
                } => {
                    if can_accept_remote_trust_msg(is_inbound, is_trusted, &status, "trusted") {
                        self.finalize_outbound_trust(
                            conn_id,
                            ctrl_tx,
                            outbound_pair_token,
                            Some(device_id.as_str()),
                        )
                        .await;
                    }
                }
                WsMessage::PairResult {
                    status,
                    pair_token,
                    device_id,
                    ..
                } => {
                    if can_accept_remote_trust_msg(is_inbound, is_trusted, &status, "approved") {
                        let tok = pair_token.as_deref().or(outbound_pair_token);
                        self.finalize_outbound_trust(conn_id, ctrl_tx, tok, device_id.as_deref())
                            .await;
                    }
                }
                WsMessage::PairChallenge { .. } => {}
                WsMessage::PairResponse {
                    challenge_id,
                    action,
                    number,
                } => {
                    let pending = {
                        let mut sessions = self.sessions.lock().await;
                        if let Some(s) = sessions.get_mut(&conn_id) {
                            if s.active_challenge
                                .as_ref()
                                .is_some_and(|c| c.challenge_id == challenge_id)
                            {
                                s.active_challenge.take()
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    };

                    let Some(ch) = pending else {
                        return true;
                    };

                    let now = now_epoch_ms();
                    if now > ch.expires_at {
                        let reason = "3 dakikalık onay süresi doldu".to_string();
                        let _ = ctrl_tx.send(WsMessage::PairResult {
                            challenge_id: ch.challenge_id.clone(),
                            status: "expired".to_string(),
                            pair_token: None,
                            device_id: None,
                            device_name: None,
                            reason: Some(reason.clone()),
                        });
                        self.send_ui(UiEvent::PairingFinished {
                            challenge_id: ch.challenge_id,
                            status: "expired".to_string(),
                            reason: Some(reason),
                        });
                    } else if action == "cancel" {
                        let reason = "Eşleşme iptal edildi".to_string();
                        let _ = ctrl_tx.send(WsMessage::PairResult {
                            challenge_id: ch.challenge_id.clone(),
                            status: "cancelled".to_string(),
                            pair_token: None,
                            device_id: None,
                            device_name: None,
                            reason: Some(reason.clone()),
                        });
                        self.send_ui(UiEvent::PairingFinished {
                            challenge_id: ch.challenge_id,
                            status: "cancelled".to_string(),
                            reason: Some(reason),
                        });
                    } else if action == "select" && number == Some(ch.correct_number) {
                        let token = generate_pair_token();
                        let raw_ip = peer_addr
                            .split(':')
                            .next()
                            .unwrap_or(peer_addr);
                        let e2ee_ok = {
                            let sessions = self.sessions.lock().await;
                            if let Some(s) = sessions.get(&conn_id) {
                                if let Some(ref rn) = s.remote_e2ee_nonce {
                                    E2eeSession::derive(&token, &s.local_e2ee_nonce, rn).ok()
                                } else {
                                    None
                                }
                            } else {
                                None
                            }
                        };
                        if transport == "bt" && e2ee_ok.is_none() {
                            let reason = "Bluetooth bağlantısı için şifreleme anahtarı eksik".to_string();
                            let _ = ctrl_tx.send(WsMessage::PairResult {
                                challenge_id: ch.challenge_id.clone(),
                                status: "rejected".to_string(),
                                pair_token: None,
                                device_id: None,
                                device_name: None,
                                reason: Some(reason.clone()),
                            });
                            self.send_ui(UiEvent::PairingFinished {
                                challenge_id: ch.challenge_id,
                                status: "rejected".to_string(),
                                reason: Some(reason),
                            });
                            return false;
                        }
                        let (self_id, self_name, known_map, clip_known) = {
                            let mut store = self.store.lock().await;
                            let saved_ip = if transport == "bt" || raw_ip == "127.0.0.1" {
                                store
                                    .paired_devices
                                    .get(&ch.device_id)
                                    .map(|d| d.last_ip.clone())
                                    .unwrap_or_default()
                            } else {
                                raw_ip.to_string()
                            };
                            let saved_bt = if transport == "bt" {
                                Some(peer_addr.to_string())
                            } else {
                                store
                                    .paired_devices
                                    .get(&ch.device_id)
                                    .and_then(|d| d.last_bt_addr.clone())
                            };
                            let _ = store.upsert_paired_device(PairedDevice {
                                device_id: ch.device_id.clone(),
                                device_name: ch.device_name,
                                platform: ch.platform,
                                pair_token: token.clone(),
                                last_ip: saved_ip,
                                paired_at: now,
                                last_bt_addr: saved_bt,
                            });
                            (
                                store.device.device_id.clone(),
                                store.device.device_name.clone(),
                                store.build_known_map(),
                                store.clipboard_known_ids(),
                            )
                        };
                        self.evict_or_drain_peer_sessions(conn_id, &ch.device_id).await;
                        let _ = ctrl_tx.send(WsMessage::PairResult {
                            challenge_id: ch.challenge_id.clone(),
                            status: "approved".to_string(),
                            pair_token: Some(token.clone()),
                            device_id: Some(self_id),
                            device_name: Some(self_name),
                            reason: None,
                        });
                        let mut audio_tx_reg = None;
                        {
                            let mut sessions = self.sessions.lock().await;
                            if let Some(s) = sessions.get_mut(&conn_id) {
                                s.trusted = true;
                                if let Some(sess) = e2ee_ok {
                                    if let Ok(mut g) = s.e2ee.lock() {
                                        *g = Some(sess);
                                    }
                                }
                                if s.transport != "bt" {
                                    audio_tx_reg = Some(s.audio_tx.clone());
                                }
                            }
                        }
                        if let Some(tx) = audio_tx_reg {
                            if let Ok(mut senders) = self.audio_senders.lock() {
                                senders.insert(conn_id, tx);
                            }
                        }
                        self.refresh_nostr_rooms().await;
                        let _ = ctrl_tx.send(WsMessage::SyncRequest { known: known_map });
                        let _ = ctrl_tx.send(WsMessage::ClipboardSyncRequest {
                            known_ids: clip_known,
                        });
                        self.send_ui(UiEvent::PairingFinished {
                            challenge_id: ch.challenge_id,
                            status: "approved".to_string(),
                            reason: None,
                        });
                        self.resume_media_after_reconnect(transport, ctrl_tx).await;
                        self.emit_peers().await;
                    } else {
                        let reason = "Yanlış sayı seçildi".to_string();
                        let _ = ctrl_tx.send(WsMessage::PairResult {
                            challenge_id: ch.challenge_id.clone(),
                            status: "rejected".to_string(),
                            pair_token: None,
                            device_id: None,
                            device_name: None,
                            reason: Some(reason.clone()),
                        });
                        self.send_ui(UiEvent::PairingFinished {
                            challenge_id: ch.challenge_id,
                            status: "rejected".to_string(),
                            reason: Some(reason),
                        });
                    }
                }
                WsMessage::SyncRequest { known } => {
                    if !is_trusted {
                        return true;
                    }
                    let diff = {
                        let store = self.store.lock().await;
                        store.diff_for_sync_request(&known)
                    };
                    let _ = ctrl_tx.send(WsMessage::SyncState { notes: diff });
                }
                WsMessage::SyncState { notes } => {
                    if !is_trusted {
                        return true;
                    }
                    let accepted = {
                        let mut store = self.store.lock().await;
                        store.apply_sync_state(notes).unwrap_or_default()
                    };
                    if !accepted.is_empty() {
                        for n in accepted {
                            if n.deleted {
                                self.broadcast_to_trusted_peers(
                                    WsMessage::NoteDelete {
                                        id: n.id,
                                        lamport: n.lamport,
                                        updated_at: n.updated_at,
                                        updated_by: n.updated_by,
                                    },
                                    Some(conn_id),
                                )
                                .await;
                            } else {
                                self.broadcast_to_trusted_peers(
                                    WsMessage::NoteUpsert { note: n },
                                    Some(conn_id),
                                )
                                .await;
                            }
                        }
                        self.emit_notes("remote").await;
                    }
                }
                WsMessage::NoteUpsert { note } => {
                    if !is_trusted {
                        return true;
                    }
                    let accepted = {
                        let mut store = self.store.lock().await;
                        store.apply_remote_note(note).ok().flatten()
                    };
                    if let Some(n) = accepted {
                        self.broadcast_to_trusted_peers(
                            WsMessage::NoteUpsert { note: n },
                            Some(conn_id),
                        )
                        .await;
                        self.emit_notes("remote").await;
                    }
                }
                WsMessage::NoteDelete {
                    id,
                    lamport,
                    updated_at,
                    updated_by,
                } => {
                    if !is_trusted {
                        return true;
                    }
                    let accepted = {
                        let mut store = self.store.lock().await;
                        store
                            .apply_remote_delete(id, lamport, updated_at, updated_by)
                            .ok()
                            .flatten()
                    };
                    if let Some(t) = accepted {
                        self.broadcast_to_trusted_peers(
                            WsMessage::NoteDelete {
                                id: t.id,
                                lamport: t.lamport,
                                updated_at: t.updated_at,
                                updated_by: t.updated_by,
                            },
                            Some(conn_id),
                        )
                        .await;
                        self.emit_notes("remote").await;
                    }
                }
                WsMessage::ClipboardPush { item } => {
                    if !is_trusted {
                        return true;
                    }
                    let item = item.normalize();
                    let (changed, apply_os) = {
                        let mut store = self.store.lock().await;
                        let prev = store
                            .clipboard_items
                            .iter()
                            .find(|x| x.id == item.id)
                            .cloned();
                        let changed = store.upsert_clipboard_item(item.clone()).unwrap_or(false);
                        let pin_only = prev.is_some_and(|p| {
                            p.content == item.content
                                && p.kind == item.kind
                                && p.pinned != item.pinned
                        });
                        (changed, !pin_only)
                    };
                    if changed {
                        self.broadcast_to_trusted_peers(
                            WsMessage::ClipboardPush { item: item.clone() },
                            Some(conn_id),
                        )
                        .await;
                        self.emit_clipboard(if apply_os { Some(item) } else { None })
                            .await;
                    }
                }
                WsMessage::ClipboardSyncRequest { known_ids } => {
                    if !is_trusted {
                        return true;
                    }
                    let items = {
                        let store = self.store.lock().await;
                        store.diff_clipboard_for_request(&known_ids)
                    };
                    let _ = ctrl_tx.send(WsMessage::ClipboardHistory { items });
                }
                WsMessage::ClipboardHistory { items } => {
                    if !is_trusted {
                        return true;
                    }
                    let (merged_count, newest_remote) = {
                        let mut store = self.store.lock().await;
                        let merged = store.merge_clipboard_history(items).unwrap_or_default();
                        let local_id = store.device.device_id.clone();
                        let newest = merged
                            .iter()
                            .filter(|x| x.source_device_id != local_id)
                            .max_by_key(|x| x.created_at)
                            .map(|x| store.hydrate_clipboard_item_for_wire(x));
                        (merged.len(), newest)
                    };
                    if merged_count > 0 {
                        self.emit_clipboard(newest_remote).await;
                    }
                }
                WsMessage::ClipboardDelete { id } => {
                    if !is_trusted {
                        return true;
                    }
                    let removed = {
                        let mut store = self.store.lock().await;
                        store.delete_clipboard_item(&id).unwrap_or(false)
                    };
                    if removed {
                        self.broadcast_to_trusted_peers(
                            WsMessage::ClipboardDelete { id },
                            Some(conn_id),
                        )
                        .await;
                        self.emit_clipboard(None).await;
                    }
                }
                WsMessage::FileOffer {
                    transfer_id,
                    file_name,
                    file_size,
                    mime_type,
                    sha256,
                    sender_device_id,
                    sender_device_name,
                    created_at,
                } => {
                    if !is_trusted {
                        return true;
                    }
                    let Ok(_uuid) = Uuid::parse_str(&transfer_id) else {
                        let _ = ctrl_tx.send(WsMessage::FileReject {
                            transfer_id,
                            reason: "Geçersiz transfer_id".to_string(),
                        });
                        return true;
                    };
                    let clean_name = sanitize_file_name(&file_name);
                    let downloads_dir = {
                        let mut store = self.store.lock().await;
                        let _ = store.upsert_transfer(TransferRecord {
                            transfer_id: transfer_id.clone(),
                            file_name: clean_name.clone(),
                            file_size,
                            mime_type: mime_type.clone(),
                            sha256: sha256.clone(),
                            direction: "receive".to_string(),
                            peer_device_id: sender_device_id,
                            peer_device_name: sender_device_name,
                            status: "pending_approval".to_string(),
                            saved_path: None,
                            reason: None,
                            created_at,
                            updated_at: now_epoch_ms(),
                        });
                        store.downloads_dir.clone()
                    };
                    {
                        let mut inbound = self.inbound_files.lock().await;
                        inbound.insert(
                            transfer_id.clone(),
                            InboundTransferState {
                                conn_id,
                                transfer_id: transfer_id.clone(),
                                file_name: clean_name,
                                file_size,
                                expected_sha256: sha256,
                                accepted: false,
                                bytes_received: 0,
                                part_path: downloads_dir.join(format!(".{transfer_id}.part")),
                                file_handle: None,
                                hasher: Sha256::new(),
                                started_at_ms: now_epoch_ms(),
                                ctrl_tx: ctrl_tx.clone(),
                            },
                        );
                    }
                    if self.auto_accept_files.load(Ordering::Relaxed) {
                        let _ = self.accept_incoming_file(&transfer_id).await;
                    } else {
                        self.emit_transfers().await;
                    }
                }
                WsMessage::FileAccept { transfer_id } => {
                    if !is_trusted {
                        return true;
                    }
                    self.start_sending_file_chunks(&transfer_id, conn_id).await;
                }
                WsMessage::FileReject {
                    transfer_id,
                    reason,
                } => {
                    if !is_trusted {
                        return true;
                    }
                    if let Some(out) = self.outbound_files.lock().await.remove(&transfer_id) {
                        out.cancel_flag.store(true, Ordering::Relaxed);
                    }
                    self.live_progress.lock().await.remove(&transfer_id);
                    let _ = self.store.lock().await.update_transfer_status(
                        &transfer_id,
                        "rejected",
                        None,
                        Some(if reason.is_empty() {
                            "Karşı cihaz reddetti".to_string()
                        } else {
                            reason
                        }),
                    );
                    self.emit_transfers().await;
                    self.close_draining_session_if_idle(conn_id).await;
                }
                WsMessage::FileComplete { transfer_id } => {
                    if !is_trusted {
                        return true;
                    }
                    self.finish_receiving_file(&transfer_id, conn_id).await;
                }
                WsMessage::FileAck {
                    transfer_id,
                    status,
                    saved_path,
                    reason,
                } => {
                    if !is_trusted {
                        return true;
                    }
                    self.outbound_files.lock().await.remove(&transfer_id);
                    self.live_progress.lock().await.remove(&transfer_id);
                    let _ = self.store.lock().await.update_transfer_status(
                        &transfer_id,
                        &status,
                        saved_path,
                        reason,
                    );
                    self.emit_transfers().await;
                    self.close_draining_session_if_idle(conn_id).await;
                }
                WsMessage::FileCancel { transfer_id } => {
                    if !is_trusted {
                        return true;
                    }
                    if let Some(out) = self.outbound_files.lock().await.remove(&transfer_id) {
                        out.cancel_flag.store(true, Ordering::Relaxed);
                    }
                    if let Some(mut inc) = self.inbound_files.lock().await.remove(&transfer_id) {
                        drop(inc.file_handle.take());
                        let _ = std::fs::remove_file(&inc.part_path);
                    }
                    self.live_progress.lock().await.remove(&transfer_id);
                    let _ = self.store.lock().await.update_transfer_status(
                        &transfer_id,
                        "cancelled",
                        None,
                        Some("Karşı cihaz iptal etti".to_string()),
                    );
                    self.emit_transfers().await;
                    self.close_draining_session_if_idle(conn_id).await;
                }
                WsMessage::ScreenStart {
                    direction,
                    fps,
                    max_width,
                    quality,
                    codec,
                    bitrate_kbps,
                    preset,
                    ..
                } => {
                    if !is_trusted {
                        return true;
                    }
                    if direction == "pc_to_phone" {
                        let kbps =
                            bitrate_kbps.unwrap_or_else(|| default_bitrate_for_width(max_width));
                        self.start_pc_screen_share(fps, max_width, quality, kbps, codec, preset)
                            .await;
                    } else if direction == "second_display" {
                        let active_src = self
                            .active_second_display_source
                            .lock()
                            .ok()
                            .and_then(|g| g.clone());
                        if let Some(src) = active_src {
                            let kbps = bitrate_kbps
                                .unwrap_or_else(|| default_bitrate_for_width(max_width));
                            self.start_second_display_share(
                                src, fps, max_width, quality, kbps, codec, preset,
                            )
                            .await;
                        }
                    }
                }
                WsMessage::ScreenKeyframe {} => {
                    if !is_trusted {
                        return true;
                    }
                    self.pc_keyframe_requested.store(true, Ordering::SeqCst);
                }
                WsMessage::ScreenStop { reason } => {
                    if !is_trusted {
                        return true;
                    }
                    if self.pc_share_active.load(Ordering::Relaxed) {
                        self.stop_pc_screen_share(&reason, false).await;
                    } else {
                        self.send_ui(UiEvent::ScreenStatus {
                            active: false,
                            direction: String::new(),
                            width: None,
                            height: None,
                            fps: None,
                            codec: None,
                            bitrate_kbps: None,
                            wifi_band: None,
                            link_speed_mbps: None,
                            wifi_standard: None,
                            rtt_ms: None,
                            message: Some(if reason.is_empty() {
                                "Ekran yayını durduruldu".to_string()
                            } else {
                                reason
                            }),
                        });
                    }
                }
                WsMessage::ScreenStatus {
                    active,
                    direction,
                    width,
                    height,
                    fps,
                    codec,
                    bitrate_kbps,
                    wifi_band,
                    link_speed_mbps,
                    wifi_standard,
                    rtt_ms,
                    message,
                    ..
                } => {
                    if !is_trusted {
                        return true;
                    }
                    self.send_ui(UiEvent::ScreenStatus {
                        active,
                        direction,
                        width,
                        height,
                        fps,
                        codec,
                        bitrate_kbps,
                        wifi_band,
                        link_speed_mbps,
                        wifi_standard,
                        rtt_ms,
                        message,
                    });
                }
                WsMessage::RemoteInput {
                    target,
                    action,
                    x,
                    y,
                    x2,
                    y2,
                    duration_ms,
                    delta_y,
                    text,
                } => {
                    if !is_trusted {
                        return true;
                    }
                    if target == "pc" {
                        if action == "screen_dim_toggle" {
                            let dimmed = self.toggle_pc_screen_dim().await;
                            let dir = self
                                .active_share_direction
                                .lock()
                                .map(|g| g.clone())
                                .unwrap_or_else(|_| "pc_to_phone".to_string());
                            let _ = ctrl_tx.send(WsMessage::ScreenStatus {
                                active: self.pc_share_active.load(Ordering::Relaxed),
                                direction: dir,
                                width: None,
                                height: None,
                                fps: None,
                                codec: None,
                                bitrate_kbps: None,
                                wifi_band: None,
                                link_speed_mbps: None,
                                wifi_standard: None,
                                rtt_ms: None,
                                message: Some(if dimmed {
                                    "PC ekranı %5 karartıldı".to_string()
                                } else {
                                    "PC ekran parlaklığı normale döndü".to_string()
                                }),
                                source_mode: None,
                                monitor_name: None,
                                keep_screen_on: None,
                                force_landscape: None,
                            });
                            return true;
                        }
                        let ev = RemoteInputEvent {
                            target,
                            action,
                            x,
                            y,
                            x2,
                            y2,
                            duration_ms,
                            delta_y,
                            text,
                        };
                        let target_rect = self
                            .active_input_target_rect
                            .lock()
                            .ok()
                            .and_then(|g| *g);
                        let target_hwnd = self
                            .active_input_target_hwnd
                            .lock()
                            .ok()
                            .and_then(|g| *g);
                        let focus_and_return =
                            self.window_focus_and_return.load(Ordering::Relaxed);
                        tokio::task::spawn_blocking(move || {
                            crate::screen::apply_remote_input_for_window_with_mode(
                                &ev,
                                target_rect,
                                target_hwnd,
                                focus_and_return,
                            );
                        });
                    }
                }
                WsMessage::Ping { ts } => {
                    let _ = ctrl_tx.send(WsMessage::Pong { ts });
                }
                WsMessage::Pong { ts } => {
                    let rtt = (now_epoch_ms() - ts).max(0);
                    {
                        let mut sessions = self.sessions.lock().await;
                        if let Some(s) = sessions.get_mut(&conn_id) {
                            s.rtt_ms = Some(rtt);
                        }
                    }
                    self.emit_peers().await;
                }
                WsMessage::LinkPing { ts_ms } => {
                    if !is_trusted {
                        return true;
                    }
                    let _ = ctrl_tx.send(WsMessage::LinkPong {
                        ts_ms,
                        wifi_band: None,
                        link_speed_mbps: None,
                        wifi_standard: None,
                    });
                }
                WsMessage::LinkPong {
                    ts_ms,
                    wifi_band,
                    link_speed_mbps,
                    wifi_standard,
                } => {
                    if !is_trusted {
                        return true;
                    }
                    let now_u64 = now_epoch_ms().max(0) as u64;
                    let rtt = now_u64.saturating_sub(ts_ms) as i64;
                    let (eff_band, eff_speed, eff_std) = {
                        let mut sessions = self.sessions.lock().await;
                        if let Some(s) = sessions.get_mut(&conn_id) {
                            s.rtt_ms = Some(rtt);
                            if s.transport != "usb" && s.transport != "bt" {
                                if wifi_band.is_some() {
                                    s.wifi_band = wifi_band.clone();
                                }
                                if link_speed_mbps.is_some() {
                                    s.link_speed_mbps = link_speed_mbps;
                                }
                                if wifi_standard.is_some() {
                                    s.wifi_standard = wifi_standard.clone();
                                }
                            }
                            (
                                s.wifi_band.clone(),
                                s.link_speed_mbps,
                                s.wifi_standard.clone(),
                            )
                        } else {
                            (wifi_band, link_speed_mbps, wifi_standard)
                        }
                    };
                    self.emit_peers().await;
                    if self.pc_share_active.load(Ordering::Relaxed) {
                        let dir = self
                            .active_share_direction
                            .lock()
                            .map(|g| g.clone())
                            .unwrap_or_else(|_| "pc_to_phone".to_string());
                        self.send_ui(UiEvent::ScreenStatus {
                            active: true,
                            direction: dir,
                            width: None,
                            height: None,
                            fps: None,
                            codec: None,
                            bitrate_kbps: None,
                            wifi_band: eff_band,
                            link_speed_mbps: eff_speed,
                            wifi_standard: eff_std,
                            rtt_ms: u32::try_from(rtt.max(0)).ok(),
                            message: None,
                        });
                    }
                }
                WsMessage::AudioControl { enabled } => {
                    if !is_trusted {
                        return true;
                    }
                    if enabled && transport == "bt" {
                        let _ = ctrl_tx.send(WsMessage::AudioControl { enabled: false });
                        return true;
                    }
                    self.set_audio_enabled(enabled, false).await;
                }
            }
        true
    }

    async fn start_sending_file_chunks(self: &Arc<Self>, transfer_id: &str, conn_id: u64) {
        let is_bt_transport = {
            let sessions = self.sessions.lock().await;
            sessions
                .get(&conn_id)
                .is_some_and(|s| s.transport == "bt")
        };
        let chunk_max = if is_bt_transport {
            BT_FILE_CHUNK_BYTES
        } else {
            FILE_CHUNK_MAX_BYTES
        };
        let (file_path, transfer_uuid, file_size, ctrl_tx, bin_tx, cancel_flag) = {
            let outbound = self.outbound_files.lock().await;
            let Some(st) = outbound.get(transfer_id) else {
                return;
            };
            if st.conn_id != conn_id {
                return;
            }
            (
                st.file_path.clone(),
                st.transfer_uuid,
                st.file_size,
                st.ctrl_tx.clone(),
                st.bin_tx.clone(),
                Arc::clone(&st.cancel_flag),
            )
        };

        {
            let mut store = self.store.lock().await;
            let _ = store.update_transfer_status(transfer_id, "transferring", None, None);
        }
        {
            let mut prog = self.live_progress.lock().await;
            prog.insert(transfer_id.to_string(), LiveTransferProgress::default());
        }
        self.emit_transfers().await;

        let eng = Arc::clone(self);
        let tid = transfer_id.to_string();
        tokio::spawn(async move {
            let started_ms = now_epoch_ms();
            let mut file = match tokio::fs::File::open(&file_path).await {
                Ok(f) => f,
                Err(e) => {
                    eng.outbound_files.lock().await.remove(&tid);
                    eng.live_progress.lock().await.remove(&tid);
                    let _ = eng.store.lock().await.update_transfer_status(
                        &tid,
                        "error",
                        None,
                        Some(format!("Dosya açılamadı: {e}")),
                    );
                    eng.emit_transfers().await;
                    eng.close_draining_session_if_idle(conn_id).await;
                    return;
                }
            };

            let mut buf = vec![0u8; chunk_max];
            let mut offset = 0u64;
            let mut last_emit_ms = 0i64;
            let mut failed_msg: Option<String> = None;

            loop {
                if cancel_flag.load(Ordering::Relaxed) {
                    return;
                }
                let n = match file.read(&mut buf).await {
                    Ok(0) => break,
                    Ok(n) => n,
                    Err(e) => {
                        failed_msg = Some(format!("Dosya okuma hatası: {e}"));
                        break;
                    }
                };
                let frame = match encode_file_chunk(transfer_uuid, offset, &buf[..n]) {
                    Ok(f) => f,
                    Err(e) => {
                        failed_msg = Some(e);
                        break;
                    }
                };
                if bin_tx.send(OutboundBinItem::FileChunk(frame)).await.is_err() {
                    failed_msg = Some("Bağlantı kesildi".to_string());
                    break;
                }
                offset += n as u64;

                let now = now_epoch_ms();
                let elapsed_s = ((now - started_ms).max(1) as f64) / 1000.0;
                let speed_bps = (offset as f64) / elapsed_s;
                {
                    let mut prog = eng.live_progress.lock().await;
                    if let Some(p) = prog.get_mut(&tid) {
                        p.bytes_transferred = offset;
                        p.speed_bps = speed_bps;
                    }
                }
                if now - last_emit_ms >= 90 || offset == file_size {
                    last_emit_ms = now;
                    eng.emit_transfers().await;
                }
            }

            if cancel_flag.load(Ordering::Relaxed) {
                return;
            }
            if let Some(err) = failed_msg {
                eng.outbound_files.lock().await.remove(&tid);
                eng.live_progress.lock().await.remove(&tid);
                let _ = eng.store.lock().await.update_transfer_status(
                    &tid,
                    "error",
                    None,
                    Some(err),
                );
                let _ = ctrl_tx.send(WsMessage::FileCancel { transfer_id: tid });
                eng.emit_transfers().await;
                eng.close_draining_session_if_idle(conn_id).await;
                return;
            }

            let _ = eng
                .store
                .lock()
                .await
                .update_transfer_status(&tid, "verifying", None, None);
            let _ = bin_tx
                .send(OutboundBinItem::OrderedCtrl(Box::new(
                    WsMessage::FileComplete { transfer_id: tid },
                )))
                .await;
            eng.emit_transfers().await;
        });
    }

    async fn handle_binary_chunk(&self, conn_id: u64, frame: &[u8]) {
        let Ok((uuid, offset, payload)) = decode_file_chunk(frame) else {
            return;
        };
        let tid = uuid.to_string();
        let mut emit_now = false;
        let mut progress_update: Option<(u64, u64, f64, i64)> = None;
        let mut error_out: Option<(String, mpsc::UnboundedSender<WsMessage>, PathBuf)> = None;
        let mut write_job: Option<ChunkWriteJob> = None;

        {
            let mut inbound = self.inbound_files.lock().await;
            let Some(st) = inbound.get_mut(&tid) else {
                return;
            };
            if st.conn_id != conn_id || !st.accepted {
                return;
            }
            if offset != st.bytes_received
                || st.bytes_received.saturating_add(payload.len() as u64) > st.file_size
            {
                let ctrl = st.ctrl_tx.clone();
                let part = st.part_path.clone();
                drop(st.file_handle.take());
                inbound.remove(&tid);
                error_out = Some(("Parça sırası veya boyutu geçersiz".to_string(), ctrl, part));
            } else if let Some(file) = st.file_handle.take() {
                let hasher = std::mem::take(&mut st.hasher);
                write_job = Some(ChunkWriteJob {
                    file,
                    hasher,
                    prev_bytes: st.bytes_received,
                    file_size: st.file_size,
                    started_at_ms: st.started_at_ms,
                    ctrl: st.ctrl_tx.clone(),
                    part: st.part_path.clone(),
                });
            }
        }

        if let Some(ChunkWriteJob {
            mut file,
            mut hasher,
            prev_bytes,
            file_size,
            started_at_ms,
            ctrl,
            part,
        }) = write_job
        {
            let chunk_owned = payload.to_vec();
            let chunk_len = chunk_owned.len() as u64;
            let io_res = tokio::task::spawn_blocking(move || {
                let res = file.write_all(&chunk_owned);
                if res.is_ok() {
                    hasher.update(&chunk_owned);
                }
                (file, hasher, res)
            })
            .await;

            match io_res {
                Ok((file, hasher, Ok(()))) => {
                    let next_bytes = prev_bytes + chunk_len;
                    let mut file_opt = Some(file);
                    let mut still_active = false;
                    {
                        let mut inbound = self.inbound_files.lock().await;
                        if let Some(st) = inbound.get_mut(&tid) {
                            if st.conn_id == conn_id && st.accepted {
                                st.file_handle = file_opt.take();
                                st.hasher = hasher;
                                st.bytes_received = next_bytes;
                                still_active = true;
                            }
                        }
                    }
                    if still_active {
                        let now = now_epoch_ms();
                        let elapsed_s = ((now - started_at_ms).max(1) as f64) / 1000.0;
                        let speed_bps = (next_bytes as f64) / elapsed_s;
                        progress_update = Some((next_bytes, file_size, speed_bps, now));
                    } else {
                        drop(file_opt);
                        let _ = std::fs::remove_file(&part);
                    }
                }
                Ok((file, _hasher, Err(e))) => {
                    drop(file);
                    let mut inbound = self.inbound_files.lock().await;
                    inbound.remove(&tid);
                    error_out = Some((format!("Diske yazma hatası: {e}"), ctrl, part));
                }
                Err(e) => {
                    let mut inbound = self.inbound_files.lock().await;
                    inbound.remove(&tid);
                    error_out = Some((format!("Diske yazma görevi başarısız: {e}"), ctrl, part));
                }
            }
        }

        if let Some((bytes_rx, file_size, speed_bps, now)) = progress_update {
            let mut prog = self.live_progress.lock().await;
            let entry = prog.entry(tid.clone()).or_default();
            entry.bytes_transferred = bytes_rx;
            entry.speed_bps = speed_bps;
            if now - entry.last_emit_ms >= 90 || bytes_rx == file_size {
                entry.last_emit_ms = now;
                emit_now = true;
            }
        }

        if let Some((reason, ctrl, part)) = error_out {
            let _ = std::fs::remove_file(&part);
            let _ = ctrl.send(WsMessage::FileAck {
                transfer_id: tid.clone(),
                status: "error".to_string(),
                saved_path: None,
                reason: Some(reason.clone()),
            });
            let _ = self.store.lock().await.update_transfer_status(
                &tid,
                "error",
                None,
                Some(reason),
            );
            self.live_progress.lock().await.remove(&tid);
            self.emit_transfers().await;
            self.close_draining_session_if_idle(conn_id).await;
        } else if emit_now {
            self.emit_transfers().await;
        }
    }

    async fn finish_receiving_file(&self, transfer_id: &str, conn_id: u64) {
        let Some(mut st) = self.inbound_files.lock().await.remove(transfer_id) else {
            return;
        };
        if st.conn_id != conn_id {
            self.inbound_files.lock().await.insert(st.transfer_id.clone(), st);
            return;
        }

        let file_handle = st.file_handle.take();
        let hasher = std::mem::take(&mut st.hasher);
        let computed = tokio::task::spawn_blocking(move || {
            if let Some(mut f) = file_handle {
                let _ = f.flush();
                let _ = f.sync_all();
            }
            hex::encode(hasher.finalize())
        })
        .await
        .unwrap_or_default();

        if st.bytes_received != st.file_size || !computed.eq_ignore_ascii_case(&st.expected_sha256)
        {
            let part = st.part_path.clone();
            let _ = tokio::task::spawn_blocking(move || std::fs::remove_file(&part)).await;
            let reason = if st.bytes_received != st.file_size {
                format!(
                    "Eksik dosya boyutu ({}/{})",
                    st.bytes_received, st.file_size
                )
            } else {
                "SHA-256 doğrulaması başarısız".to_string()
            };
            let _ = st.ctrl_tx.send(WsMessage::FileAck {
                transfer_id: transfer_id.to_string(),
                status: "checksum_mismatch".to_string(),
                saved_path: None,
                reason: Some(reason.clone()),
            });
            let _ = self.store.lock().await.update_transfer_status(
                transfer_id,
                "checksum_mismatch",
                None,
                Some(reason),
            );
            self.live_progress.lock().await.remove(transfer_id);
            self.emit_transfers().await;
            self.close_draining_session_if_idle(conn_id).await;
            return;
        }

        let downloads_dir = { self.store.lock().await.downloads_dir.clone() };
        let part_path = st.part_path.clone();
        let file_name = st.file_name.clone();
        let rename_res = tokio::task::spawn_blocking(move || {
            let final_path = unique_download_path(&downloads_dir, &file_name);
            match std::fs::rename(&part_path, &final_path) {
                Ok(()) => Ok(final_path),
                Err(e) => {
                    let _ = std::fs::remove_file(&part_path);
                    Err(e)
                }
            }
        })
        .await;
        let final_path = match rename_res {
            Ok(Ok(p)) => p,
            Ok(Err(e)) => {
                let reason = format!("Dosya kaydedilemedi: {e}");
                let _ = st.ctrl_tx.send(WsMessage::FileAck {
                    transfer_id: transfer_id.to_string(),
                    status: "error".to_string(),
                    saved_path: None,
                    reason: Some(reason.clone()),
                });
                let _ = self.store.lock().await.update_transfer_status(
                    transfer_id,
                    "error",
                    None,
                    Some(reason),
                );
                self.live_progress.lock().await.remove(transfer_id);
                self.emit_transfers().await;
                self.close_draining_session_if_idle(conn_id).await;
                return;
            }
            Err(e) => {
                let reason = format!("Dosya kayıt görevi başarısız: {e}");
                let _ = st.ctrl_tx.send(WsMessage::FileAck {
                    transfer_id: transfer_id.to_string(),
                    status: "error".to_string(),
                    saved_path: None,
                    reason: Some(reason.clone()),
                });
                let _ = self.store.lock().await.update_transfer_status(
                    transfer_id,
                    "error",
                    None,
                    Some(reason),
                );
                self.live_progress.lock().await.remove(transfer_id);
                self.emit_transfers().await;
                self.close_draining_session_if_idle(conn_id).await;
                return;
            }
        };

        let saved_str = final_path.to_string_lossy().to_string();
        let _ = st.ctrl_tx.send(WsMessage::FileAck {
            transfer_id: transfer_id.to_string(),
            status: "verified".to_string(),
            saved_path: Some(saved_str.clone()),
            reason: None,
        });
        let _ = self.store.lock().await.update_transfer_status(
            transfer_id,
            "verified",
            Some(saved_str),
            None,
        );
        self.live_progress.lock().await.remove(transfer_id);
        self.emit_transfers().await;
        self.close_draining_session_if_idle(conn_id).await;
    }

    async fn cleanup_connection_transfers(&self, conn_id: u64) {
        let mut cancelled_ids = Vec::new();
        {
            let mut outbound = self.outbound_files.lock().await;
            let keys: Vec<String> = outbound
                .iter()
                .filter(|(_, v)| v.conn_id == conn_id)
                .map(|(k, _)| k.clone())
                .collect();
            for k in keys {
                if let Some(st) = outbound.remove(&k) {
                    st.cancel_flag.store(true, Ordering::Relaxed);
                    cancelled_ids.push(k);
                }
            }
        }
        {
            let mut inbound = self.inbound_files.lock().await;
            let keys: Vec<String> = inbound
                .iter()
                .filter(|(_, v)| v.conn_id == conn_id)
                .map(|(k, _)| k.clone())
                .collect();
            for k in keys {
                if let Some(mut st) = inbound.remove(&k) {
                    drop(st.file_handle.take());
                    let _ = std::fs::remove_file(&st.part_path);
                    cancelled_ids.push(k);
                }
            }
        }
        if !cancelled_ids.is_empty() {
            let mut store = self.store.lock().await;
            let mut prog = self.live_progress.lock().await;
            for id in cancelled_ids {
                prog.remove(&id);
                let _ = store.update_transfer_status(
                    &id,
                    "error",
                    None,
                    Some("Bağlantı kesildi".to_string()),
                );
            }
            drop(prog);
            drop(store);
            self.emit_transfers().await;
        }
    }

    pub fn notify_connect_status(&self, ok: bool, message: String) {
        self.send_ui(UiEvent::ConnectStatus { ok, message });
    }

    async fn finalize_outbound_trust(
        &self,
        conn_id: u64,
        ctrl_tx: &mpsc::UnboundedSender<WsMessage>,
        explicit_token: Option<&str>,
        msg_device_id: Option<&str>,
    ) {
        let (session_device_id, sess_transport_check, self_disconnect) = {
            let sessions = self.sessions.lock().await;
            sessions
                .get(&conn_id)
                .map(|s| {
                    (
                        s.device_id.clone(),
                        s.transport.clone(),
                        Arc::clone(&s.disconnect_notify),
                    )
                })
                .unwrap_or_else(|| (None, "lan".to_string(), Arc::new(Notify::new())))
        };
        let peer_lookup_id = msg_device_id
            .filter(|id| !id.is_empty())
            .or(session_device_id.as_deref());

        if let Some(did) = peer_lookup_id {
            let incoming_rank = transport_rank(&sess_transport_check);
            let reject_lower_rank = {
                let sessions = self.sessions.lock().await;
                sessions.iter().any(|(&cid, s)| {
                    cid != conn_id
                        && s.device_id.as_deref() == Some(did)
                        && s.trusted
                        && !s.draining
                        && s.last_rx_at.elapsed() < Duration::from_secs(5)
                        && transport_rank(&s.transport) > incoming_rank
                })
            };
            if reject_lower_rank {
                self_disconnect.notify_waiters();
                return;
            }
            self.evict_or_drain_peer_sessions(conn_id, did).await;
        }

        let (resolved_token, known_map, clip_known) = {
            let store = self.store.lock().await;
            let tok = explicit_token
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .or_else(|| {
                    peer_lookup_id
                        .and_then(|id| store.paired_devices.get(id))
                        .map(|d| d.pair_token.clone())
                        .filter(|t| !t.is_empty())
                });
            (tok, store.build_known_map(), store.clipboard_known_ids())
        };

        let Some(ref tok) = resolved_token else {
            self_disconnect.notify_waiters();
            return;
        };

        let (audio_tx_reg, sess_transport, trusted_ok) = {
            let mut sessions = self.sessions.lock().await;
            if let Some(s) = sessions.get_mut(&conn_id) {
                let mut e2ee_ready = false;
                if let Some(ref rn) = s.remote_e2ee_nonce {
                    if let Ok(sess) = E2eeSession::derive(tok, &s.local_e2ee_nonce, rn) {
                        if let Ok(mut g) = s.e2ee.lock() {
                            *g = Some(sess);
                            e2ee_ready = true;
                        }
                    }
                }
                if (s.transport == "p2p" || s.transport == "bt") && !e2ee_ready {
                    (None, s.transport.clone(), false)
                } else {
                    s.trusted = true;
                    let tx_reg = (s.transport != "bt").then(|| s.audio_tx.clone());
                    (tx_reg, s.transport.clone(), true)
                }
            } else {
                (None, "lan".to_string(), false)
            }
        };
        if !trusted_ok {
            self_disconnect.notify_waiters();
            return;
        }
        if let Some(tx) = audio_tx_reg {
            if let Ok(mut senders) = self.audio_senders.lock() {
                senders.insert(conn_id, tx);
            }
        }
        let _ = ctrl_tx.send(WsMessage::SyncRequest { known: known_map });
        let _ = ctrl_tx.send(WsMessage::ClipboardSyncRequest {
            known_ids: clip_known,
        });
        self.resume_media_after_reconnect(&sess_transport, ctrl_tx).await;
        self.emit_peers().await;
    }
}

#[cfg(windows)]
fn set_exclusive_addr_use(socket: &Socket) -> Result<(), String> {
    use std::os::windows::io::AsRawSocket;
    #[link(name = "ws2_32")]
    extern "system" {
        fn setsockopt(
            s: usize,
            level: i32,
            optname: i32,
            optval: *const u8,
            optlen: i32,
        ) -> i32;
    }
    const SOL_SOCKET: i32 = 0xFFFF;
    const SO_EXCLUSIVEADDRUSE: i32 = -5;
    let on: i32 = 1;
    let rc = unsafe {
        setsockopt(
            socket.as_raw_socket() as usize,
            SOL_SOCKET,
            SO_EXCLUSIVEADDRUSE,
            (&on as *const i32).cast::<u8>(),
            std::mem::size_of::<i32>() as i32,
        )
    };
    if rc == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error().to_string())
    }
}

/// Karn's algorithm: ignore RTT samples from retransmitted packets.
pub(crate) fn compute_karn_rtt_ms(retries: u32, elapsed_ms: u128) -> Option<i64> {
    if retries == 0 {
        Some(elapsed_ms.min(i64::MAX as u128) as i64)
    } else {
        None
    }
}

pub fn compute_file_sha256(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("Dosya açılamadı: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; FILE_CHUNK_MAX_BYTES];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("Dosya okunamadı: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn unique_download_path(dir: &Path, clean_name: &str) -> PathBuf {
    let candidate = dir.join(clean_name);
    if !candidate.exists() {
        return candidate;
    }
    let p = Path::new(clean_name);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("dosya");
    let ext = p.extension().and_then(|s| s.to_str());
    for i in 1..=9999 {
        let next_name = match ext {
            Some(e) if !e.is_empty() => format!("{stem} ({i}).{e}"),
            _ => format!("{stem} ({i})"),
        };
        let next_path = dir.join(next_name);
        if !next_path.exists() {
            return next_path;
        }
    }
    dir.join(format!("{}_{}", Uuid::new_v4(), clean_name))
}

fn is_virtual_interface(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("vethernet")
        || lower.contains("hyper-v")
        || lower.contains("wsl")
        || lower.contains("virtualbox")
        || lower.contains("vmware")
        || lower.contains("docker")
        || lower.contains("tailscale")
        || lower.contains("zerotier")
        || lower.contains("loopback")
        || lower.contains("npcap")
}

fn ip_priority(ip: Ipv4Addr, is_virtual: bool) -> (u8, u8) {
    let o = ip.octets();
    let virt_rank = if is_virtual { 1 } else { 0 };
    let net_rank = if o[0] == 192 && o[1] == 168 {
        0
    } else if o[0] == 10 {
        1
    } else if o[0] == 172 && (16..=31).contains(&o[1]) {
        2
    } else {
        3
    };
    (virt_rank, net_rank)
}

static LOCAL_IP_CACHE: OnceLock<StdMutex<Option<LocalIpCacheEntry>>> = OnceLock::new();

pub fn invalidate_local_ipv4_cache() {
    if let Some(cell) = LOCAL_IP_CACHE.get() {
        if let Ok(mut g) = cell.lock() {
            *g = None;
        }
    }
}

pub fn local_ipv4_addresses() -> Vec<String> {
    let cell = LOCAL_IP_CACHE.get_or_init(|| StdMutex::new(None));
    if let Ok(g) = cell.lock() {
        if let Some((ts, ref cached)) = *g {
            if ts.elapsed() < Duration::from_secs(5) {
                return cached.clone();
            }
        }
    }
    let Ok(ifaces) = if_addrs::get_if_addrs() else {
        return Vec::new();
    };
    let mut ranked: Vec<((u8, u8), String)> = Vec::new();
    for iface in ifaces {
        if iface.is_loopback() {
            continue;
        }
        if let if_addrs::IfAddr::V4(v4) = iface.addr {
            let ip = v4.ip;
            if ip.is_loopback() || ip.is_link_local() || ip.is_unspecified() {
                continue;
            }
            let virt = is_virtual_interface(&iface.name);
            ranked.push((ip_priority(ip, virt), ip.to_string()));
        }
    }
    ranked.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let mut out = Vec::new();
    for (_, ip) in ranked {
        if !out.contains(&ip) {
            out.push(ip);
        }
    }
    if let Ok(mut g) = cell.lock() {
        *g = Some((std::time::Instant::now(), out.clone()));
    }
    out
}

pub fn broadcast_ipv4_addresses() -> Vec<Ipv4Addr> {
    let mut addrs = vec![Ipv4Addr::BROADCAST];
    if let Ok(ifaces) = if_addrs::get_if_addrs() {
        for iface in ifaces {
            if iface.is_loopback() {
                continue;
            }
            if let if_addrs::IfAddr::V4(v4) = iface.addr {
                if v4.ip.is_loopback() || v4.ip.is_link_local() {
                    continue;
                }
                if let Some(bcast) = v4.broadcast {
                    if !addrs.contains(&bcast) {
                        addrs.push(bcast);
                    }
                } else {
                    let ip_u32 = u32::from(v4.ip);
                    let mask_u32 = u32::from(v4.netmask);
                    let bcast = Ipv4Addr::from((ip_u32 & mask_u32) | !mask_u32);
                    if !addrs.contains(&bcast) {
                        addrs.push(bcast);
                    }
                }
            }
        }
    }
    addrs
}

fn is_pretrust_ws_message(msg: &WsMessage) -> bool {
    matches!(
        msg,
        WsMessage::Hello { .. }
            | WsMessage::PairStatus { .. }
            | WsMessage::PairChallenge { .. }
            | WsMessage::PairResponse { .. }
            | WsMessage::PairResult { .. }
            | WsMessage::Ping { .. }
            | WsMessage::Pong { .. }
    )
}

enum OutboundWsWire {
    Text(String),
    Binary(Vec<u8>),
}

fn encode_outbound_ws_msg(
    msg: &WsMessage,
    e2ee: &Arc<StdMutex<Option<E2eeSession>>>,
    require_e2ee: bool,
) -> Result<OutboundWsWire, ()> {
    if is_pretrust_ws_message(msg) {
        return serde_json::to_string(msg)
            .map(OutboundWsWire::Text)
            .map_err(|_| ());
    }
    let mut guard = e2ee.lock().map_err(|_| ())?;
    if let Some(ref mut sess) = *guard {
        let json = serde_json::to_vec(msg).map_err(|_| ())?;
        let sken = sess.encrypt_frame(E2EE_INNER_JSON, &json).map_err(|_| ())?;
        return Ok(OutboundWsWire::Binary(sken));
    }
    if require_e2ee {
        return Err(());
    }
    serde_json::to_string(msg)
        .map(OutboundWsWire::Text)
        .map_err(|_| ())
}

fn encode_outbound_binary(
    inner_type: u8,
    bytes: Vec<u8>,
    e2ee: &Arc<StdMutex<Option<E2eeSession>>>,
    require_e2ee: bool,
) -> Result<Vec<u8>, ()> {
    let mut guard = e2ee.lock().map_err(|_| ())?;
    if let Some(ref mut sess) = *guard {
        return sess.encrypt_frame(inner_type, &bytes).map_err(|_| ());
    }
    if require_e2ee {
        return Err(());
    }
    Ok(bytes)
}

fn can_accept_remote_trust_msg(
    is_inbound: bool,
    is_trusted: bool,
    status: &str,
    expected_status: &str,
) -> bool {
    !is_inbound && !is_trusted && status == expected_status
}

pub fn default_udp_port() -> u16 {
    UDP_DISCOVERY_PORT
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::{SinkExt, StreamExt};
    use tokio::net::TcpStream;
    use tokio_tungstenite::tungstenite::Message;

    #[test]
    fn inbound_cannot_self_trust_via_pair_status_or_result() {
        assert!(!can_accept_remote_trust_msg(true, false, "trusted", "trusted"));
        assert!(!can_accept_remote_trust_msg(true, false, "approved", "approved"));
        assert!(can_accept_remote_trust_msg(false, false, "trusted", "trusted"));
        assert!(can_accept_remote_trust_msg(false, false, "approved", "approved"));
        assert!(!can_accept_remote_trust_msg(false, true, "trusted", "trusted"));
    }

    #[tokio::test]
    async fn untrusted_inbound_peer_is_blocked_from_self_trust_and_link_ping() {
        let dir = std::env::temp_dir().join(format!("senkron_net_test_{}", Uuid::new_v4()));
        let store = NoteStore::load_or_init(dir.clone()).expect("temp store");
        let (ui_tx, _ui_rx) = mpsc::unbounded_channel();
        let eng = SyncEngine::new_with_options(store, 0, ui_tx, false, crate::protocol::PAIR_TTL_MS);
        let port = eng.start_ws_server().await.expect("ws server bind");

        let addr = format!("127.0.0.1:{port}");
        let stream = TcpStream::connect(&addr).await.expect("tcp connect");
        let (mut ws, _) = tokio_tungstenite::client_async(format!("ws://{addr}/ws"), stream)
            .await
            .expect("ws handshake");

        // Send Hello (unpaired), then try to bypass auth with PairStatus/PairResult and probe LinkPing
        let hello = serde_json::to_string(&WsMessage::Hello {
            device_id: "rogue-1".to_string(),
            device_name: "Rogue".to_string(),
            platform: "android".to_string(),
            proto: PROTO_VERSION.to_string(),
            pair_token: None,
            wifi_band: None,
            link_speed_mbps: None,
            wifi_standard: None,
            rtt_ms: None,
            e2ee: None,
            e2ee_nonce: None,
            transport: Some("lan".to_string()),
        })
        .unwrap();
        ws.send(Message::Text(hello)).await.unwrap();
        for msg in [
            WsMessage::PairStatus {
                status: "trusted".to_string(),
                device_id: "rogue-1".to_string(),
                device_name: "Rogue".to_string(),
            },
            WsMessage::PairResult {
                challenge_id: "fake".to_string(),
                status: "approved".to_string(),
                pair_token: None,
                device_id: None,
                device_name: None,
                reason: None,
            },
            WsMessage::LinkPing { ts_ms: 999 },
        ] {
            ws.send(Message::Text(serde_json::to_string(&msg).unwrap()))
                .await
                .unwrap();
        }

        let deadline = tokio::time::Instant::now() + Duration::from_millis(300);
        while tokio::time::Instant::now() < deadline {
            if let Ok(Some(Ok(Message::Text(txt)))) =
                tokio::time::timeout(Duration::from_millis(40), ws.next()).await
            {
                if let Ok(parsed) = serde_json::from_str::<WsMessage>(&txt) {
                    assert!(
                        !matches!(
                            parsed,
                            WsMessage::SyncRequest { .. }
                                | WsMessage::ClipboardSyncRequest { .. }
                                | WsMessage::LinkPong { .. }
                        ),
                        "untrusted inbound peer received gated message: {parsed:?}"
                    );
                }
            }
        }

        let sessions = eng.sessions.lock().await;
        assert!(
            sessions.values().all(|s| !s.trusted),
            "inbound peer must remain untrusted"
        );
        drop(sessions);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn sken_e2ee_ws_session_encrypts_sync_frames() {
        let dir = std::env::temp_dir().join(format!("senkron_e2ee_ws_{}", Uuid::new_v4()));
        let mut store = NoteStore::load_or_init(dir.clone()).expect("temp store");
        let token = generate_pair_token();
        store
            .upsert_paired_device(PairedDevice {
                device_id: "phone-e2ee-1".to_string(),
                device_name: "Pixel E2EE".to_string(),
                platform: "android".to_string(),
                pair_token: token.clone(),
                last_ip: "127.0.0.1".to_string(),
                paired_at: now_epoch_ms(),
                last_bt_addr: None,
            })
            .unwrap();

        let (ui_tx, _ui_rx) = mpsc::unbounded_channel();
        let eng = SyncEngine::new_with_options(store, 0, ui_tx, false, crate::protocol::PAIR_TTL_MS);
        let port = eng.start_ws_server().await.expect("ws server bind");

        let addr = format!("127.0.0.1:{port}");
        let stream = TcpStream::connect(&addr).await.expect("tcp connect");
        let (mut ws, _) = tokio_tungstenite::client_async(format!("ws://{addr}/ws"), stream)
            .await
            .expect("ws handshake");

        // Read server Hello to obtain server's e2ee_nonce
        let server_nonce = loop {
            let Some(Ok(Message::Text(txt))) = ws.next().await else {
                panic!("expected server Hello");
            };
            if let Ok(WsMessage::Hello { e2ee_nonce, .. }) = serde_json::from_str::<WsMessage>(&txt)
            {
                break e2ee_nonce.expect("server must advertise e2ee_nonce");
            }
        };

        let client_nonce = generate_e2ee_nonce();
        let mut client_e2ee =
            E2eeSession::derive(&token, &client_nonce, &server_nonce).expect("derive e2ee");

        let hello = serde_json::to_string(&WsMessage::Hello {
            device_id: "phone-e2ee-1".to_string(),
            device_name: "Pixel E2EE".to_string(),
            platform: "android".to_string(),
            proto: PROTO_VERSION.to_string(),
            pair_token: Some(token.clone()),
            wifi_band: Some("5ghz".to_string()),
            link_speed_mbps: Some(866),
            wifi_standard: Some("wifi6".to_string()),
            rtt_ms: Some(4),
            e2ee: Some(E2EE_PROTO_ALG.to_string()),
            e2ee_nonce: Some(client_nonce),
            transport: Some("lan".to_string()),
        })
        .unwrap();
        ws.send(Message::Text(hello)).await.unwrap();

        // Expect PairStatus("trusted") in plaintext, followed by SKEN-encrypted SyncRequest
        let mut saw_trusted = false;
        let mut saw_sken_sync = false;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
        while tokio::time::Instant::now() < deadline && !(saw_trusted && saw_sken_sync) {
            if let Ok(Some(Ok(frame))) =
                tokio::time::timeout(Duration::from_millis(250), ws.next()).await
            {
                match frame {
                    Message::Text(txt) => {
                        if let Ok(WsMessage::PairStatus { status, .. }) =
                            serde_json::from_str::<WsMessage>(&txt)
                        {
                            if status == "trusted" {
                                saw_trusted = true;
                            }
                        }
                    }
                    Message::Binary(bin) => {
                        assert!(is_sken_frame(&bin), "post-trust WS frame must be SKEN");
                        let (inner, pt) = client_e2ee.decrypt_frame(&bin).expect("decrypt sken");
                        if inner == E2EE_INNER_JSON {
                            let parsed: WsMessage = serde_json::from_slice(&pt).unwrap();
                            if matches!(parsed, WsMessage::SyncRequest { .. }) {
                                saw_sken_sync = true;
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        assert!(saw_trusted, "missing PairStatus trusted");
        assert!(saw_sken_sync, "missing SKEN-encrypted SyncRequest");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn karn_rtt_ignores_retransmitted_packets() {
        assert_eq!(compute_karn_rtt_ms(0, 18), Some(18));
        assert_eq!(compute_karn_rtt_ms(1, 210), None);
        assert_eq!(compute_karn_rtt_ms(4, 900), None);
    }

    #[tokio::test]
    async fn lower_rank_p2p_hello_does_not_evict_active_lan_session_and_untrusted_p2p_closes() {
        let dir = std::env::temp_dir().join(format!("senkron_rank_test_{}", Uuid::new_v4()));
        let mut store = NoteStore::load_or_init(dir.clone()).expect("temp store");
        let token = generate_pair_token();
        store
            .upsert_paired_device(PairedDevice {
                device_id: "phone-rank-1".to_string(),
                device_name: "Pixel Rank".to_string(),
                platform: "android".to_string(),
                pair_token: token.clone(),
                last_ip: "127.0.0.1".to_string(),
                paired_at: now_epoch_ms(),
                last_bt_addr: None,
            })
            .unwrap();

        let (ui_tx, _ui_rx) = mpsc::unbounded_channel();
        let eng = SyncEngine::new_with_options(store, 0, ui_tx, false, crate::protocol::PAIR_TTL_MS);

        // Seed an active trusted LAN session (rank 3)
        let (lan_ctrl_tx, _lan_ctrl_rx) = mpsc::unbounded_channel();
        let (lan_bin_tx, _) = mpsc::channel(4);
        let (lan_screen_tx, _) = mpsc::channel(1);
        let (lan_audio_tx, _) = mpsc::channel(4);
        let lan_disconnect = Arc::new(Notify::new());
        {
            let mut sessions = eng.sessions.lock().await;
            sessions.insert(
                100,
                PeerSession {
                    ctrl_tx: lan_ctrl_tx,
                    bin_tx: lan_bin_tx,
                    screen_tx: lan_screen_tx,
                    audio_tx: lan_audio_tx,
                    device_id: Some("phone-rank-1".to_string()),
                    device_name: "Pixel Rank".to_string(),
                    platform: "android".to_string(),
                    addr: "192.168.1.50:45872".to_string(),
                    transport: "lan".to_string(),
                    rtt_ms: Some(4),
                    wifi_band: None,
                    link_speed_mbps: None,
                    wifi_standard: None,
                    trusted: true,
                    local_e2ee_nonce: generate_e2ee_nonce(),
                    remote_e2ee_nonce: None,
                    e2ee: Arc::new(StdMutex::new(None)),
                    active_challenge: None,
                    disconnect_notify: Arc::clone(&lan_disconnect),
                    connected_at: std::time::Instant::now() - Duration::from_secs(5),
                    last_rx_at: std::time::Instant::now(),
                    draining: false,
                },
            );
        }

        // Incoming P2P Hello (rank 2 < LAN rank 3) must NOT evict LAN session and must return false
        let (p2p_ctrl_tx, _p2p_ctrl_rx) = mpsc::unbounded_channel();
        let mut ch_id = None;
        let cont = eng
            .dispatch_inbound_message(
                101,
                "198.51.100.20:40000",
                false,
                "p2p",
                Some(&token),
                false,
                &p2p_ctrl_tx,
                &mut ch_id,
                WsMessage::Hello {
                    device_id: "phone-rank-1".to_string(),
                    device_name: "Pixel Rank".to_string(),
                    platform: "android".to_string(),
                    proto: PROTO_VERSION.to_string(),
                    pair_token: Some(token.clone()),
                    wifi_band: None,
                    link_speed_mbps: None,
                    wifi_standard: None,
                    rtt_ms: None,
                    e2ee: Some(E2EE_PROTO_ALG.to_string()),
                    e2ee_nonce: Some(generate_e2ee_nonce()),
                    transport: Some("p2p".to_string()),
                },
            )
            .await;
        assert!(!cont, "lower-rank p2p session should be rejected while LAN is active");
        assert!(
            eng.sessions.lock().await.contains_key(&100),
            "existing LAN session must remain intact"
        );

        // Untrusted P2P Hello (bad token) must immediately return false to close SKP2 session
        let cont_bad = eng
            .dispatch_inbound_message(
                102,
                "198.51.100.99:40001",
                false,
                "p2p",
                Some(&token),
                false,
                &p2p_ctrl_tx,
                &mut ch_id,
                WsMessage::Hello {
                    device_id: "unknown-peer".to_string(),
                    device_name: "Unknown".to_string(),
                    platform: "android".to_string(),
                    proto: PROTO_VERSION.to_string(),
                    pair_token: Some("wrong-token".to_string()),
                    wifi_band: None,
                    link_speed_mbps: None,
                    wifi_standard: None,
                    rtt_ms: None,
                    e2ee: Some(E2EE_PROTO_ALG.to_string()),
                    e2ee_nonce: Some(generate_e2ee_nonce()),
                    transport: Some("p2p".to_string()),
                },
            )
            .await;
        assert!(!cont_bad, "untrusted p2p session must close immediately");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn outbound_pair_status_derives_e2ee_from_store_token() {
        let dir = std::env::temp_dir().join(format!("senkron_pairstatus_e2ee_{}", Uuid::new_v4()));
        let mut store = NoteStore::load_or_init(dir.clone()).expect("temp store");
        let token = generate_pair_token();
        store
            .upsert_paired_device(PairedDevice {
                device_id: "phone-out-1".to_string(),
                device_name: "Pixel Out".to_string(),
                platform: "android".to_string(),
                pair_token: token.clone(),
                last_ip: "127.0.0.1".to_string(),
                paired_at: now_epoch_ms(),
                last_bt_addr: None,
            })
            .unwrap();

        let (ui_tx, _ui_rx) = mpsc::unbounded_channel();
        let eng = SyncEngine::new_with_options(store, 0, ui_tx, false, crate::protocol::PAIR_TTL_MS);

        let e2ee_slot = Arc::new(StdMutex::new(None));
        let (ctrl_tx, _ctrl_rx) = mpsc::unbounded_channel();
        let (bin_tx, _) = mpsc::channel(4);
        let (screen_tx, _) = mpsc::channel(1);
        let (audio_tx, _) = mpsc::channel(4);
        {
            let mut sessions = eng.sessions.lock().await;
            sessions.insert(
                200,
                PeerSession {
                    ctrl_tx: ctrl_tx.clone(),
                    bin_tx,
                    screen_tx,
                    audio_tx,
                    device_id: Some("phone-out-1".to_string()),
                    device_name: "Pixel Out".to_string(),
                    platform: "android".to_string(),
                    addr: "127.0.0.1:45872".to_string(),
                    transport: "lan".to_string(),
                    rtt_ms: None,
                    wifi_band: None,
                    link_speed_mbps: None,
                    wifi_standard: None,
                    trusted: false,
                    local_e2ee_nonce: generate_e2ee_nonce(),
                    remote_e2ee_nonce: Some(generate_e2ee_nonce()),
                    e2ee: Arc::clone(&e2ee_slot),
                    active_challenge: None,
                    disconnect_notify: Arc::new(Notify::new()),
                    connected_at: std::time::Instant::now(),
                    last_rx_at: std::time::Instant::now(),
                    draining: false,
                },
            );
        }

        let mut ch_id = None;
        let cont = eng
            .dispatch_inbound_message(
                200,
                "127.0.0.1:45872",
                false,
                "lan",
                None,
                false,
                &ctrl_tx,
                &mut ch_id,
                WsMessage::PairStatus {
                    status: "trusted".to_string(),
                    device_id: "phone-out-1".to_string(),
                    device_name: "Pixel Out".to_string(),
                },
            )
            .await;
        assert!(cont);
        assert!(e2ee_slot.lock().unwrap().is_some(), "PairStatus must derive E2EE from stored pair_token when outbound_pair_token is None");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn equal_rank_cooldown_and_usb_upgrade_eviction_and_bt_guardrails() {
        let dir = std::env::temp_dir().join(format!("senkron_usb_bt_test_{}", Uuid::new_v4()));
        let mut store = NoteStore::load_or_init(dir.clone()).expect("temp store");
        let token = generate_pair_token();
        store
            .upsert_paired_device(PairedDevice {
                device_id: "phone-multi-1".to_string(),
                device_name: "Pixel Multi".to_string(),
                platform: "android".to_string(),
                pair_token: token.clone(),
                last_ip: "127.0.0.1".to_string(),
                paired_at: now_epoch_ms(),
                last_bt_addr: None,
            })
            .unwrap();

        let (ui_tx, _ui_rx) = mpsc::unbounded_channel();
        let eng = SyncEngine::new_with_options(store, 0, ui_tx, false, crate::protocol::PAIR_TTL_MS);

        // Seed a fresh trusted LAN session (<1500ms old)
        let (lan_ctrl_tx, _lan_rx) = mpsc::unbounded_channel();
        let (lan_bin_tx, _) = mpsc::channel(4);
        let (lan_screen_tx, _) = mpsc::channel(1);
        let (lan_audio_tx, _) = mpsc::channel(4);
        {
            let mut sessions = eng.sessions.lock().await;
            sessions.insert(
                300,
                PeerSession {
                    ctrl_tx: lan_ctrl_tx,
                    bin_tx: lan_bin_tx,
                    screen_tx: lan_screen_tx,
                    audio_tx: lan_audio_tx,
                    device_id: Some("phone-multi-1".to_string()),
                    device_name: "Pixel Multi".to_string(),
                    platform: "android".to_string(),
                    addr: "192.168.1.50:45872".to_string(),
                    transport: "lan".to_string(),
                    rtt_ms: Some(4),
                    wifi_band: None,
                    link_speed_mbps: None,
                    wifi_standard: None,
                    trusted: true,
                    local_e2ee_nonce: generate_e2ee_nonce(),
                    remote_e2ee_nonce: None,
                    e2ee: Arc::new(StdMutex::new(None)),
                    active_challenge: None,
                    disconnect_notify: Arc::new(Notify::new()),
                    connected_at: std::time::Instant::now(),
                    last_rx_at: std::time::Instant::now(),
                    draining: false,
                },
            );
        }

        // Equal-rank LAN reconnect within 1500ms cooldown must be rejected
        let (ctrl2, _rx2) = mpsc::unbounded_channel();
        let mut ch_id = None;
        let same_rank_res = eng
            .dispatch_inbound_message(
                301,
                "192.168.1.51:45872",
                true,
                "lan",
                None,
                false,
                &ctrl2,
                &mut ch_id,
                WsMessage::Hello {
                    device_id: "phone-multi-1".to_string(),
                    device_name: "Pixel Multi".to_string(),
                    platform: "android".to_string(),
                    proto: PROTO_VERSION.to_string(),
                    pair_token: Some(token.clone()),
                    wifi_band: None,
                    link_speed_mbps: None,
                    wifi_standard: None,
                    rtt_ms: None,
                    e2ee: Some(E2EE_PROTO_ALG.to_string()),
                    e2ee_nonce: Some(generate_e2ee_nonce()),
                    transport: Some("lan".to_string()),
                },
            )
            .await;
        assert!(!same_rank_res, "equal-rank reconnect inside 1.5s cooldown must be rejected");
        assert!(eng.sessions.lock().await.contains_key(&300));

        // Higher-rank USB Hello (rank 4 > LAN rank 3) MUST upgrade cleanly and evict LAN
        let (usb_ctrl, _usb_rx) = mpsc::unbounded_channel();
        let (usb_bin, _) = mpsc::channel(4);
        let (usb_screen, _) = mpsc::channel(1);
        let (usb_audio, _) = mpsc::channel(4);
        {
            let mut sessions = eng.sessions.lock().await;
            sessions.insert(
                302,
                PeerSession {
                    ctrl_tx: usb_ctrl.clone(),
                    bin_tx: usb_bin,
                    screen_tx: usb_screen,
                    audio_tx: usb_audio,
                    device_id: None,
                    device_name: "127.0.0.1:45872".to_string(),
                    platform: "android".to_string(),
                    addr: "127.0.0.1:45872".to_string(),
                    transport: "usb".to_string(),
                    rtt_ms: Some(1),
                    wifi_band: None,
                    link_speed_mbps: Some(480),
                    wifi_standard: Some("usb_adb".to_string()),
                    trusted: false,
                    local_e2ee_nonce: generate_e2ee_nonce(),
                    remote_e2ee_nonce: None,
                    e2ee: Arc::new(StdMutex::new(None)),
                    active_challenge: None,
                    disconnect_notify: Arc::new(Notify::new()),
                    connected_at: std::time::Instant::now(),
                    last_rx_at: std::time::Instant::now(),
                    draining: false,
                },
            );
        }
        let usb_upgrade = eng
            .dispatch_inbound_message(
                302,
                "127.0.0.1:45872",
                true,
                "usb",
                None,
                false,
                &usb_ctrl,
                &mut ch_id,
                WsMessage::Hello {
                    device_id: "phone-multi-1".to_string(),
                    device_name: "Pixel Multi".to_string(),
                    platform: "android".to_string(),
                    proto: PROTO_VERSION.to_string(),
                    pair_token: Some(token.clone()),
                    wifi_band: None,
                    link_speed_mbps: Some(480),
                    wifi_standard: Some("usb_adb".to_string()),
                    rtt_ms: Some(1),
                    e2ee: Some(E2EE_PROTO_ALG.to_string()),
                    e2ee_nonce: Some(generate_e2ee_nonce()),
                    transport: Some("usb".to_string()),
                },
            )
            .await;
        assert!(usb_upgrade, "USB upgrade over LAN must succeed");
        let sess_map = eng.sessions.lock().await;
        assert!(!sess_map.contains_key(&300), "old LAN session should be evicted on USB upgrade");
        assert!(sess_map.get(&302).is_some_and(|s| s.trusted && s.transport == "usb"));
        drop(sess_map);

        // Bluetooth AudioControl(true) must be rejected with AudioControl(false)
        let (bt_ctrl, mut bt_rx) = mpsc::unbounded_channel();
        eng.dispatch_inbound_message(
            303,
            "AA:BB:CC:DD:EE:FF",
            true,
            "bt",
            None,
            true,
            &bt_ctrl,
            &mut ch_id,
            WsMessage::AudioControl { enabled: true },
        )
        .await;
        assert!(!eng.audio_enabled.load(Ordering::Relaxed));
        assert!(matches!(bt_rx.try_recv(), Ok(WsMessage::AudioControl { enabled: false })));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn deferred_socket_close_keeps_draining_session_trusted_until_transfer_ends() {
        let dir = std::env::temp_dir().join(format!("senkron_drain_test_{}", Uuid::new_v4()));
        let mut store = NoteStore::load_or_init(dir.clone()).expect("temp store");
        let token = generate_pair_token();
        store
            .upsert_paired_device(PairedDevice {
                device_id: "phone-drain-1".to_string(),
                device_name: "Pixel Drain".to_string(),
                platform: "android".to_string(),
                pair_token: token.clone(),
                last_ip: "192.168.1.40".to_string(),
                paired_at: now_epoch_ms(),
                last_bt_addr: None,
            })
            .unwrap();

        let (ui_tx, _ui_rx) = mpsc::unbounded_channel();
        let eng = SyncEngine::new_with_options(store, 0, ui_tx, false, crate::protocol::PAIR_TTL_MS);

        let (lan_ctrl, _lan_rx) = mpsc::unbounded_channel();
        let (lan_bin, _) = mpsc::channel(4);
        let (lan_screen, _) = mpsc::channel(1);
        let (lan_audio, _) = mpsc::channel(4);
        let lan_disconnect = Arc::new(Notify::new());
        let lan_notified = Arc::new(AtomicBool::new(false));
        {
            let flag = Arc::clone(&lan_notified);
            let n = Arc::clone(&lan_disconnect);
            tokio::spawn(async move {
                n.notified().await;
                flag.store(true, Ordering::SeqCst);
            });
        }
        {
            let mut sessions = eng.sessions.lock().await;
            sessions.insert(
                400,
                PeerSession {
                    ctrl_tx: lan_ctrl.clone(),
                    bin_tx: lan_bin,
                    screen_tx: lan_screen,
                    audio_tx: lan_audio,
                    device_id: Some("phone-drain-1".to_string()),
                    device_name: "Pixel Drain".to_string(),
                    platform: "android".to_string(),
                    addr: "192.168.1.40:45872".to_string(),
                    transport: "lan".to_string(),
                    rtt_ms: Some(4),
                    wifi_band: None,
                    link_speed_mbps: None,
                    wifi_standard: None,
                    trusted: true,
                    local_e2ee_nonce: generate_e2ee_nonce(),
                    remote_e2ee_nonce: None,
                    e2ee: Arc::new(StdMutex::new(None)),
                    active_challenge: None,
                    disconnect_notify: Arc::clone(&lan_disconnect),
                    connected_at: std::time::Instant::now() - Duration::from_secs(5),
                    last_rx_at: std::time::Instant::now(),
                    draining: false,
                },
            );
        }

        // Attach an active inbound transfer to conn 400
        let tid = Uuid::new_v4().to_string();
        {
            let mut inbound = eng.inbound_files.lock().await;
            inbound.insert(
                tid.clone(),
                InboundTransferState {
                    conn_id: 400,
                    transfer_id: tid.clone(),
                    file_name: "sample.bin".to_string(),
                    file_size: 1024,
                    expected_sha256: "00".repeat(32),
                    accepted: true,
                    bytes_received: 0,
                    part_path: dir.join(".sample.part"),
                    file_handle: None,
                    hasher: Sha256::new(),
                    started_at_ms: now_epoch_ms(),
                    ctrl_tx: lan_ctrl,
                },
            );
        }

        // Seed incoming USB session 401 and upgrade
        let (usb_ctrl, _usb_rx) = mpsc::unbounded_channel();
        let (usb_bin, _) = mpsc::channel(4);
        let (usb_screen, _) = mpsc::channel(1);
        let (usb_audio, _) = mpsc::channel(4);
        {
            let mut sessions = eng.sessions.lock().await;
            sessions.insert(
                401,
                PeerSession {
                    ctrl_tx: usb_ctrl.clone(),
                    bin_tx: usb_bin,
                    screen_tx: usb_screen,
                    audio_tx: usb_audio,
                    device_id: None,
                    device_name: "127.0.0.1:45872".to_string(),
                    platform: "android".to_string(),
                    addr: "127.0.0.1:45872".to_string(),
                    transport: "usb".to_string(),
                    rtt_ms: Some(1),
                    wifi_band: None,
                    link_speed_mbps: Some(480),
                    wifi_standard: Some("usb_adb".to_string()),
                    trusted: false,
                    local_e2ee_nonce: generate_e2ee_nonce(),
                    remote_e2ee_nonce: None,
                    e2ee: Arc::new(StdMutex::new(None)),
                    active_challenge: None,
                    disconnect_notify: Arc::new(Notify::new()),
                    connected_at: std::time::Instant::now(),
                    last_rx_at: std::time::Instant::now(),
                    draining: false,
                },
            );
        }

        let mut ch_id = None;
        let ok = eng
            .dispatch_inbound_message(
                401,
                "127.0.0.1:45872",
                true,
                "usb",
                None,
                false,
                &usb_ctrl,
                &mut ch_id,
                WsMessage::Hello {
                    device_id: "phone-drain-1".to_string(),
                    device_name: "Pixel Drain".to_string(),
                    platform: "android".to_string(),
                    proto: PROTO_VERSION.to_string(),
                    pair_token: Some(token),
                    wifi_band: Some("5ghz".to_string()),
                    link_speed_mbps: Some(866),
                    wifi_standard: Some("wifi6".to_string()),
                    rtt_ms: Some(1),
                    e2ee: Some(E2EE_PROTO_ALG.to_string()),
                    e2ee_nonce: Some(generate_e2ee_nonce()),
                    transport: Some("usb".to_string()),
                },
            )
            .await;
        assert!(ok);
        tokio::task::yield_now().await;
        assert!(
            !lan_notified.load(Ordering::SeqCst),
            "draining LAN session must NOT close while transfer is active"
        );
        {
            let sessions = eng.sessions.lock().await;
            let old = sessions.get(&400).expect("draining session remains in map");
            assert!(old.draining && old.trusted);
            let usb = sessions.get(&401).expect("new USB session");
            assert_eq!(usb.wifi_standard.as_deref(), Some("usb_adb"));
        }

        // Remove active transfer and trigger idle drain check
        eng.inbound_files.lock().await.remove(&tid);
        eng.close_draining_session_if_idle(400).await;
        tokio::task::yield_now().await;
        assert!(!eng.sessions.lock().await.contains_key(&400));
        assert!(lan_notified.load(Ordering::SeqCst));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn untrusted_hello_does_not_evict_existing_session() {
        let dir = std::env::temp_dir().join(format!("senkron_auth_evict_{}", Uuid::new_v4()));
        let mut store = NoteStore::load_or_init(dir.clone()).expect("temp store");
        let token = generate_pair_token();
        store
            .upsert_paired_device(PairedDevice {
                device_id: "phone-auth-1".to_string(),
                device_name: "Pixel Auth".to_string(),
                platform: "android".to_string(),
                pair_token: token,
                last_ip: "192.168.1.41".to_string(),
                paired_at: now_epoch_ms(),
                last_bt_addr: None,
            })
            .unwrap();

        let (ui_tx, _ui_rx) = mpsc::unbounded_channel();
        let eng = SyncEngine::new_with_options(store, 0, ui_tx, false, crate::protocol::PAIR_TTL_MS);

        let (lan_ctrl, _lan_rx) = mpsc::unbounded_channel();
        let (lan_bin, _) = mpsc::channel(4);
        let (lan_screen, _) = mpsc::channel(1);
        let (lan_audio, _) = mpsc::channel(4);
        let lan_disconnect = Arc::new(Notify::new());
        {
            let mut sessions = eng.sessions.lock().await;
            sessions.insert(
                500,
                PeerSession {
                    ctrl_tx: lan_ctrl,
                    bin_tx: lan_bin,
                    screen_tx: lan_screen,
                    audio_tx: lan_audio,
                    device_id: Some("phone-auth-1".to_string()),
                    device_name: "Pixel Auth".to_string(),
                    platform: "android".to_string(),
                    addr: "192.168.1.41:45872".to_string(),
                    transport: "lan".to_string(),
                    rtt_ms: Some(3),
                    wifi_band: None,
                    link_speed_mbps: None,
                    wifi_standard: None,
                    trusted: true,
                    local_e2ee_nonce: generate_e2ee_nonce(),
                    remote_e2ee_nonce: None,
                    e2ee: Arc::new(StdMutex::new(None)),
                    active_challenge: None,
                    disconnect_notify: lan_disconnect,
                    connected_at: std::time::Instant::now() - Duration::from_secs(5),
                    last_rx_at: std::time::Instant::now(),
                    draining: false,
                },
            );
        }

        let (rogue_ctrl, _rogue_rx) = mpsc::unbounded_channel();
        let (rogue_bin, _) = mpsc::channel(4);
        let (rogue_screen, _) = mpsc::channel(1);
        let (rogue_audio, _) = mpsc::channel(4);
        {
            let mut sessions = eng.sessions.lock().await;
            sessions.insert(
                501,
                PeerSession {
                    ctrl_tx: rogue_ctrl.clone(),
                    bin_tx: rogue_bin,
                    screen_tx: rogue_screen,
                    audio_tx: rogue_audio,
                    device_id: None,
                    device_name: "192.168.1.99:45872".to_string(),
                    platform: "android".to_string(),
                    addr: "192.168.1.99:45872".to_string(),
                    transport: "usb".to_string(),
                    rtt_ms: None,
                    wifi_band: None,
                    link_speed_mbps: Some(480),
                    wifi_standard: Some("usb_rndis".to_string()),
                    trusted: false,
                    local_e2ee_nonce: generate_e2ee_nonce(),
                    remote_e2ee_nonce: None,
                    e2ee: Arc::new(StdMutex::new(None)),
                    active_challenge: None,
                    disconnect_notify: Arc::new(Notify::new()),
                    connected_at: std::time::Instant::now(),
                    last_rx_at: std::time::Instant::now(),
                    draining: false,
                },
            );
        }

        let mut ch_id = None;
        let _ = eng
            .dispatch_inbound_message(
                501,
                "192.168.1.99:45872",
                true,
                "usb",
                None,
                false,
                &rogue_ctrl,
                &mut ch_id,
                WsMessage::Hello {
                    device_id: "phone-auth-1".to_string(),
                    device_name: "Pixel Rogue".to_string(),
                    platform: "android".to_string(),
                    proto: PROTO_VERSION.to_string(),
                    pair_token: Some("invalid-token".to_string()),
                    wifi_band: None,
                    link_speed_mbps: None,
                    wifi_standard: None,
                    rtt_ms: None,
                    e2ee: None,
                    e2ee_nonce: None,
                    transport: Some("usb".to_string()),
                },
            )
            .await;

        let sessions = eng.sessions.lock().await;
        assert!(
            sessions.get(&500).is_some_and(|s| s.trusted && !s.draining),
            "existing trusted session must never be evicted by unauthenticated Hello"
        );

        drop(sessions);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn bt_hello_preserves_last_ip_and_requires_e2ee() {
        let dir = std::env::temp_dir().join(format!("senkron_bt_ip_e2ee_{}", Uuid::new_v4()));
        let mut store = NoteStore::load_or_init(dir.clone()).expect("temp store");
        let token = generate_pair_token();
        store
            .upsert_paired_device(PairedDevice {
                device_id: "phone-bt-1".to_string(),
                device_name: "Pixel BT".to_string(),
                platform: "android".to_string(),
                pair_token: token.clone(),
                last_ip: "192.168.1.55".to_string(),
                paired_at: now_epoch_ms(),
                last_bt_addr: None,
            })
            .unwrap();

        let (ui_tx, _ui_rx) = mpsc::unbounded_channel();
        let eng = SyncEngine::new_with_options(store, 0, ui_tx, false, crate::protocol::PAIR_TTL_MS);

        let (bt_ctrl1, _bt_rx1) = mpsc::unbounded_channel();
        let (bt_bin1, _) = mpsc::channel(4);
        let (bt_screen1, _) = mpsc::channel(1);
        let (bt_audio1, _) = mpsc::channel(4);
        {
            let mut sessions = eng.sessions.lock().await;
            sessions.insert(
                600,
                PeerSession {
                    ctrl_tx: bt_ctrl1.clone(),
                    bin_tx: bt_bin1,
                    screen_tx: bt_screen1,
                    audio_tx: bt_audio1,
                    device_id: None,
                    device_name: "AA:BB:CC:DD:EE:FF".to_string(),
                    platform: "android".to_string(),
                    addr: "AA:BB:CC:DD:EE:FF".to_string(),
                    transport: "bt".to_string(),
                    rtt_ms: None,
                    wifi_band: None,
                    link_speed_mbps: Some(2),
                    wifi_standard: Some("bt".to_string()),
                    trusted: false,
                    local_e2ee_nonce: generate_e2ee_nonce(),
                    remote_e2ee_nonce: None,
                    e2ee: Arc::new(StdMutex::new(None)),
                    active_challenge: None,
                    disconnect_notify: Arc::new(Notify::new()),
                    connected_at: std::time::Instant::now(),
                    last_rx_at: std::time::Instant::now(),
                    draining: false,
                },
            );
        }

        // Missing e2ee_nonce over Bluetooth must be rejected
        let mut ch_id = None;
        let missing_e2ee = eng
            .dispatch_inbound_message(
                600,
                "AA:BB:CC:DD:EE:FF",
                true,
                "bt",
                None,
                false,
                &bt_ctrl1,
                &mut ch_id,
                WsMessage::Hello {
                    device_id: "phone-bt-1".to_string(),
                    device_name: "Pixel BT".to_string(),
                    platform: "android".to_string(),
                    proto: PROTO_VERSION.to_string(),
                    pair_token: Some(token.clone()),
                    wifi_band: None,
                    link_speed_mbps: Some(2),
                    wifi_standard: Some("bt".to_string()),
                    rtt_ms: None,
                    e2ee: None,
                    e2ee_nonce: None,
                    transport: Some("bt".to_string()),
                },
            )
            .await;
        assert!(!missing_e2ee, "BT Hello without E2EE nonce must fail");

        // Valid BT Hello with E2EE nonce must preserve existing last_ip and store last_bt_addr
        let valid_bt = eng
            .dispatch_inbound_message(
                600,
                "AA:BB:CC:DD:EE:FF",
                true,
                "bt",
                None,
                false,
                &bt_ctrl1,
                &mut ch_id,
                WsMessage::Hello {
                    device_id: "phone-bt-1".to_string(),
                    device_name: "Pixel BT".to_string(),
                    platform: "android".to_string(),
                    proto: PROTO_VERSION.to_string(),
                    pair_token: Some(token),
                    wifi_band: None,
                    link_speed_mbps: Some(2),
                    wifi_standard: Some("bt".to_string()),
                    rtt_ms: None,
                    e2ee: Some(E2EE_PROTO_ALG.to_string()),
                    e2ee_nonce: Some(generate_e2ee_nonce()),
                    transport: Some("bt".to_string()),
                },
            )
            .await;
        assert!(valid_bt);
        {
            let store = eng.store.lock().await;
            let pd = store.paired_devices.get("phone-bt-1").unwrap();
            assert_eq!(pd.last_ip, "192.168.1.55", "BT Hello must NOT overwrite last_ip");
            assert_eq!(pd.last_bt_addr.as_deref(), Some("AA:BB:CC:DD:EE:FF"));
        }
        assert!(
            !eng.audio_senders.lock().unwrap().contains_key(&600),
            "BT session must never be registered in audio_senders"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
