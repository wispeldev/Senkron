use base64::{engine::general_purpose::STANDARD as BASE64_STD, Engine as _};
use image::{DynamicImage, ImageFormat, RgbaImage};
use jpeg_encoder::{ColorType as JpegColorType, Encoder as FastJpegEncoder, SamplingFactor};
use rand::rngs::OsRng;
use rand::seq::SliceRandom;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::Cursor;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

pub const PROTO_VERSION: &str = "senkron-v1";
pub const UDP_DISCOVERY_PORT: u16 = 45871;
pub const WS_SERVER_PORT: u16 = 45872;
pub const WS_PATH: &str = "/ws";
pub const PAIR_TTL_MS: i64 = 180_000;
pub const FILE_CHUNK_MAX_BYTES: usize = 262_144; // 256 KiB
pub const FILE_BINARY_HEADER_LEN: usize = 24; // 16B transfer_id + 8B offset
pub const CLIPBOARD_IMAGE_MAX_BYTES: usize = 4 * 1024 * 1024; // 4 MiB

pub const SCREEN_FRAME_MAGIC: &[u8; 4] = b"SKSC";
pub const SCREEN_FRAME_HEADER_LEN: usize = 18;
pub const AUDIO_FRAME_MAGIC: &[u8; 4] = b"SKAU";
pub const AUDIO_FRAME_HEADER_LEN: usize = 16;
pub const AUDIO_CODEC_IMA_ADPCM: u8 = 1;
pub const E2EE_FRAME_MAGIC: &[u8; 4] = b"SKEN";
pub const E2EE_FRAME_HEADER_LEN: usize = 17;
pub const E2EE_INNER_JSON: u8 = 1;
pub const E2EE_INNER_FILE_CHUNK: u8 = 2;
pub const E2EE_INNER_SKSC: u8 = 3;
pub const E2EE_INNER_SKAU: u8 = 4;
pub const E2EE_PROTO_ALG: &str = "aes-256-gcm-v1";
pub const SCREEN_CODEC_JPEG: u8 = 1;
pub const SCREEN_CODEC_H264: u8 = 2;
pub const SCREEN_SOURCE_WINDOWS: u8 = 1;
pub const SCREEN_FRAME_MAX_BYTES: usize = 8 * 1024 * 1024;
pub const LONG_PRESS_DEFAULT_MS: i64 = 750;
pub const BT_FILE_CHUNK_BYTES: usize = 32_768;
pub const BT_MAX_VIDEO_BITRATE_KBPS: u32 = 800;
pub const BT_MAX_VIDEO_FPS: u8 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenQualityPreset {
    Auto,
    Fast,
    Balanced,
    Sharp,
}

impl ScreenQualityPreset {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => crate::i18n::tr("Otomatik", "Auto"),
            Self::Fast => crate::i18n::tr("Hızlı (720p)", "Fast (720p)"),
            Self::Balanced => crate::i18n::tr("Dengeli", "Balanced"),
            Self::Sharp => crate::i18n::tr("Net (Full HD)", "Sharp (Full HD)"),
        }
    }

    pub fn preset_key(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Fast => "fast",
            Self::Balanced => "balanced",
            Self::Sharp => "sharp",
        }
    }

    pub fn pc_max_width(self) -> u16 {
        match self {
            Self::Fast => 1280,
            Self::Auto | Self::Balanced => 1600,
            Self::Sharp => 1920,
        }
    }

    pub fn phone_max_width(self) -> u16 {
        match self {
            Self::Fast => 720,
            Self::Auto | Self::Balanced => 900,
            Self::Sharp => 1080,
        }
    }

    pub fn quality(self) -> u8 {
        match self {
            Self::Fast => 70,
            Self::Auto | Self::Balanced => 76,
            Self::Sharp => 82,
        }
    }

    pub fn bitrate_kbps(self) -> u32 {
        match self {
            Self::Fast => 4500,
            Self::Auto | Self::Balanced => 7000,
            Self::Sharp => 10_000,
        }
    }

    pub fn fps(self) -> u8 {
        match self {
            Self::Auto | Self::Fast | Self::Balanced | Self::Sharp => 60,
        }
    }

    pub fn jpeg_fps(self) -> u8 {
        match self {
            Self::Fast | Self::Auto | Self::Balanced => 30,
            Self::Sharp => 24,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct WifiLinkInfo {
    pub wifi_band: Option<String>,
    pub link_speed_mbps: Option<u32>,
    pub wifi_standard: Option<String>,
    pub rtt_ms: Option<u32>,
}

pub fn initial_bitrate_for_link(link: &WifiLinkInfo) -> u32 {
    let std_str = link.wifi_standard.as_deref().unwrap_or("");
    if std_str.starts_with("usb") {
        return 14_000;
    }
    if std_str == "bt" {
        return BT_MAX_VIDEO_BITRATE_KBPS;
    }
    let band = link.wifi_band.as_deref().unwrap_or("unknown");
    let speed = link.link_speed_mbps.unwrap_or(0);
    if band == "2.4ghz" || (speed > 0 && speed <= 150) {
        3500
    } else if band == "5ghz" || band == "6ghz" || speed >= 400 {
        9000
    } else {
        6000
    }
}

/// Priority rank for multi-transport session selection (`usb > lan > p2p > bt`).
pub fn transport_rank(transport: &str) -> u8 {
    match transport {
        "usb" => 4,
        "lan" => 3,
        "p2p" => 2,
        "bt" => 1,
        _ => 0,
    }
}

/// Computes next AIMD H.264 target bitrate (kbps) from transport standard, Wi-Fi band, link speed, RTT and queue congestion.
pub fn aimd_bitrate_step(
    current_kbps: u32,
    wifi_band: Option<&str>,
    link_speed_mbps: Option<u32>,
    wifi_standard: Option<&str>,
    rtt_ms: Option<u32>,
    queue_backed_up: bool,
) -> u32 {
    let std_str = wifi_standard.unwrap_or("");
    let band = wifi_band.unwrap_or("unknown");
    let speed = link_speed_mbps.unwrap_or(0);
    let (min_kbps, max_kbps) = if std_str.starts_with("usb") {
        (8000u32, 20_000u32)
    } else if std_str == "bt" {
        (300u32, BT_MAX_VIDEO_BITRATE_KBPS)
    } else if band == "2.4ghz" || (speed > 0 && speed <= 150) {
        (2500u32, 4500u32)
    } else if band == "5ghz" || band == "6ghz" || speed >= 400 {
        (4500u32, 12_000u32)
    } else {
        (2500u32, 9000u32)
    };

    let rtt = rtt_ms.unwrap_or(20);
    if queue_backed_up || rtt > 40 {
        ((current_kbps as f32 * 0.80).round() as u32).clamp(min_kbps, max_kbps)
    } else if rtt < 15 {
        let step = if std_str.starts_with("usb") {
            1000
        } else if std_str == "bt" {
            100
        } else {
            500
        };
        current_kbps.saturating_add(step).clamp(min_kbps, max_kbps)
    } else {
        current_kbps.clamp(min_kbps, max_kbps)
    }
}

pub fn now_epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn normalize_color(raw: &str) -> &'static str {
    match raw {
        "sand" => "sand",
        "sage" => "sage",
        "slate" => "slate",
        "amber" => "amber",
        "rose" => "rose",
        _ => "default",
    }
}

pub fn infer_clipboard_kind(content: &str) -> &'static str {
    let trimmed = content.trim();
    let lower = trimmed.to_ascii_lowercase();
    if (lower.starts_with("http://") || lower.starts_with("https://"))
        && !trimmed.chars().any(char::is_whitespace)
    {
        "url"
    } else {
        "text"
    }
}

pub fn normalize_clipboard_kind(raw: &str, content: &str) -> &'static str {
    match raw {
        "image" => "image",
        "url" => "url",
        "text" => "text",
        _ => infer_clipboard_kind(content),
    }
}

pub fn clipboard_image_sha256_key(width: usize, height: usize, rgba: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update((width as u64).to_be_bytes());
    hasher.update((height as u64).to_be_bytes());
    hasher.update(rgba);
    hex::encode(hasher.finalize())
}

pub fn encode_rgba_clipboard_image(
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Result<(String, String, u32, u32, Vec<u8>), String> {
    let img_buf = RgbaImage::from_raw(width, height, rgba.to_vec())
        .ok_or_else(|| "Geçersiz RGBA görsel tamponu".to_string())?;
    let mut dyn_img = DynamicImage::ImageRgba8(img_buf);

    for attempt in 0..4 {
        let mut png_bytes = Vec::new();
        dyn_img
            .write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png)
            .map_err(|e| format!("PNG kodlama hatası: {e}"))?;
        if png_bytes.len() <= CLIPBOARD_IMAGE_MAX_BYTES {
            let b64 = BASE64_STD.encode(&png_bytes);
            return Ok((
                "image/png".to_string(),
                b64,
                dyn_img.width(),
                dyn_img.height(),
                png_bytes,
            ));
        }
        if attempt == 2 {
            // Try JPEG encoding before final downscale
            let mut jpg_bytes = Vec::new();
            let rgb = dyn_img.to_rgb8();
            DynamicImage::ImageRgb8(rgb)
                .write_to(&mut Cursor::new(&mut jpg_bytes), ImageFormat::Jpeg)
                .map_err(|e| format!("JPEG kodlama hatası: {e}"))?;
            if jpg_bytes.len() <= CLIPBOARD_IMAGE_MAX_BYTES {
                let b64 = BASE64_STD.encode(&jpg_bytes);
                return Ok((
                    "image/jpeg".to_string(),
                    b64,
                    dyn_img.width(),
                    dyn_img.height(),
                    jpg_bytes,
                ));
            }
        }
        let nw = (dyn_img.width() * 3 / 4).max(320);
        let nh = (dyn_img.height() * 3 / 4).max(240);
        dyn_img = dyn_img.thumbnail(nw, nh);
    }

    Err("Görsel 4 MiB sınırına sığdırılamadı".to_string())
}

/// Encodes an RGBA clipboard image directly as JPEG (used on low-bandwidth Bluetooth transport).
pub fn encode_rgba_clipboard_image_jpeg(
    width: u32,
    height: u32,
    rgba: &[u8],
    quality: u8,
) -> Result<(String, String, u32, u32, Vec<u8>), String> {
    let img_buf = RgbaImage::from_raw(width, height, rgba.to_vec())
        .ok_or_else(|| "Geçersiz RGBA görsel tamponu".to_string())?;
    let mut dyn_img = DynamicImage::ImageRgba8(img_buf);
    if dyn_img.width() > 1280 || dyn_img.height() > 1280 {
        dyn_img = dyn_img.thumbnail(1280, 1280);
    }
    let rgb = dyn_img.to_rgb8();
    let out_w = rgb.width().min(u16::MAX as u32) as u16;
    let out_h = rgb.height().min(u16::MAX as u32) as u16;
    let mut jpg_bytes = Vec::with_capacity(64 * 1024);
    let mut enc = FastJpegEncoder::new(&mut jpg_bytes, quality.clamp(35, 95));
    enc.set_sampling_factor(SamplingFactor::R_4_2_0);
    enc.encode(rgb.as_raw(), out_w, out_h, JpegColorType::Rgb)
        .map_err(|e| format!("Pano JPEG kodlama hatası: {e}"))?;
    let b64 = BASE64_STD.encode(&jpg_bytes);
    Ok((
        "image/jpeg".to_string(),
        b64,
        dyn_img.width(),
        dyn_img.height(),
        jpg_bytes,
    ))
}

pub type DecodedClipboardImage = (u32, u32, Vec<u8>, Vec<u8>, &'static str);

pub fn decode_clipboard_image_base64(b64: &str) -> Result<DecodedClipboardImage, String> {
    let raw = BASE64_STD
        .decode(b64.trim())
        .map_err(|e| format!("Geçersiz base64 görsel: {e}"))?;
    if raw.len() > CLIPBOARD_IMAGE_MAX_BYTES {
        return Err(format!(
            "Görsel 4 MiB sınırını aşıyor: {} byte",
            raw.len()
        ));
    }
    let fmt = image::guess_format(&raw)
        .map_err(|e| format!("Desteklenmeyen görsel biçimi: {e}"))?;
    let mime = match fmt {
        ImageFormat::Png => "image/png",
        ImageFormat::Jpeg => "image/jpeg",
        _ => return Err("Yalnızca PNG veya JPEG pano görselleri desteklenir".to_string()),
    };
    let decoded = image::load_from_memory_with_format(&raw, fmt)
        .map_err(|e| format!("Görsel çözümlenemedi: {e}"))?;
    let rgba = decoded.to_rgba8();
    let (w, h) = rgba.dimensions();
    Ok((w, h, rgba.into_raw(), raw, mime))
}

pub fn sanitize_file_name(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or(raw).trim();
    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('.').trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        return "dosya.bin".to_string();
    }
    let stem = trimmed.split('.').next().unwrap_or("");
    let is_reserved = matches!(
        stem.to_ascii_uppercase().as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    );
    if is_reserved {
        format!("_{trimmed}")
    } else {
        trimmed.to_string()
    }
}

pub fn guess_mime_type(file_name: &str) -> String {
    let ext = file_name
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "txt" | "md" | "log" => "text/plain",
        "json" => "application/json",
        "zip" => "application/zip",
        "mp4" => "video/mp4",
        "mp3" => "audio/mpeg",
        "apk" => "application/vnd.android.package-archive",
        _ => "application/octet-stream",
    }
    .to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NoteCard {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default)]
    pub pinned: bool,
    pub updated_at: i64,
    pub lamport: u64,
    pub updated_by: String,
    #[serde(default)]
    pub deleted: bool,
}

fn default_color() -> String {
    "default".to_string()
}

impl NoteCard {
    pub fn normalize(mut self) -> Self {
        self.color = normalize_color(&self.color).to_string();
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ClipboardItem {
    pub id: String,
    pub content: String,
    #[serde(default = "default_clipboard_kind")]
    pub kind: String,
    pub created_at: i64,
    pub source_device_id: String,
    pub source_device_name: String,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mime_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_base64: Option<String>,
}

fn default_clipboard_kind() -> String {
    "text".to_string()
}

impl ClipboardItem {
    pub fn normalize(mut self) -> Self {
        self.kind = normalize_clipboard_kind(&self.kind, &self.content).to_string();
        if self.kind != "image" {
            self.mime_type = None;
            self.image_width = None;
            self.image_height = None;
            self.image_base64 = None;
        }
        self
    }

    pub fn without_base64(&self) -> Self {
        let mut copy = self.clone();
        copy.image_base64 = None;
        copy
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UdpBeacon {
    pub proto: String,
    pub device_id: String,
    pub device_name: String,
    pub platform: String,
    pub ws_port: u16,
    pub note_count: usize,
    pub ts: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transport_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KnownEntry {
    pub lamport: u64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WsMessage {
    Hello {
        device_id: String,
        device_name: String,
        platform: String,
        proto: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pair_token: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        wifi_band: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        link_speed_mbps: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        wifi_standard: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rtt_ms: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        e2ee: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        e2ee_nonce: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        transport: Option<String>,
    },
    PairStatus {
        status: String,
        device_id: String,
        device_name: String,
    },
    PairChallenge {
        challenge_id: String,
        device_id: String,
        device_name: String,
        platform: String,
        options: [u8; 3],
        expires_at: i64,
        ttl_ms: i64,
    },
    PairResponse {
        challenge_id: String,
        action: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        number: Option<u8>,
    },
    PairResult {
        challenge_id: String,
        status: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pair_token: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        device_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        device_name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
    SyncRequest {
        #[serde(default)]
        known: HashMap<String, KnownEntry>,
    },
    SyncState {
        #[serde(default)]
        notes: Vec<NoteCard>,
    },
    NoteUpsert {
        note: NoteCard,
    },
    NoteDelete {
        id: String,
        lamport: u64,
        updated_at: i64,
        updated_by: String,
    },
    ClipboardPush {
        item: ClipboardItem,
    },
    ClipboardSyncRequest {
        #[serde(default)]
        known_ids: Vec<String>,
    },
    ClipboardHistory {
        #[serde(default)]
        items: Vec<ClipboardItem>,
    },
    ClipboardDelete {
        id: String,
    },
    FileOffer {
        transfer_id: String,
        file_name: String,
        file_size: u64,
        mime_type: String,
        sha256: String,
        sender_device_id: String,
        sender_device_name: String,
        created_at: i64,
    },
    FileAccept {
        transfer_id: String,
    },
    FileReject {
        transfer_id: String,
        #[serde(default)]
        reason: String,
    },
    FileComplete {
        transfer_id: String,
    },
    FileAck {
        transfer_id: String,
        status: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        saved_path: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
    FileCancel {
        transfer_id: String,
    },
    ScreenStart {
        direction: String,
        #[serde(default = "default_screen_fps")]
        fps: u8,
        #[serde(default = "default_screen_max_width")]
        max_width: u16,
        #[serde(default = "default_screen_quality")]
        quality: u8,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        codec: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bitrate_kbps: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        preset: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source_mode: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        monitor_name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        keep_screen_on: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        force_landscape: Option<bool>,
    },
    ScreenKeyframe {},
    ScreenStop {
        #[serde(default)]
        reason: String,
    },
    ScreenStatus {
        active: bool,
        #[serde(default)]
        direction: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        width: Option<u16>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        height: Option<u16>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fps: Option<u8>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        codec: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bitrate_kbps: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        wifi_band: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        link_speed_mbps: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        wifi_standard: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rtt_ms: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        message: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source_mode: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        monitor_name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        keep_screen_on: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        force_landscape: Option<bool>,
    },
    LinkPing {
        ts_ms: u64,
    },
    LinkPong {
        ts_ms: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        wifi_band: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        link_speed_mbps: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        wifi_standard: Option<String>,
    },
    RemoteInput {
        target: String,
        action: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        x: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        y: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        x2: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        y2: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        duration_ms: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        delta_y: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
    },
    AudioControl {
        enabled: bool,
    },
    Ping {
        ts: i64,
    },
    Pong {
        ts: i64,
    },
}

fn default_screen_fps() -> u8 {
    60
}

fn default_screen_max_width() -> u16 {
    1600
}

fn default_screen_quality() -> u8 {
    76
}

#[derive(Debug, Clone, PartialEq)]
pub struct RemoteInputEvent {
    pub target: String,
    pub action: String,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub x2: Option<f64>,
    pub y2: Option<f64>,
    pub duration_ms: Option<i64>,
    pub delta_y: Option<f64>,
    pub text: Option<String>,
}

impl RemoteInputEvent {
    pub fn phone_action(action: &str) -> Self {
        Self {
            target: "phone".to_string(),
            action: action.to_string(),
            x: None,
            y: None,
            x2: None,
            y2: None,
            duration_ms: None,
            delta_y: None,
            text: None,
        }
    }

    pub fn into_ws_message(self) -> WsMessage {
        WsMessage::RemoteInput {
            target: self.target,
            action: self.action,
            x: self.x,
            y: self.y,
            x2: self.x2,
            y2: self.y2,
            duration_ms: self.duration_ms,
            delta_y: self.delta_y,
            text: self.text,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenFrameHeader {
    pub codec: u8,
    pub source: u8,
    pub width: u16,
    pub height: u16,
    pub timestamp_ms: u64,
}

pub fn clamp_normalized_coord(v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureRect {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

/// Maps normalized `[0.0, 1.0]` coordinates inside `target_rect` (a monitor or window)
/// to `[0, 65535]` Windows virtual-desktop `SendInput` coordinates across `virtual_rect`.
pub fn map_norm_to_virtual_desktop(
    norm_x: f64,
    norm_y: f64,
    target_rect: CaptureRect,
    virtual_rect: CaptureRect,
) -> (i32, i32) {
    let nx = clamp_normalized_coord(norm_x);
    let ny = clamp_normalized_coord(norm_y);
    let px = target_rect.left as f64 + nx * (target_rect.width.max(1) as f64);
    let py = target_rect.top as f64 + ny * (target_rect.height.max(1) as f64);
    let vx = ((px - virtual_rect.left as f64) / (virtual_rect.width.max(1) as f64)).clamp(0.0, 1.0);
    let vy = ((py - virtual_rect.top as f64) / (virtual_rect.height.max(1) as f64)).clamp(0.0, 1.0);
    (
        (vx * 65535.0).round() as i32,
        (vy * 65535.0).round() as i32,
    )
}

pub fn is_screen_frame(frame: &[u8]) -> bool {
    frame.len() >= SCREEN_FRAME_HEADER_LEN && &frame[0..4] == SCREEN_FRAME_MAGIC
}

pub fn encode_screen_frame(
    codec: u8,
    source: u8,
    width: u16,
    height: u16,
    timestamp_ms: u64,
    jpeg_bytes: &[u8],
) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 {
        return Err("Ekran karesi boyutları sıfır olamaz".to_string());
    }
    if jpeg_bytes.is_empty() {
        return Err("Ekran karesi JPEG yükü boş olamaz".to_string());
    }
    if jpeg_bytes.len() > SCREEN_FRAME_MAX_BYTES {
        return Err(format!(
            "Ekran karesi {} byte sınırını aştı: {}",
            SCREEN_FRAME_MAX_BYTES,
            jpeg_bytes.len()
        ));
    }
    let mut buf = Vec::with_capacity(SCREEN_FRAME_HEADER_LEN + jpeg_bytes.len());
    buf.extend_from_slice(SCREEN_FRAME_MAGIC);
    buf.push(codec);
    buf.push(source);
    buf.extend_from_slice(&width.to_be_bytes());
    buf.extend_from_slice(&height.to_be_bytes());
    buf.extend_from_slice(&timestamp_ms.to_be_bytes());
    buf.extend_from_slice(jpeg_bytes);
    Ok(buf)
}

pub fn decode_screen_frame(frame: &[u8]) -> Result<(ScreenFrameHeader, &[u8]), String> {
    if frame.len() < SCREEN_FRAME_HEADER_LEN {
        return Err(format!(
            "Ekran karesi başlığı çok kısa: {} byte",
            frame.len()
        ));
    }
    if &frame[0..4] != SCREEN_FRAME_MAGIC {
        return Err("Geçersiz SKSC sihirli başlığı".to_string());
    }
    let codec = frame[4];
    let source = frame[5];
    let width = u16::from_be_bytes([frame[6], frame[7]]);
    let height = u16::from_be_bytes([frame[8], frame[9]]);
    let mut ts_bytes = [0u8; 8];
    ts_bytes.copy_from_slice(&frame[10..18]);
    let timestamp_ms = u64::from_be_bytes(ts_bytes);
    let payload = &frame[18..];
    if width == 0 || height == 0 || payload.is_empty() {
        return Err("Boş veya geçersiz SKSC ekran karesi".to_string());
    }
    Ok((
        ScreenFrameHeader {
            codec,
            source,
            width,
            height,
            timestamp_ms,
        },
        payload,
    ))
}

/// Fast sampled FNV-1a hash over BGRA pixel buffer (every `pixel_stride`-th pixel)
/// for skipping idle screen captures before RGB conversion or JPEG encoding.
pub fn fnv1a_sampled_bgra(bgra: &[u8], width: u32, height: u32, pixel_stride: usize) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in width.to_le_bytes().into_iter().chain(height.to_le_bytes()) {
        h ^= b as u64;
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    let step = pixel_stride.max(1) * 4;
    let mut i = 0usize;
    while i + 2 < bgra.len() {
        h ^= bgra[i] as u64;
        h = h.wrapping_mul(0x1000_0000_01b3);
        h ^= bgra[i + 1] as u64;
        h = h.wrapping_mul(0x1000_0000_01b3);
        h ^= bgra[i + 2] as u64;
        h = h.wrapping_mul(0x1000_0000_01b3);
        i += step;
    }
    h
}

/// Mixes mouse cursor visibility and virtual-desktop position into the sampled frame hash
/// so pure cursor movement on an otherwise idle screen immediately triggers a fresh frame.
pub fn mix_cursor_into_frame_hash(mut hash: u64, visible: bool, x: i32, y: i32) -> u64 {
    hash ^= if visible { 1u64 } else { 0u64 };
    hash = hash.wrapping_mul(0x1000_0000_01b3);
    for b in x.to_le_bytes().into_iter().chain(y.to_le_bytes()) {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x1000_0000_01b3);
    }
    hash
}

fn downscale_rgb_bilinear(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    let mut dst = vec![0u8; (dw as usize) * (dh as usize) * 3];
    let sw_stride = (sw as usize) * 3;
    // Precompute horizontal 16.16 fixed-point coordinates once so the inner loop has no divisions.
    let mut x_map = Vec::with_capacity(dw as usize);
    let max_sx = sw.saturating_sub(1);
    for dx in 0..dw {
        let fx = if dw > 1 && sw > 1 {
            ((dx as u64) * ((sw - 1) as u64) * 65536) / ((dw - 1) as u64)
        } else {
            0
        };
        let x0 = ((fx >> 16) as u32).min(max_sx) as usize;
        let x1 = ((x0 as u32) + 1).min(max_sx) as usize;
        let wx = (fx & 0xFFFF) as u32;
        x_map.push((x0 * 3, x1 * 3, 65536 - wx, wx));
    }

    let max_sy = sh.saturating_sub(1);
    for dy in 0..dh {
        let fy = if dh > 1 && sh > 1 {
            ((dy as u64) * ((sh - 1) as u64) * 65536) / ((dh - 1) as u64)
        } else {
            0
        };
        let y0 = ((fy >> 16) as u32).min(max_sy) as usize;
        let y1 = ((y0 as u32) + 1).min(max_sy) as usize;
        let wy = ((fy & 0xFFFF) >> 8) as u32;
        let inv_wy = 256 - wy;
        let row0 = y0 * sw_stride;
        let row1 = y1 * sw_stride;
        let out_row = (dy as usize) * (dw as usize) * 3;

        for (dx, &(x0_off, x1_off, inv_wx, wx)) in x_map.iter().enumerate() {
            let i00 = row0 + x0_off;
            let i10 = row0 + x1_off;
            let i01 = row1 + x0_off;
            let i11 = row1 + x1_off;
            let w00 = (inv_wx >> 8) * inv_wy;
            let w10 = (wx >> 8) * inv_wy;
            let w01 = (inv_wx >> 8) * wy;
            let w11 = (wx >> 8) * wy;
            let o = out_row + dx * 3;
            for c in 0..3 {
                let val = (src[i00 + c] as u32) * w00
                    + (src[i10 + c] as u32) * w10
                    + (src[i01 + c] as u32) * w01
                    + (src[i11 + c] as u32) * w11;
                dst[o + c] = (val >> 16) as u8;
            }
        }
    }
    dst
}

pub fn encode_rgb_screen_jpeg(
    width: u32,
    height: u32,
    rgb: &[u8],
    max_width: u16,
    quality: u8,
) -> Result<(u16, u16, Vec<u8>), String> {
    let expected_len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|p| p.checked_mul(3))
        .ok_or_else(|| "Geçersiz RGB ekran boyutu".to_string())?;
    if width == 0 || height == 0 || rgb.len() != expected_len {
        return Err("Geçersiz RGB ekran tamponu".to_string());
    }
    let target_max_w = max_width.clamp(320, 1920) as u32;
    let q = quality.clamp(20, 95);
    let mut jpeg = Vec::with_capacity(64 * 1024);

    if width <= target_max_w {
        let out_w = width.min(u16::MAX as u32) as u16;
        let out_h = height.min(u16::MAX as u32) as u16;
        let mut encoder = FastJpegEncoder::new(&mut jpeg, q);
        encoder.set_sampling_factor(SamplingFactor::R_4_2_0);
        encoder
            .encode(rgb, out_w, out_h, JpegColorType::Rgb)
            .map_err(|e| format!("Ekran JPEG kodlama hatası: {e}"))?;
        return Ok((out_w, out_h, jpeg));
    }

    let new_h = ((height as u64 * target_max_w as u64) / width as u64).max(1) as u32;
    let scaled = downscale_rgb_bilinear(rgb, width, height, target_max_w, new_h);
    let out_w = target_max_w.min(u16::MAX as u32) as u16;
    let out_h = new_h.min(u16::MAX as u32) as u16;
    let mut encoder = FastJpegEncoder::new(&mut jpeg, q);
    encoder.set_sampling_factor(SamplingFactor::R_4_2_0);
    encoder
        .encode(&scaled, out_w, out_h, JpegColorType::Rgb)
        .map_err(|e| format!("Ekran JPEG kodlama hatası: {e}"))?;
    Ok((out_w, out_h, jpeg))
}

pub fn decode_screen_jpeg_to_rgba(jpeg_bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut decoder = JpegDecoder::new_with_options(jpeg_bytes, options);
    let rgba = decoder
        .decode()
        .map_err(|e| format!("Ekran JPEG çözümlenemedi: {e:?}"))?;
    let (w, h) = decoder
        .dimensions()
        .ok_or_else(|| "Ekran JPEG boyutları okunamadı".to_string())?;
    Ok((w as u32, h as u32, rgba))
}

/// Encodes a binary WebSocket file chunk frame:
/// `[16B transfer_id UUID big-endian][8B offset u64 big-endian][payload (<= 256 KiB)]`.
pub fn encode_file_chunk(
    transfer_id: Uuid,
    offset: u64,
    payload: &[u8],
) -> Result<Vec<u8>, String> {
    if payload.len() > FILE_CHUNK_MAX_BYTES {
        return Err(format!(
            "Dosya parçası 256 KiB sınırını aştı: {} byte",
            payload.len()
        ));
    }
    let mut buf = Vec::with_capacity(FILE_BINARY_HEADER_LEN + payload.len());
    buf.extend_from_slice(transfer_id.as_bytes());
    buf.extend_from_slice(&offset.to_be_bytes());
    buf.extend_from_slice(payload);
    Ok(buf)
}

/// Decodes a binary WebSocket file chunk frame into `(transfer_id, offset, payload)`.
pub fn decode_file_chunk(frame: &[u8]) -> Result<(Uuid, u64, &[u8]), String> {
    if frame.len() < FILE_BINARY_HEADER_LEN {
        return Err(format!(
            "Geçersiz binary dosya çerçevesi uzunluğu: {}",
            frame.len()
        ));
    }
    if frame.len() > FILE_BINARY_HEADER_LEN + FILE_CHUNK_MAX_BYTES {
        return Err(format!(
            "Dosya çerçevesi 256 KiB + header sınırını aştı: {}",
            frame.len()
        ));
    }
    let uuid = Uuid::from_slice(&frame[0..16])
        .map_err(|e| format!("Geçersiz transfer_id UUID byte: {e}"))?;
    let mut off_bytes = [0u8; 8];
    off_bytes.copy_from_slice(&frame[16..24]);
    let offset = u64::from_be_bytes(off_bytes);
    Ok((uuid, offset, &frame[24..]))
}

/// Deterministic LWW conflict resolution:
/// Incoming wins iff `(remote.lamport, remote.updated_at, remote.updated_by) > (local.lamport, local.updated_at, local.updated_by)`.
pub fn lww_incoming_wins(incoming: &NoteCard, local: &NoteCard) -> bool {
    (
        incoming.lamport,
        incoming.updated_at,
        incoming.updated_by.as_str(),
    ) > (local.lamport, local.updated_at, local.updated_by.as_str())
}

#[derive(Debug, Clone)]
pub struct GeneratedChallenge {
    pub challenge_id: String,
    pub options: [u8; 3],
    pub correct_number: u8,
    pub expires_at: i64,
    pub ttl_ms: i64,
}

/// Generates 3 distinct random 2-digit numbers (`10..=99`) and selects one as the target.
pub fn generate_pairing_challenge(ttl_ms: i64) -> GeneratedChallenge {
    let mut pool: Vec<u8> = (10..=99).collect();
    pool.shuffle(&mut OsRng);
    let options = [pool[0], pool[1], pool[2]];
    let mut idx_pool = [0usize, 1, 2];
    idx_pool.shuffle(&mut OsRng);
    let correct_number = options[idx_pool[0]];
    GeneratedChallenge {
        challenge_id: Uuid::new_v4().to_string(),
        options,
        correct_number,
        expires_at: now_epoch_ms() + ttl_ms,
        ttl_ms,
    }
}

/// Generates a 32-byte cryptographically random lowercase hex token (64 characters).
pub fn generate_pair_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v17_wifi_adaptive_protocol_and_aimd_tests() {
        crate::i18n::set_lang(crate::i18n::AppLang::Tr);
        assert_eq!(ScreenQualityPreset::Auto.preset_key(), "auto");
        assert_eq!(ScreenQualityPreset::Auto.label(), "Otomatik");
        assert_eq!(ScreenQualityPreset::Auto.fps(), 60);

        let link_24 = WifiLinkInfo {
            wifi_band: Some("2.4ghz".to_string()),
            link_speed_mbps: Some(72),
            wifi_standard: Some("wifi4".to_string()),
            rtt_ms: Some(18),
        };
        assert_eq!(initial_bitrate_for_link(&link_24), 3500);
        // 2.4 GHz congestion drop & ceiling clamp
        assert_eq!(
            aimd_bitrate_step(4000, Some("2.4ghz"), Some(72), Some("wifi4"), Some(55), false),
            3200
        );
        assert_eq!(
            aimd_bitrate_step(4500, Some("2.4ghz"), Some(72), Some("wifi4"), Some(10), false),
            4500
        );

        let link_5 = WifiLinkInfo {
            wifi_band: Some("5ghz".to_string()),
            link_speed_mbps: Some(866),
            wifi_standard: Some("wifi6".to_string()),
            rtt_ms: Some(6),
        };
        assert_eq!(initial_bitrate_for_link(&link_5), 9000);
        assert_eq!(
            aimd_bitrate_step(9000, Some("5ghz"), Some(866), Some("wifi6"), Some(6), false),
            9500
        );
        assert_eq!(
            aimd_bitrate_step(8000, Some("5ghz"), Some(866), Some("wifi6"), Some(8), true),
            6400
        );
        assert_eq!(
            aimd_bitrate_step(5000, Some("5ghz"), Some(866), Some("wifi6"), Some(50), true),
            4500
        );

        let link_unk = WifiLinkInfo::default();
        assert_eq!(initial_bitrate_for_link(&link_unk), 6000);
        assert_eq!(aimd_bitrate_step(9000, None, None, None, Some(5), false), 9000);
        assert_eq!(aimd_bitrate_step(2600, None, None, None, Some(55), true), 2500);

        // USB & Bluetooth AIMD profiles
        let link_usb = WifiLinkInfo {
            wifi_band: None,
            link_speed_mbps: Some(480),
            wifi_standard: Some("usb".to_string()),
            rtt_ms: Some(1),
        };
        assert_eq!(initial_bitrate_for_link(&link_usb), 14_000);
        assert_eq!(
            aimd_bitrate_step(19_500, None, Some(480), Some("usb_ncm"), Some(1), false),
            20_000
        );
        assert_eq!(
            aimd_bitrate_step(9_000, None, Some(480), Some("usb"), Some(50), true),
            8_000
        );
        let link_bt = WifiLinkInfo {
            wifi_band: None,
            link_speed_mbps: None,
            wifi_standard: Some("bt".to_string()),
            rtt_ms: Some(14),
        };
        assert_eq!(initial_bitrate_for_link(&link_bt), 800);
        assert_eq!(
            aimd_bitrate_step(750, None, None, Some("bt"), Some(10), false),
            800
        );
        assert_eq!(
            aimd_bitrate_step(350, None, None, Some("bt"), Some(60), true),
            300
        );

        // Windows reserved device file names must be prefixed safely
        assert_eq!(sanitize_file_name("CON"), "_CON");
        assert_eq!(sanitize_file_name("nul.txt"), "_nul.txt");
        assert_eq!(sanitize_file_name("COM1.log"), "_COM1.log");
        assert_eq!(sanitize_file_name("LPT9"), "_LPT9");
        assert_eq!(sanitize_file_name("../../rapor?.pdf"), "rapor_.pdf");

        let msgs = vec![
            WsMessage::Hello {
                device_id: "pc-1".to_string(),
                device_name: "PC".to_string(),
                platform: "windows".to_string(),
                proto: PROTO_VERSION.to_string(),
                pair_token: None,
                wifi_band: Some("5ghz".to_string()),
                link_speed_mbps: Some(866),
                wifi_standard: Some("wifi6".to_string()),
                rtt_ms: Some(6),
                e2ee: Some(E2EE_PROTO_ALG.to_string()),
                e2ee_nonce: Some("0123456789abcdef0123456789abcdef".to_string()),
                transport: Some("lan".to_string()),
            },
            WsMessage::AudioControl { enabled: true },
            WsMessage::LinkPing { ts_ms: 123456789 },
            WsMessage::LinkPong {
                ts_ms: 123456789,
                wifi_band: Some("5ghz".to_string()),
                link_speed_mbps: Some(866),
                wifi_standard: Some("wifi6".to_string()),
            },
        ];
        for m in msgs {
            let txt = serde_json::to_string(&m).unwrap();
            let round: WsMessage = serde_json::from_str(&txt).unwrap();
            assert_eq!(round, m);
        }

        assert!(transport_rank("usb") > transport_rank("lan"));
        assert!(transport_rank("lan") > transport_rank("p2p"));
        assert!(transport_rank("p2p") > transport_rank("bt"));
        assert_eq!(transport_rank("unknown"), 0);
    }
}
