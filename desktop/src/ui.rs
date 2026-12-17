use crate::i18n::{self, is_en, tr};
use crate::network::{
    ConnectedPeerView, DiscoveredPeerView, PairedDeviceView, SecondDisplaySource, SyncEngine,
    TransferView, UiEvent,
};
use crate::p2p::{SuitabilityReport, SuitabilityStatus};
use crate::protocol::{
    clipboard_image_sha256_key, decode_clipboard_image_base64, now_epoch_ms, transport_rank,
    ClipboardItem, NoteCard, RemoteInputEvent, ScreenQualityPreset, BT_MAX_VIDEO_BITRATE_KBPS,
    BT_MAX_VIDEO_FPS, LONG_PRESS_DEFAULT_MS,
};
use crate::screen::{
    apply_smooth_edge_crossing, list_capturable_windows, list_monitors, list_window_thumbnails,
    monitors_are_extended, restore_window_if_minimized, set_monitor_resolution,
    set_smooth_edge_auto_enabled, switch_display_extend, MonitorInfo, WindowInfo, WindowThumbnail,
};
use crate::service::{
    launch_elevated_service_action, query_service_status_safe, ServiceInstallStatus,
};
use crate::store::AppTheme;
use arboard::{Clipboard, ImageData};
use eframe::egui;
use egui::{
    Align, Color32, ColorImage, FontData, FontDefinitions, FontFamily, FontId, Frame, Margin, Pos2,
    Rect, RichText, Rounding, Sense, Stroke, TextureHandle, TextureOptions, Vec2,
};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};
use tokio::runtime::Handle as TokioHandle;
use tokio::sync::mpsc;

// Semantic color palette supporting Warm Obsidian (Dark, default) and Warm Paper (Light).
#[derive(Clone, Copy)]
pub struct ThemePalette {
    pub is_dark: bool,
    pub canvas_bg: Color32,
    pub surface_elevated: Color32,
    pub surface_recessed: Color32,
    pub surface_muted: Color32,
    pub surface_hover: Color32,
    pub ink_primary: Color32,
    pub ink_body: Color32,
    pub ink_muted: Color32,
    pub border_whisper: Color32,
    pub border_focused: Color32,
    pub on_accent: Color32,
    pub chip_active_bg: Color32,
    pub chip_active_fg: Color32,
    pub stage_dark: Color32,
    pub on_stage_muted: Color32,
    pub pinned_fill: Color32,
    pub pinned_border: Color32,
    pub modal_backdrop: Color32,
    pub window_picker_backdrop: Color32,
    pub terracotta: Color32,
    pub terracotta_hover: Color32,
    pub terracotta_wash: Color32,
    pub terracotta_border: Color32,
    pub emerald: Color32,
    pub emerald_wash: Color32,
    pub emerald_border: Color32,
    pub emerald_toast_border: Color32,
    pub amber: Color32,
    pub amber_wash: Color32,
    pub amber_border: Color32,
    pub crimson: Color32,
    pub crimson_wash: Color32,
    pub crimson_border: Color32,
    pub crimson_toast_border: Color32,
    pub slate_wash: Color32,
    pub slate_ink: Color32,
    pub slate_border: Color32,
}

impl ThemePalette {
    pub fn for_theme(theme: AppTheme) -> Self {
        match theme {
            AppTheme::Dark => Self::dark(),
            AppTheme::Light => Self::light(),
        }
    }

    pub fn dark() -> Self {
        Self {
            is_dark: true,
            canvas_bg: Color32::from_rgb(0x12, 0x12, 0x14),        // #121214 Warm Obsidian
            surface_elevated: Color32::from_rgb(0x1B, 0x1B, 0x1F), // #1B1B1F Elevated Charcoal
            surface_recessed: Color32::from_rgb(0x24, 0x24, 0x29), // #242429 Recessed
            surface_muted: Color32::from_rgb(0x16, 0x16, 0x19),    // #161619 Secondary surface
            surface_hover: Color32::from_rgb(0x2D, 0x2D, 0x34),    // #2D2D34 Hover
            ink_primary: Color32::from_rgb(0xF4, 0xF3, 0xEF),      // #F4F3EF Primary Ink
            ink_body: Color32::from_rgb(0xC9, 0xC7, 0xC0),         // #C9C7C0 Body Ink
            ink_muted: Color32::from_rgb(0x94, 0x92, 0x8B),        // #94928B Muted Ink
            border_whisper: Color32::from_rgb(0x2C, 0x2C, 0x32),   // #2C2C32 Whisper
            border_focused: Color32::from_rgb(0x43, 0x43, 0x4C),   // #43434C Focused
            on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),        // #FFFFFF Always white
            chip_active_bg: Color32::from_rgb(0xF4, 0xF3, 0xEF),   // #F4F3EF Inverted active chip
            chip_active_fg: Color32::from_rgb(0x12, 0x12, 0x14),   // #121214 Ink on active chip
            stage_dark: Color32::from_rgb(0x0B, 0x0B, 0x0D),       // #0B0B0D Always-dark video stage
            on_stage_muted: Color32::from_rgb(0xD4, 0xD2, 0xCC),   // #D4D2CC Muted ink on dark stage
            pinned_fill: Color32::from_rgb(0x26, 0x21, 0x18),      // #262118 Warm dark sand
            pinned_border: Color32::from_rgb(0x47, 0x3C, 0x28),    // #473C28 Warm dark sand border
            modal_backdrop: Color32::from_rgba_unmultiplied(0, 0, 0, 175),
            window_picker_backdrop: Color32::from_rgba_unmultiplied(0, 0, 0, 200),
            terracotta: Color32::from_rgb(0xDF, 0x6D, 0x44),       // #DF6D44
            terracotta_hover: Color32::from_rgb(0xEC, 0x7C, 0x54), // #EC7C54
            terracotta_wash: Color32::from_rgb(0x2E, 0x1E, 0x19),  // #2E1E19
            terracotta_border: Color32::from_rgba_unmultiplied(0xDF, 0x6D, 0x44, 96),
            emerald: Color32::from_rgb(0x34, 0xC3, 0x8F),          // #34C38F
            emerald_wash: Color32::from_rgb(0x14, 0x2A, 0x22),     // #142A22
            emerald_border: Color32::from_rgba_unmultiplied(0x34, 0xC3, 0x8F, 88),
            emerald_toast_border: Color32::from_rgb(0x24, 0x59, 0x44),
            amber: Color32::from_rgb(0xE5, 0xA9, 0x3C),            // #E5A93C
            amber_wash: Color32::from_rgb(0x2B, 0x23, 0x14),       // #2B2314
            amber_border: Color32::from_rgba_unmultiplied(0xE5, 0xA9, 0x3C, 88),
            crimson: Color32::from_rgb(0xF0, 0x64, 0x64),          // #F06464
            crimson_wash: Color32::from_rgb(0x2E, 0x17, 0x19),     // #2E1719
            crimson_border: Color32::from_rgba_unmultiplied(0xF0, 0x64, 0x64, 88),
            crimson_toast_border: Color32::from_rgb(0x6E, 0x2A, 0x2D),
            slate_wash: Color32::from_rgb(0x18, 0x23, 0x32),       // #182332
            slate_ink: Color32::from_rgb(0x86, 0xB3, 0xE8),        // #86B3E8
            slate_border: Color32::from_rgba_unmultiplied(0x86, 0xB3, 0xE8, 76),
        }
    }

    pub fn light() -> Self {
        Self {
            is_dark: false,
            canvas_bg: Color32::from_rgb(0xF7, 0xF6, 0xF2),        // #F7F6F2 Warm Paper
            surface_elevated: Color32::from_rgb(0xFF, 0xFF, 0xFF), // #FFFFFF Pure Paper
            surface_recessed: Color32::from_rgb(0xEF, 0xEC, 0xE5), // #EFECE5 Recessed Stone
            surface_muted: Color32::from_rgb(0xFA, 0xF9, 0xF6),    // #FAF9F6 Muted Card
            surface_hover: Color32::from_rgb(0xE7, 0xE3, 0xDA),    // #E7E3DA Hover
            ink_primary: Color32::from_rgb(0x18, 0x18, 0x1B),      // #18181B Charcoal Ink
            ink_body: Color32::from_rgb(0x3F, 0x3F, 0x46),         // #3F3F46 Graphite Body
            ink_muted: Color32::from_rgb(0x71, 0x71, 0x7A),        // #71717A Muted Steel
            border_whisper: Color32::from_rgb(0xE4, 0xE2, 0xDC),   // #E4E2DC Whisper
            border_focused: Color32::from_rgb(0xC8, 0xC4, 0xBA),   // #C8C4BA Focused Stone
            on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),        // #FFFFFF Always white
            chip_active_bg: Color32::from_rgb(0x18, 0x18, 0x1B),   // #18181B Charcoal Ink
            chip_active_fg: Color32::from_rgb(0xFF, 0xFF, 0xFF),   // #FFFFFF Pure Paper
            stage_dark: Color32::from_rgb(0x18, 0x18, 0x1B),       // #18181B Always-dark video stage
            on_stage_muted: Color32::from_rgb(0xE4, 0xE2, 0xDC),   // #E4E2DC Muted ink on dark stage
            pinned_fill: Color32::from_rgb(0xFB, 0xF6, 0xEC),      // #FBF6EC Sand Fill
            pinned_border: Color32::from_rgb(0xEA, 0xE0, 0xCC),    // #EAE0CC Sand Border
            modal_backdrop: Color32::from_rgba_unmultiplied(24, 24, 27, 96),
            window_picker_backdrop: Color32::from_rgba_unmultiplied(24, 24, 27, 148),
            terracotta: Color32::from_rgb(0xC8, 0x5A, 0x32),       // #C85A32
            terracotta_hover: Color32::from_rgb(0xB2, 0x4D, 0x28), // #B24D28
            terracotta_wash: Color32::from_rgb(0xF9, 0xEB, 0xE5),  // #F9EBE5
            terracotta_border: Color32::from_rgba_unmultiplied(0xC8, 0x5A, 0x32, 77),
            emerald: Color32::from_rgb(0x1E, 0x7A, 0x55),          // #1E7A55
            emerald_wash: Color32::from_rgb(0xE7, 0xF4, 0xEE),     // #E7F4EE
            emerald_border: Color32::from_rgba_unmultiplied(0x1E, 0x7A, 0x55, 64),
            emerald_toast_border: Color32::from_rgb(0xB8, 0xDF, 0xCC),
            amber: Color32::from_rgb(0xA1, 0x62, 0x07),            // #A16207
            amber_wash: Color32::from_rgb(0xFE, 0xF3, 0xC7),       // #FEF3C7
            amber_border: Color32::from_rgba_unmultiplied(0xA1, 0x62, 0x07, 64),
            crimson: Color32::from_rgb(0xB9, 0x1C, 0x1C),          // #B91C1C
            crimson_wash: Color32::from_rgb(0xFE, 0xE2, 0xE2),     // #FEE2E2
            crimson_border: Color32::from_rgba_unmultiplied(0xB9, 0x1C, 0x1C, 64),
            crimson_toast_border: Color32::from_rgb(0xF3, 0xB8, 0xB8),
            slate_wash: Color32::from_rgb(0xEE, 0xF2, 0xF6),       // #EEF2F6
            slate_ink: Color32::from_rgb(0x2B, 0x4C, 0x7E),        // #2B4C7E
            slate_border: Color32::from_rgba_premultiplied(11, 19, 32, 64),
        }
    }
}

const BT_LARGE_FILE_WARN_BYTES: u64 = 25 * 1024 * 1024;

#[derive(Clone, Copy)]
struct NoteTint {
    key: &'static str,
    label_tr: &'static str,
    label_en: &'static str,
    fill: Color32,
    border: Color32,
    swatch: Color32,
}

impl NoteTint {
    fn label(&self) -> &'static str {
        tr(self.label_tr, self.label_en)
    }
}

const NOTE_TINTS_LIGHT: [NoteTint; 6] = [
    NoteTint {
        key: "default",
        label_tr: "Saf Kağıt",
        label_en: "Pure Paper",
        fill: Color32::from_rgb(0xFF, 0xFF, 0xFF),
        border: Color32::from_rgb(0xE4, 0xE2, 0xDC),
        swatch: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    },
    NoteTint {
        key: "sand",
        label_tr: "Krem Kum",
        label_en: "Warm Sand",
        fill: Color32::from_rgb(0xFB, 0xF6, 0xEC),
        border: Color32::from_rgb(0xEA, 0xE0, 0xCC),
        swatch: Color32::from_rgb(0xEF, 0xE3, 0xC8),
    },
    NoteTint {
        key: "sage",
        label_tr: "Adaçayı",
        label_en: "Sage",
        fill: Color32::from_rgb(0xEE, 0xF4, 0xEE),
        border: Color32::from_rgb(0xD4, 0xE2, 0xD4),
        swatch: Color32::from_rgb(0xCF, 0xE0, 0xCF),
    },
    NoteTint {
        key: "slate",
        label_tr: "Arduvaz",
        label_en: "Slate",
        fill: Color32::from_rgb(0xEE, 0xF2, 0xF6),
        border: Color32::from_rgb(0xD5, 0xDF, 0xEA),
        swatch: Color32::from_rgb(0xCD, 0xD9, 0xE6),
    },
    NoteTint {
        key: "amber",
        label_tr: "Kehribar",
        label_en: "Amber",
        fill: Color32::from_rgb(0xFD, 0xF3, 0xDF),
        border: Color32::from_rgb(0xEF, 0xE0, 0xBC),
        swatch: Color32::from_rgb(0xF5, 0xDF, 0xAA),
    },
    NoteTint {
        key: "rose",
        label_tr: "Gül Kurusu",
        label_en: "Dusty Rose",
        fill: Color32::from_rgb(0xFB, 0xF0, 0xF0),
        border: Color32::from_rgb(0xEC, 0xD5, 0xD5),
        swatch: Color32::from_rgb(0xEF, 0xCB, 0xCB),
    },
];

const NOTE_TINTS_DARK: [NoteTint; 6] = [
    NoteTint {
        key: "default",
        label_tr: "Obsidyen",
        label_en: "Obsidian",
        fill: Color32::from_rgb(0x1B, 0x1B, 0x1F),
        border: Color32::from_rgb(0x2C, 0x2C, 0x32),
        swatch: Color32::from_rgb(0x2C, 0x2C, 0x32),
    },
    NoteTint {
        key: "sand",
        label_tr: "Krem Kum",
        label_en: "Warm Sand",
        fill: Color32::from_rgb(0x26, 0x21, 0x18),
        border: Color32::from_rgb(0x42, 0x38, 0x28),
        swatch: Color32::from_rgb(0x5A, 0x4B, 0x32),
    },
    NoteTint {
        key: "sage",
        label_tr: "Adaçayı",
        label_en: "Sage",
        fill: Color32::from_rgb(0x18, 0x24, 0x1D),
        border: Color32::from_rgb(0x2B, 0x40, 0x33),
        swatch: Color32::from_rgb(0x37, 0x58, 0x44),
    },
    NoteTint {
        key: "slate",
        label_tr: "Arduvaz",
        label_en: "Slate",
        fill: Color32::from_rgb(0x19, 0x21, 0x2B),
        border: Color32::from_rgb(0x2B, 0x39, 0x4B),
        swatch: Color32::from_rgb(0x38, 0x4E, 0x68),
    },
    NoteTint {
        key: "amber",
        label_tr: "Kehribar",
        label_en: "Amber",
        fill: Color32::from_rgb(0x2A, 0x22, 0x14),
        border: Color32::from_rgb(0x4A, 0x3B, 0x20),
        swatch: Color32::from_rgb(0x6B, 0x52, 0x28),
    },
    NoteTint {
        key: "rose",
        label_tr: "Gül Kurusu",
        label_en: "Dusty Rose",
        fill: Color32::from_rgb(0x29, 0x1B, 0x1E),
        border: Color32::from_rgb(0x48, 0x2D, 0x33),
        swatch: Color32::from_rgb(0x68, 0x3E, 0x47),
    },
];

fn note_tints(theme: AppTheme) -> &'static [NoteTint; 6] {
    match theme {
        AppTheme::Dark => &NOTE_TINTS_DARK,
        AppTheme::Light => &NOTE_TINTS_LIGHT,
    }
}

fn tint_for(key: &str, theme: AppTheme) -> &'static NoteTint {
    let tints = note_tints(theme);
    tints.iter().find(|t| t.key == key).unwrap_or(&tints[0])
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActivePage {
    Home,
    Notes,
    Files,
    Clipboard,
    Media,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MediaMode {
    WatchPhone,
    SharePc,
    SecondDisplay,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NotesFilter {
    All,
    Pinned,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ClipboardFilter {
    All,
    Pinned,
    Text,
    Url,
    Image,
}

struct PairingModalState {
    challenge_id: String,
    device_name: String,
    platform: String,
    peer_ip: String,
    correct_number: u8,
    expires_at: i64,
    ttl_ms: i64,
}

pub struct ClipboardBridge {
    pub auto_sync: Arc<AtomicBool>,
    pub last_text: Arc<StdMutex<String>>,
    pub last_image_hash: Arc<StdMutex<String>>,
    last_remote_seq: Arc<std::sync::atomic::AtomicU32>,
    has_remote_seq: Arc<AtomicBool>,
}

impl ClipboardBridge {
    pub fn new(auto_sync: bool) -> Arc<Self> {
        let mut initial_text = String::new();
        let mut initial_img_hash = String::new();
        if let Ok(mut cb) = Clipboard::new() {
            if let Ok(t) = cb.get_text() {
                initial_text = t;
            } else if let Ok(img) = cb.get_image() {
                initial_img_hash = clipboard_image_sha256_key(img.width, img.height, &img.bytes);
            }
        }
        Arc::new(Self {
            auto_sync: Arc::new(AtomicBool::new(auto_sync)),
            last_text: Arc::new(StdMutex::new(initial_text)),
            last_image_hash: Arc::new(StdMutex::new(initial_img_hash)),
            last_remote_seq: Arc::new(std::sync::atomic::AtomicU32::new(0)),
            has_remote_seq: Arc::new(AtomicBool::new(false)),
        })
    }

    pub fn start_watcher(self: &Arc<Self>, engine: Arc<SyncEngine>, rt: TokioHandle) {
        let bridge = Arc::clone(self);
        std::thread::spawn(move || {
            let mut last_handled_seq = crate::tray::get_clipboard_sequence_number();
            let mut pending_seq: Option<u32> = None;
            let mut pending_retries: u8 = 0;

            loop {
                let sleep_ms = if pending_seq.is_some() { 55 } else { 120 };
                std::thread::sleep(Duration::from_millis(sleep_ms));
                if !bridge.auto_sync.load(Ordering::Relaxed) {
                    continue;
                }
                let seq_now = crate::tray::get_clipboard_sequence_number();
                if let Some(seq) = seq_now {
                    if last_handled_seq == Some(seq) {
                        continue;
                    }
                    if bridge.has_remote_seq.load(Ordering::SeqCst)
                        && bridge.last_remote_seq.load(Ordering::SeqCst) == seq
                    {
                        last_handled_seq = Some(seq);
                        pending_seq = None;
                        pending_retries = 0;
                        continue;
                    }
                    if pending_seq != Some(seq) {
                        pending_seq = Some(seq);
                        pending_retries = 0;
                    }
                }

                let is_new_local_seq = seq_now.is_some() && last_handled_seq != seq_now;
                let mut handled = false;

                if let Ok(mut cb) = Clipboard::new() {
                    if let Ok(txt) = cb.get_text() {
                        if !txt.trim().is_empty() {
                            let should_push = {
                                let mut guard = bridge.last_text.lock().unwrap();
                                let diff = *guard != txt;
                                *guard = txt.clone();
                                diff || is_new_local_seq
                            };
                            if let Ok(mut img_guard) = bridge.last_image_hash.lock() {
                                img_guard.clear();
                            }
                            if should_push {
                                let eng = Arc::clone(&engine);
                                rt.spawn(async move {
                                    let _ = eng.local_clipboard_push(txt, false).await;
                                });
                            }
                            handled = true;
                        }
                    }
                    if !handled {
                        if let Ok(img) = cb.get_image() {
                            if img.width > 0 && img.height > 0 && !img.bytes.is_empty() {
                                let hash =
                                    clipboard_image_sha256_key(img.width, img.height, &img.bytes);
                                let should_push = {
                                    let mut guard = bridge.last_image_hash.lock().unwrap();
                                    let diff = *guard != hash;
                                    *guard = hash;
                                    diff || is_new_local_seq
                                };
                                if let Ok(mut txt_guard) = bridge.last_text.lock() {
                                    txt_guard.clear();
                                }
                                if should_push {
                                    let w = img.width as u32;
                                    let h = img.height as u32;
                                    let rgba = img.bytes.into_owned();
                                    let eng = Arc::clone(&engine);
                                    rt.spawn(async move {
                                        let _ = eng
                                            .local_clipboard_push_image_rgba(w, h, rgba, false)
                                            .await;
                                    });
                                }
                                handled = true;
                            }
                        }
                    }
                }

                if let Some(seq) = seq_now {
                    if handled {
                        last_handled_seq = Some(seq);
                        pending_seq = None;
                        pending_retries = 0;
                    } else {
                        pending_retries = pending_retries.saturating_add(1);
                        if pending_retries >= 6 {
                            // Non-text/non-image clipboard format (e.g., Explorer file handle)
                            last_handled_seq = Some(seq);
                            pending_seq = None;
                            pending_retries = 0;
                        }
                    }
                }
            }
        });
    }

    pub fn write_os_clipboard_loop_safe(&self, text: &str) -> bool {
        if let Ok(mut guard) = self.last_text.lock() {
            *guard = text.to_string();
        }
        if let Ok(mut img_guard) = self.last_image_hash.lock() {
            img_guard.clear();
        }
        if let Ok(mut cb) = Clipboard::new() {
            let ok = cb.set_text(text.to_string()).is_ok();
            if ok {
                if let Some(seq) = crate::tray::get_clipboard_sequence_number() {
                    self.last_remote_seq.store(seq, Ordering::SeqCst);
                    self.has_remote_seq.store(true, Ordering::SeqCst);
                }
            }
            return ok;
        }
        false
    }

    pub fn write_os_clipboard_image_loop_safe(
        &self,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> bool {
        let hash = clipboard_image_sha256_key(width as usize, height as usize, rgba);
        if let Ok(mut guard) = self.last_image_hash.lock() {
            *guard = hash;
        }
        if let Ok(mut txt_guard) = self.last_text.lock() {
            txt_guard.clear();
        }
        if let Ok(mut cb) = Clipboard::new() {
            let data = ImageData {
                width: width as usize,
                height: height as usize,
                bytes: Cow::Borrowed(rgba),
            };
            let ok = cb.set_image(data).is_ok();
            if ok {
                if let Some(seq) = crate::tray::get_clipboard_sequence_number() {
                    self.last_remote_seq.store(seq, Ordering::SeqCst);
                    self.has_remote_seq.store(true, Ordering::SeqCst);
                }
            }
            return ok;
        }
        false
    }

    /// Writes an incoming remote clipboard item (text, URL, or image) to the Windows OS
    /// clipboard immediately, updating loop-prevention trackers before writing.
    pub fn apply_remote_item(&self, item: &ClipboardItem, clipboard_images_dir: &Path) -> bool {
        if !self.auto_sync.load(Ordering::Relaxed) {
            return false;
        }
        if item.kind == "image" {
            if let Some((w, h, rgba)) = load_clipboard_item_rgba(item, clipboard_images_dir) {
                return self.write_os_clipboard_image_loop_safe(w, h, &rgba);
            }
            return false;
        }
        if item.content.trim().is_empty() {
            return false;
        }
        self.write_os_clipboard_loop_safe(&item.content)
    }
}

pub fn load_clipboard_item_raw_bytes(
    item: &ClipboardItem,
    clipboard_images_dir: &Path,
) -> Option<Vec<u8>> {
    if let Some(ref b64) = item.image_base64 {
        if let Ok((_w, _h, _rgba, raw, _mime)) = decode_clipboard_image_base64(b64) {
            return Some(raw);
        }
    }
    let ext = if item.mime_type.as_deref() == Some("image/jpeg") {
        "jpg"
    } else {
        "png"
    };
    let p = clipboard_images_dir.join(format!("{}.{ext}", item.id));
    if p.exists() {
        return std::fs::read(p).ok();
    }
    let alt_png = clipboard_images_dir.join(format!("{}.png", item.id));
    if alt_png.exists() {
        return std::fs::read(alt_png).ok();
    }
    let alt_jpg = clipboard_images_dir.join(format!("{}.jpg", item.id));
    if alt_jpg.exists() {
        return std::fs::read(alt_jpg).ok();
    }
    None
}

pub fn load_clipboard_item_rgba(
    item: &ClipboardItem,
    clipboard_images_dir: &Path,
) -> Option<(u32, u32, Vec<u8>)> {
    if let Some(ref b64) = item.image_base64 {
        if let Ok((w, h, rgba, _raw, _mime)) = decode_clipboard_image_base64(b64) {
            return Some((w, h, rgba));
        }
    }
    let raw = load_clipboard_item_raw_bytes(item, clipboard_images_dir)?;
    let decoded = image::load_from_memory(&raw).ok()?;
    let rgba = decoded.to_rgba8();
    let (w, h) = rgba.dimensions();
    Some((w, h, rgba.into_raw()))
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    fonts.font_data.insert(
        "jakarta_regular".to_owned(),
        FontData::from_static(include_bytes!(
            "../assets/fonts/plus_jakarta_sans_regular.ttf"
        )),
    );
    fonts.font_data.insert(
        "jakarta_medium".to_owned(),
        FontData::from_static(include_bytes!(
            "../assets/fonts/plus_jakarta_sans_medium.ttf"
        )),
    );
    fonts.font_data.insert(
        "jakarta_semibold".to_owned(),
        FontData::from_static(include_bytes!(
            "../assets/fonts/plus_jakarta_sans_semibold.ttf"
        )),
    );
    fonts.font_data.insert(
        "space_grotesk_medium".to_owned(),
        FontData::from_static(include_bytes!(
            "../assets/fonts/space_grotesk_medium.ttf"
        )),
    );
    fonts.font_data.insert(
        "space_grotesk_bold".to_owned(),
        FontData::from_static(include_bytes!(
            "../assets/fonts/space_grotesk_bold.ttf"
        )),
    );
    fonts.font_data.insert(
        "jetbrains_mono_regular".to_owned(),
        FontData::from_static(include_bytes!(
            "../assets/fonts/jetbrains_mono_regular.ttf"
        )),
    );
    fonts.font_data.insert(
        "jetbrains_mono_medium".to_owned(),
        FontData::from_static(include_bytes!(
            "../assets/fonts/jetbrains_mono_medium.ttf"
        )),
    );

    fonts.families.insert(
        FontFamily::Proportional,
        vec![
            "jakarta_regular".to_owned(),
            "space_grotesk_medium".to_owned(),
        ],
    );
    fonts.families.insert(
        FontFamily::Name("ui_semibold".into()),
        vec!["jakarta_semibold".to_owned()],
    );
    fonts.families.insert(
        FontFamily::Name("display".into()),
        vec![
            "space_grotesk_medium".to_owned(),
            "jakarta_semibold".to_owned(),
        ],
    );
    fonts.families.insert(
        FontFamily::Name("display_bold".into()),
        vec![
            "space_grotesk_bold".to_owned(),
            "jakarta_semibold".to_owned(),
        ],
    );
    fonts.families.insert(
        FontFamily::Monospace,
        vec![
            "jetbrains_mono_regular".to_owned(),
            "jakarta_regular".to_owned(),
        ],
    );
    fonts.families.insert(
        FontFamily::Name("mono_medium".into()),
        vec![
            "jetbrains_mono_medium".to_owned(),
            "jetbrains_mono_regular".to_owned(),
        ],
    );

    ctx.set_fonts(fonts);
}

pub fn apply_theme_visuals(ctx: &egui::Context, theme: AppTheme) {
    let p = ThemePalette::for_theme(theme);
    let mut visuals = if theme.is_dark() {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.window_fill = p.surface_elevated;
    visuals.panel_fill = p.canvas_bg;
    visuals.extreme_bg_color = p.surface_recessed;
    visuals.faint_bg_color = p.surface_muted;
    visuals.override_text_color = Some(p.ink_primary);
    visuals.selection.bg_fill = p.terracotta_wash;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.terracotta);
    visuals.widgets.noninteractive.bg_fill = p.surface_elevated;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border_whisper);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.ink_primary);
    visuals.widgets.inactive.bg_fill = p.surface_recessed;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border_whisper);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.ink_primary);
    visuals.widgets.hovered.bg_fill = p.surface_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.border_focused);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.ink_primary);
    visuals.widgets.active.bg_fill = p.terracotta_wash;
    visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, p.terracotta);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.ink_primary);
    visuals.window_rounding = Rounding::same(16.0);
    visuals.window_stroke = Stroke::new(1.0_f32, p.border_whisper);
    ctx.set_theme(if theme.is_dark() {
        egui::ThemePreference::Dark
    } else {
        egui::ThemePreference::Light
    });
    ctx.set_visuals(visuals);
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(if theme.is_dark() {
        egui::SystemTheme::Dark
    } else {
        egui::SystemTheme::Light
    }));
}

pub struct SenkronApp {
    engine: Arc<SyncEngine>,
    rt: TokioHandle,
    ui_rx: mpsc::UnboundedReceiver<UiEvent>,
    picked_files_tx: std::sync::mpsc::Sender<Vec<PathBuf>>,
    picked_files_rx: std::sync::mpsc::Receiver<Vec<PathBuf>>,
    picked_folder_tx: std::sync::mpsc::Sender<PathBuf>,
    picked_folder_rx: std::sync::mpsc::Receiver<PathBuf>,
    window_thumbs_tx: std::sync::mpsc::Sender<Vec<WindowThumbnail>>,
    window_thumbs_rx: std::sync::mpsc::Receiver<Vec<WindowThumbnail>>,
    clipboard_bridge: Arc<ClipboardBridge>,
    theme: AppTheme,
    start_time: Instant,

    device_id: String,
    device_name: String,
    local_ips: Vec<String>,
    ws_port: u16,
    data_dir: PathBuf,
    downloads_dir: String,
    clipboard_images_dir: PathBuf,
    auto_accept_files: bool,
    remote_access_enabled: bool,
    bluetooth_enabled: bool,
    adb_usb_bridge_enabled: bool,
    usb_detected: bool,
    adb_bridge_active: bool,
    bluetooth_available: bool,
    home_advanced_open: bool,
    bt_large_file_warned: bool,
    audio_enabled: bool,
    suitability_testing: bool,
    suitability_report: Option<SuitabilityReport>,
    service_status: ServiceInstallStatus,
    last_service_check: Instant,
    notes: Vec<NoteCard>,
    clipboard_items: Vec<ClipboardItem>,
    clipboard_textures: HashMap<String, TextureHandle>,
    transfers: Vec<TransferView>,
    peers: Vec<ConnectedPeerView>,
    discovered: Vec<DiscoveredPeerView>,
    paired_devices: Vec<PairedDeviceView>,

    page: ActivePage,
    notes_filter: NotesFilter,
    note_search: String,
    selected_note_id: Option<String>,
    editor_title: String,
    editor_body: String,
    editor_color: String,
    editor_pinned: bool,
    editor_dirty_at: Option<Instant>,

    clipboard_composer: String,
    clipboard_filter: ClipboardFilter,
    clipboard_search: String,
    copied_feedback: Option<(String, Instant)>,

    selected_file_peer_id: Option<String>,

    media_mode: MediaMode,
    media_fullscreen: bool,
    fs_drawer_open: bool,
    quality_preset: ScreenQualityPreset,
    pc_dimmed: bool,
    remote_screen_tex: Option<TextureHandle>,
    remote_screen_size: (u16, u16),
    remote_screen_fps: f32,
    remote_screen_frame_times: VecDeque<Instant>,
    pending_screen_frame: Option<(u16, u16, u64, Vec<u8>)>,
    phone_stream_active: bool,
    pc_stream_active: bool,
    second_display_active: bool,
    monitors: Vec<MonitorInfo>,
    windows: Vec<WindowInfo>,
    selected_monitor_id: Option<String>,
    selected_window_hwnd: Option<isize>,
    second_display_use_window: bool,
    window_focus_and_return: bool,
    smooth_edge_cross: bool,
    pending_monitors_refresh_at: Option<Instant>,
    active_screen_codec: String,
    live_wifi_band: Option<String>,
    live_link_speed_mbps: Option<u32>,
    live_bitrate_kbps: Option<u32>,
    settings_tools_open: bool,
    window_picker_open: bool,
    window_picker_loading: bool,
    window_thumbs: Vec<(WindowInfo, TextureHandle)>,
    pending_window_thumbs: Option<Vec<WindowThumbnail>>,
    screen_status_msg: Option<String>,
    media_text_input: String,
    drag_start_norm: Option<(f64, f64, Instant)>,
    drag_hold_triggered: bool,
    last_scroll_sent: Option<Instant>,

    pairing_modal: Option<PairingModalState>,
    connect_modal_open: bool,
    connect_ip_input: String,
    toast: Option<(bool, String, Instant)>,

    tray: Option<Arc<crate::tray::TrayHandle>>,
    allow_exit: Arc<AtomicBool>,
    hidden_in_tray: Arc<AtomicBool>,
    needs_snapshot_refresh: Arc<AtomicBool>,
    main_hwnd_captured: bool,
    pending_startup_hide: bool,
    windows_autostart_enabled: bool,
}

impl SenkronApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        engine: Arc<SyncEngine>,
        rt: TokioHandle,
        ui_rx: mpsc::UnboundedReceiver<UiEvent>,
        clipboard_bridge: Arc<ClipboardBridge>,
        initial_theme: AppTheme,
        start_minimized: bool,
    ) -> Self {
        install_fonts(&cc.egui_ctx);
        apply_theme_visuals(&cc.egui_ctx, initial_theme);

        let allow_exit = Arc::new(AtomicBool::new(false));
        let hidden_in_tray = engine.ui_hidden_flag();
        hidden_in_tray.store(start_minimized, Ordering::SeqCst);
        let needs_snapshot_refresh = Arc::new(AtomicBool::new(false));

        let ctx_clone = cc.egui_ctx.clone();
        let hidden_cb = Arc::clone(&hidden_in_tray);
        engine.set_repaint_callback(Arc::new(move || {
            if !hidden_cb.load(Ordering::Relaxed) {
                ctx_clone.request_repaint();
            }
        }));

        let eng_init = Arc::clone(&engine);
        rt.spawn(async move {
            eng_init.emit_snapshot().await;
        });

        let (picked_files_tx, picked_files_rx) = std::sync::mpsc::channel();
        let (picked_folder_tx, picked_folder_rx) = std::sync::mpsc::channel();
        let (window_thumbs_tx, window_thumbs_rx) = std::sync::mpsc::channel();
        let initial_remote_access = engine.remote_access_enabled.load(Ordering::Relaxed);
        let initial_bt_enabled = engine.bluetooth_enabled.load(Ordering::Relaxed);
        let initial_adb_enabled = engine.adb_usb_bridge_enabled.load(Ordering::Relaxed);
        let initial_usb_detected = engine.usb_detected.load(Ordering::Relaxed);
        let initial_adb_active = engine.adb_bridge_active.load(Ordering::Relaxed);
        let initial_bt_avail = engine.bluetooth_available.load(Ordering::Relaxed);
        let initial_audio = engine.audio_enabled.load(Ordering::Relaxed);
        if monitors_are_extended(&list_monitors()) {
            let _ = apply_smooth_edge_crossing();
        }
        let tray = crate::tray::TrayHandle::start(
            cc.egui_ctx.clone(),
            Arc::clone(&allow_exit),
            Arc::clone(&hidden_in_tray),
            Arc::clone(&needs_snapshot_refresh),
        )
        .map(Arc::new);
        if let Some(ref t) = tray {
            let weak_tray = Arc::downgrade(t);
            engine.set_pair_wake_callback(Arc::new(move || {
                if let Some(tray_handle) = weak_tray.upgrade() {
                    tray_handle.restore_window();
                }
            }));
        }
        let initial_hwnd = crate::tray::capture_current_thread_hwnd();
        let main_hwnd_captured = if initial_hwnd != 0 {
            if let Some(ref t) = tray {
                t.set_main_hwnd(initial_hwnd);
                if start_minimized {
                    t.hide_window_to_tray_safely();
                }
            }
            true
        } else {
            false
        };
        let windows_autostart_enabled = crate::autostart::is_windows_autostart_enabled();

        Self {
            engine,
            rt,
            ui_rx,
            picked_files_tx,
            picked_files_rx,
            picked_folder_tx,
            picked_folder_rx,
            window_thumbs_tx,
            window_thumbs_rx,
            clipboard_bridge,
            theme: initial_theme,
            start_time: Instant::now(),
            device_id: String::new(),
            device_name: "Senkron-PC".to_string(),
            local_ips: Vec::new(),
            ws_port: 45872,
            data_dir: PathBuf::new(),
            downloads_dir: String::new(),
            clipboard_images_dir: PathBuf::new(),
            auto_accept_files: true,
            remote_access_enabled: initial_remote_access,
            bluetooth_enabled: initial_bt_enabled,
            adb_usb_bridge_enabled: initial_adb_enabled,
            usb_detected: initial_usb_detected,
            adb_bridge_active: initial_adb_active,
            bluetooth_available: initial_bt_avail,
            home_advanced_open: false,
            bt_large_file_warned: false,
            audio_enabled: initial_audio,
            suitability_testing: false,
            suitability_report: None,
            service_status: query_service_status_safe(),
            last_service_check: Instant::now(),
            notes: Vec::new(),
            clipboard_items: Vec::new(),
            clipboard_textures: HashMap::new(),
            transfers: Vec::new(),
            peers: Vec::new(),
            discovered: Vec::new(),
            paired_devices: Vec::new(),
            page: ActivePage::Home,
            notes_filter: NotesFilter::All,
            note_search: String::new(),
            selected_note_id: None,
            editor_title: String::new(),
            editor_body: String::new(),
            editor_color: "default".to_string(),
            editor_pinned: false,
            editor_dirty_at: None,
            clipboard_composer: String::new(),
            clipboard_filter: ClipboardFilter::All,
            clipboard_search: String::new(),
            copied_feedback: None,
            selected_file_peer_id: None,
            media_mode: MediaMode::WatchPhone,
            media_fullscreen: false,
            fs_drawer_open: false,
            quality_preset: ScreenQualityPreset::Auto,
            pc_dimmed: false,
            remote_screen_tex: None,
            remote_screen_size: (0, 0),
            remote_screen_fps: 0.0,
            remote_screen_frame_times: VecDeque::new(),
            pending_screen_frame: None,
            phone_stream_active: false,
            pc_stream_active: false,
            second_display_active: false,
            monitors: Vec::new(),
            windows: Vec::new(),
            selected_monitor_id: None,
            selected_window_hwnd: None,
            second_display_use_window: false,
            window_focus_and_return: false,
            smooth_edge_cross: true,
            pending_monitors_refresh_at: None,
            active_screen_codec: "H.264 HW".to_string(),
            live_wifi_band: None,
            live_link_speed_mbps: None,
            live_bitrate_kbps: None,
            settings_tools_open: false,
            window_picker_open: false,
            window_picker_loading: false,
            window_thumbs: Vec::new(),
            pending_window_thumbs: None,
            screen_status_msg: None,
            media_text_input: String::new(),
            drag_start_norm: None,
            drag_hold_triggered: false,
            last_scroll_sent: None,
            pairing_modal: None,
            connect_modal_open: false,
            connect_ip_input: String::new(),
            toast: None,
            tray,
            allow_exit,
            hidden_in_tray,
            needs_snapshot_refresh,
            main_hwnd_captured,
            pending_startup_hide: start_minimized && !main_hwnd_captured,
            windows_autostart_enabled,
        }
    }

    fn palette(&self) -> ThemePalette {
        ThemePalette::for_theme(self.theme)
    }

    fn drain_events(&mut self) {
        while let Ok(ev) = self.ui_rx.try_recv() {
            match ev {
                UiEvent::Snapshot {
                    device_id,
                    device_name,
                    local_ips,
                    ws_port,
                    data_dir,
                    downloads_dir,
                    clipboard_images_dir,
                    auto_accept_files,
                    remote_access_enabled,
                    bluetooth_enabled,
                    adb_usb_bridge_enabled,
                    usb_detected,
                    adb_bridge_active,
                    bluetooth_available,
                    audio_enabled,
                    notes,
                    clipboard_items,
                    transfers,
                    peers,
                    discovered,
                    paired_devices,
                } => {
                    self.device_id = device_id;
                    self.device_name = device_name;
                    self.local_ips = local_ips;
                    self.ws_port = ws_port;
                    self.data_dir = PathBuf::from(data_dir);
                    self.downloads_dir = downloads_dir;
                    self.clipboard_images_dir = PathBuf::from(clipboard_images_dir);
                    self.auto_accept_files = auto_accept_files;
                    self.remote_access_enabled = remote_access_enabled;
                    self.bluetooth_enabled = bluetooth_enabled;
                    self.adb_usb_bridge_enabled = adb_usb_bridge_enabled;
                    self.usb_detected = usb_detected;
                    self.adb_bridge_active = adb_bridge_active;
                    self.bluetooth_available = bluetooth_available;
                    self.audio_enabled = audio_enabled;
                    self.notes = notes;
                    self.clipboard_items = clipboard_items;
                    self.transfers = transfers;
                    self.peers = peers;
                    self.discovered = discovered;
                    self.paired_devices = paired_devices;
                    self.prune_texture_cache();
                    self.sync_selected_note_after_update(false);
                }
                UiEvent::NotesUpdated { notes, source } => {
                    self.notes = notes;
                    self.sync_selected_note_after_update(source == "created");
                }
                UiEvent::ClipboardUpdated {
                    items,
                    remote_applied: _,
                } => {
                    self.clipboard_items = items;
                    self.prune_texture_cache();
                }
                UiEvent::TransfersUpdated { transfers } => {
                    self.transfers = transfers;
                }
                UiEvent::PeersUpdated {
                    local_ips,
                    ws_port,
                    peers,
                    discovered,
                    paired_devices,
                } => {
                    self.local_ips = local_ips;
                    self.ws_port = ws_port;
                    self.peers = peers;
                    self.discovered = discovered;
                    self.paired_devices = paired_devices;
                }
                UiEvent::ConnectStatus { ok, message } => {
                    self.toast = Some((ok, message, Instant::now()));
                    if ok {
                        self.connect_modal_open = false;
                    }
                }
                UiEvent::PairingChallenge {
                    challenge_id,
                    device_name,
                    platform,
                    peer_ip,
                    correct_number,
                    expires_at,
                    ttl_ms,
                    ..
                } => {
                    self.pairing_modal = Some(PairingModalState {
                        challenge_id,
                        device_name,
                        platform,
                        peer_ip,
                        correct_number,
                        expires_at,
                        ttl_ms,
                    });
                }
                UiEvent::PairingFinished {
                    challenge_id,
                    status,
                    reason,
                } => {
                    if self
                        .pairing_modal
                        .as_ref()
                        .is_some_and(|m| m.challenge_id == challenge_id)
                    {
                        self.pairing_modal = None;
                    }
                    if status == "approved" {
                        self.toast = Some((
                            true,
                            tr("Cihaz güvenilir olarak eşleşti", "Device paired as trusted")
                                .to_string(),
                            Instant::now(),
                        ));
                    } else if let Some(r) = reason {
                        self.toast = Some((false, r, Instant::now()));
                    }
                }
                UiEvent::ScreenFrame {
                    source: _,
                    width,
                    height,
                    timestamp_ms,
                    rgba_bytes,
                } => {
                    self.phone_stream_active = true;
                    self.pending_screen_frame = Some((width, height, timestamp_ms, rgba_bytes));
                }
                UiEvent::ScreenStatus {
                    active,
                    direction,
                    width,
                    height,
                    fps,
                    codec,
                    bitrate_kbps,
                    wifi_band,
                    link_speed_mbps,
                    wifi_standard: _,
                    rtt_ms: _,
                    message,
                } => {
                    if direction == "pc_to_phone" {
                        self.pc_stream_active = active;
                    } else if direction == "second_display" {
                        self.second_display_active = active;
                        if active || !self.second_display_use_window {
                            self.pending_monitors_refresh_at =
                                Some(Instant::now() + Duration::from_millis(900));
                        }
                    } else if direction == "phone_to_pc" {
                        self.phone_stream_active = active;
                    } else if !active {
                        self.pc_stream_active = false;
                        self.second_display_active = false;
                        self.phone_stream_active = false;
                    }
                    if let Some(c) = codec {
                        self.active_screen_codec = match c.as_str() {
                            "h264" => "H.264 HW".to_string(),
                            "jpeg" => "JPEG".to_string(),
                            other => other.to_string(),
                        };
                    }
                    if bitrate_kbps.is_some() {
                        self.live_bitrate_kbps = bitrate_kbps;
                    }
                    if wifi_band.is_some() {
                        self.live_wifi_band = wifi_band;
                    }
                    if link_speed_mbps.is_some() {
                        self.live_link_speed_mbps = link_speed_mbps;
                    }
                    if let (Some(w), Some(h)) = (width, height) {
                        self.remote_screen_size = (w, h);
                    }
                    if let Some(f) = fps {
                        if active && self.remote_screen_fps <= 0.1 {
                            self.remote_screen_fps = f as f32;
                        }
                    }
                    if let Some(m) = message {
                        self.screen_status_msg = Some(m);
                    }
                }
                UiEvent::ScreenDimChanged { pc_dimmed } => {
                    self.pc_dimmed = pc_dimmed;
                }
                UiEvent::SuitabilityResult { report } => {
                    self.suitability_testing = false;
                    self.suitability_report = Some(report);
                }
                UiEvent::RemoteAccessChanged { enabled } => {
                    self.remote_access_enabled = enabled;
                }
                UiEvent::AudioStateChanged { enabled } => {
                    self.audio_enabled = enabled;
                }
                UiEvent::TransportStateChanged {
                    usb_detected,
                    adb_bridge_active,
                    bluetooth_available,
                    bluetooth_enabled,
                    adb_usb_bridge_enabled,
                } => {
                    self.usb_detected = usb_detected;
                    self.adb_bridge_active = adb_bridge_active;
                    self.bluetooth_available = bluetooth_available;
                    self.bluetooth_enabled = bluetooth_enabled;
                    self.adb_usb_bridge_enabled = adb_usb_bridge_enabled;
                }
            }
        }

        while let Ok(paths) = self.picked_files_rx.try_recv() {
            self.enqueue_send_files(paths);
        }
        while let Ok(folder) = self.picked_folder_rx.try_recv() {
            let eng = Arc::clone(&self.engine);
            self.rt.spawn(async move {
                match eng.set_custom_downloads_dir(Some(folder)).await {
                    Ok(p) => eng.notify_connect_status(
                        true,
                        if is_en() {
                            format!("Save folder updated: {p}")
                        } else {
                            format!("Kayıt klasörü güncellendi: {p}")
                        },
                    ),
                    Err(e) => eng.notify_connect_status(false, e),
                }
            });
        }
        while let Ok(thumbs) = self.window_thumbs_rx.try_recv() {
            self.pending_window_thumbs = Some(thumbs);
            self.window_picker_loading = false;
        }
    }

    fn flush_pending_window_thumbs(&mut self, ctx: &egui::Context) {
        let Some(raw_thumbs) = self.pending_window_thumbs.take() else {
            return;
        };
        let mut next = Vec::with_capacity(raw_thumbs.len());
        for t in raw_thumbs {
            let img = ColorImage::from_rgba_unmultiplied(
                [t.thumb_width as usize, t.thumb_height as usize],
                &t.rgba,
            );
            let tex = ctx.load_texture(
                format!("win_thumb_{}", t.info.hwnd),
                img,
                TextureOptions::LINEAR,
            );
            next.push((t.info, tex));
        }
        self.window_thumbs = next;
    }

    fn open_window_picker(&mut self, ctx: &egui::Context) {
        self.window_picker_open = true;
        self.refresh_window_picker_thumbs(ctx);
    }

    fn refresh_window_picker_thumbs(&mut self, ctx: &egui::Context) {
        self.window_picker_loading = true;
        let tx = self.window_thumbs_tx.clone();
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let thumbs = list_window_thumbnails(320);
            let _ = tx.send(thumbs);
            ctx_c.request_repaint();
        });
    }

    fn flush_pending_screen_frame(&mut self, ctx: &egui::Context) {
        let Some((dec_w, dec_h, _ts, rgba)) = self.pending_screen_frame.take() else {
            return;
        };
        let expected_len = (dec_w as usize).saturating_mul(dec_h as usize).saturating_mul(4);
        if dec_w == 0 || dec_h == 0 || rgba.len() != expected_len {
            return;
        }
        let now = Instant::now();
        while let Some(front) = self.remote_screen_frame_times.front() {
            if now.duration_since(*front) > Duration::from_secs(1) {
                self.remote_screen_frame_times.pop_front();
            } else {
                break;
            }
        }
        self.remote_screen_frame_times.push_back(now);
        self.remote_screen_fps = self.remote_screen_frame_times.len() as f32;
        self.remote_screen_size = (dec_w, dec_h);
        let img = ColorImage::from_rgba_unmultiplied([dec_w as usize, dec_h as usize], &rgba);
        if let Some(ref mut tex) = self.remote_screen_tex {
            tex.set(img, TextureOptions::LINEAR);
        } else {
            self.remote_screen_tex =
                Some(ctx.load_texture("senkron_remote_screen", img, TextureOptions::LINEAR));
        }
    }

    fn prune_texture_cache(&mut self) {
        let valid: HashSet<&str> = self.clipboard_items.iter().map(|i| i.id.as_str()).collect();
        self.clipboard_textures
            .retain(|k, _| valid.contains(k.as_str()));
    }

    fn load_item_raw_bytes(&self, item: &ClipboardItem) -> Option<Vec<u8>> {
        load_clipboard_item_raw_bytes(item, &self.clipboard_images_dir)
    }

    fn load_item_rgba(&self, item: &ClipboardItem) -> Option<(u32, u32, Vec<u8>)> {
        load_clipboard_item_rgba(item, &self.clipboard_images_dir)
    }

    fn release_transient_ui_memory(&mut self) {
        self.clipboard_textures.clear();
        self.window_thumbs.clear();
        self.pending_window_thumbs = None;
        if !self.phone_stream_active {
            self.remote_screen_tex = None;
            self.pending_screen_frame = None;
        }
    }

    fn ensure_clipboard_texture(
        &mut self,
        ctx: &egui::Context,
        item: &ClipboardItem,
    ) -> Option<TextureHandle> {
        if item.kind != "image" {
            return None;
        }
        if let Some(tex) = self.clipboard_textures.get(&item.id) {
            return Some(tex.clone());
        }
        let (w, h, rgba) = self.load_item_rgba(item)?;
        const MAX_PREVIEW_DIM: u32 = 480;
        let (pw, ph, preview_rgba) = if w > MAX_PREVIEW_DIM || h > MAX_PREVIEW_DIM {
            if let Some(src) = image::RgbaImage::from_raw(w, h, rgba.clone()) {
                let scale = (MAX_PREVIEW_DIM as f32 / w.max(h) as f32).min(1.0);
                let nw = ((w as f32 * scale).round() as u32).max(1);
                let nh = ((h as f32 * scale).round() as u32).max(1);
                let resized =
                    image::imageops::resize(&src, nw, nh, image::imageops::FilterType::Triangle);
                (nw, nh, resized.into_raw())
            } else {
                (w, h, rgba)
            }
        } else {
            (w, h, rgba)
        };
        let img = ColorImage::from_rgba_unmultiplied([pw as usize, ph as usize], &preview_rgba);
        let tex = ctx.load_texture(
            format!("clip_img_{}", item.id),
            img,
            TextureOptions::LINEAR,
        );
        self.clipboard_textures.insert(item.id.clone(), tex.clone());
        Some(tex)
    }

    fn sync_selected_note_after_update(&mut self, select_newest: bool) {
        if select_newest {
            if let Some(newest) = self.notes.iter().max_by_key(|n| (n.lamport, n.updated_at)) {
                self.load_note_into_editor(newest.clone());
                return;
            }
        }
        if let Some(ref sel_id) = self.selected_note_id.clone() {
            if let Some(found) = self.notes.iter().find(|n| &n.id == sel_id).cloned() {
                if self.editor_dirty_at.is_none() {
                    self.editor_title = found.title;
                    self.editor_body = found.body;
                    self.editor_color = found.color;
                    self.editor_pinned = found.pinned;
                }
            } else {
                self.selected_note_id = None;
            }
        }
        if self.selected_note_id.is_none() {
            if let Some(first) = self.notes.first().cloned() {
                self.load_note_into_editor(first);
            }
        }
    }

    fn load_note_into_editor(&mut self, note: NoteCard) {
        self.selected_note_id = Some(note.id);
        self.editor_title = note.title;
        self.editor_body = note.body;
        self.editor_color = note.color;
        self.editor_pinned = note.pinned;
        self.editor_dirty_at = None;
    }

    fn flush_editor_if_dirty(&mut self, force: bool) {
        let Some(dirty_at) = self.editor_dirty_at else {
            return;
        };
        if !force && dirty_at.elapsed() < Duration::from_millis(75) {
            return;
        }
        self.editor_dirty_at = None;
        let id = self.selected_note_id.clone();
        let title = self.editor_title.clone();
        let body = self.editor_body.clone();
        let color = self.editor_color.clone();
        let pinned = self.editor_pinned;
        let eng = Arc::clone(&self.engine);
        self.rt.spawn(async move {
            let _ = eng.local_upsert(id, title, body, color, pinned).await;
        });
    }

    fn create_new_note(&mut self) {
        self.flush_editor_if_dirty(true);
        let eng = Arc::clone(&self.engine);
        self.rt.spawn(async move {
            if eng
                .local_upsert(
                    None,
                    String::new(),
                    String::new(),
                    "default".to_string(),
                    false,
                )
                .await
                .is_ok()
            {
                eng.emit_notes("created").await;
            }
        });
    }

    fn enqueue_send_files(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        if self.peers.is_empty() {
            self.toast = Some((
                false,
                tr(
                    "Dosya göndermek için çevrimiçi eşleşmiş bir cihaz gerekli",
                    "An online paired device is required to send files",
                )
                .to_string(),
                Instant::now(),
            ));
            return;
        }
        let bt_only = self.is_bt_only();
        let mut warned_large_bt = false;
        let target = self
            .selected_file_peer_id
            .clone()
            .or_else(|| self.best_peer().map(|p| p.device_id.clone()));
        for path in paths {
            if bt_only && !warned_large_bt {
                let sz = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                if sz > BT_LARGE_FILE_WARN_BYTES {
                    warned_large_bt = true;
                    self.bt_large_file_warned = true;
                    self.toast = Some((
                        true,
                        tr(
                            "Bluetooth üzerinden büyük dosya aktarımı yavaş olabilir (~200 KB/sn). Ev Wi-Fi veya USB önerilir.",
                            "Large file transfers over Bluetooth can be slow (~200 KB/s). Home Wi-Fi or USB is recommended.",
                        )
                        .to_string(),
                        Instant::now(),
                    ));
                }
            }
            let eng = Arc::clone(&self.engine);
            let tgt = target.clone();
            self.rt.spawn(async move {
                if let Err(e) = eng.send_file(path, tgt).await {
                    eng.notify_connect_status(false, e);
                }
            });
        }
    }

    fn primary_ip_port(&self) -> String {
        let ip = self
            .local_ips
            .first()
            .map(String::as_str)
            .unwrap_or("127.0.0.1");
        format!("{ip}:{}", self.ws_port)
    }

    fn best_peer(&self) -> Option<&ConnectedPeerView> {
        self.peers
            .iter()
            .max_by_key(|p| transport_rank(&p.transport))
    }

    fn peer_for_transport(&self, transport: &str) -> Option<&ConnectedPeerView> {
        self.peers.iter().find(|p| p.transport == transport)
    }

    fn is_bt_only(&self) -> bool {
        self.best_peer().is_some_and(|p| p.transport == "bt")
    }

    fn best_rtt_ms(&self) -> Option<i64> {
        self.best_peer()
            .and_then(|p| p.rtt_ms)
            .or_else(|| self.peers.iter().filter_map(|p| p.rtt_ms).min())
    }

    fn format_wifi_badge(&self) -> (String, bool) {
        if let Some(best) = self.best_peer() {
            if best.transport == "usb" {
                let speed = best.link_speed_mbps.unwrap_or(480);
                let mut label = format!("{} · {speed} Mbps", tr("USB Kablolu", "USB Wired"));
                if let Some(ms) = best.rtt_ms {
                    label.push_str(&format!(" · {ms} ms"));
                }
                return (label, true);
            }
            if best.transport == "bt" {
                let label = match best.rtt_ms {
                    Some(ms) => format!("Bluetooth · {ms} ms"),
                    None => tr("Bluetooth · Önizleme", "Bluetooth · Preview").to_string(),
                };
                return (label, true);
            }
            if best.transport == "p2p" {
                let label = match best.rtt_ms {
                    Some(ms) => format!("{} · {ms} ms", tr("Uzaktan P2P", "Remote P2P")),
                    None => tr("Uzaktan P2P", "Remote P2P").to_string(),
                };
                return (label, true);
            }
        }
        let peer_band = self
            .live_wifi_band
            .as_deref()
            .or_else(|| self.peers.iter().find_map(|p| p.wifi_band.as_deref()));
        let peer_speed = self
            .live_link_speed_mbps
            .or_else(|| self.peers.iter().find_map(|p| p.link_speed_mbps));
        let rtt = self.best_rtt_ms();

        let band_label = match peer_band {
            Some("2.4ghz") => Some("2.4 GHz"),
            Some("5ghz") => Some("5 GHz"),
            Some("6ghz") => Some("6 GHz"),
            _ => None,
        };

        let mut parts: Vec<String> = Vec::new();
        if let Some(b) = band_label {
            parts.push(b.to_string());
        }
        if let Some(mbps) = peer_speed {
            parts.push(format!("{mbps} Mbps"));
        }
        if let Some(ms) = rtt {
            parts.push(format!("{ms} ms"));
        }
        if parts.is_empty() {
            (tr("Wi-Fi Bekleniyor", "Waiting for Wi-Fi").to_string(), false)
        } else {
            (parts.join(" · "), band_label.is_some() || peer_speed.is_some())
        }
    }
}

impl eframe::App for SenkronApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.main_hwnd_captured {
            let hwnd = crate::tray::capture_current_thread_hwnd();
            if hwnd != 0 {
                if let Some(ref tray) = self.tray {
                    tray.set_main_hwnd(hwnd);
                    if self.pending_startup_hide {
                        self.pending_startup_hide = false;
                        tray.hide_window_to_tray_safely();
                    }
                }
                self.main_hwnd_captured = true;
            }
        }

        if ctx.input(|i| i.viewport().close_requested())
            && !self.allow_exit.load(Ordering::SeqCst)
            && self.tray.is_some()
        {
            self.release_transient_ui_memory();
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if let Some(ref tray) = self.tray {
                tray.hide_window_to_tray_safely();
            }
            return;
        }

        if self.hidden_in_tray.load(Ordering::SeqCst) {
            self.drain_events();
            self.release_transient_ui_memory();
            return;
        }

        if self.needs_snapshot_refresh.swap(false, Ordering::SeqCst) {
            let eng = Arc::clone(&self.engine);
            self.rt.spawn(async move {
                eng.emit_snapshot().await;
            });
        }

        if self.page != ActivePage::Clipboard && !self.clipboard_textures.is_empty() {
            self.clipboard_textures.clear();
        }
        if !self.window_picker_open && !self.window_thumbs.is_empty() {
            self.window_thumbs.clear();
            self.pending_window_thumbs = None;
        }
        if !self.phone_stream_active && self.remote_screen_tex.is_some() {
            self.remote_screen_tex = None;
            self.pending_screen_frame = None;
        }

        let pal = self.palette();
        self.drain_events();
        self.flush_pending_screen_frame(ctx);
        self.flush_pending_window_thumbs(ctx);
        self.flush_editor_if_dirty(false);
        if let Some(at) = self.pending_monitors_refresh_at {
            if Instant::now() >= at {
                self.pending_monitors_refresh_at = None;
                self.refresh_display_targets();
            } else {
                ctx.request_repaint_after(Duration::from_millis(180));
            }
        }

        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if !dropped.is_empty() {
            let paths: Vec<PathBuf> = dropped.into_iter().filter_map(|f| f.path).collect();
            if !paths.is_empty() {
                self.page = ActivePage::Files;
                self.enqueue_send_files(paths);
            }
        }

        if self.pairing_modal.is_some() || self.editor_dirty_at.is_some() {
            ctx.request_repaint_after(Duration::from_millis(120));
        } else if !self.peers.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(400));
        }

        if let Some((_, _, at)) = &self.toast {
            if at.elapsed() > Duration::from_secs(4) {
                self.toast = None;
            }
        }
        if let Some((_, at)) = &self.copied_feedback {
            if at.elapsed() > Duration::from_millis(1800) {
                self.copied_feedback = None;
            }
        }

        if self.page == ActivePage::Media && self.media_mode == MediaMode::WatchPhone {
            if ctx.input(|i| i.key_pressed(egui::Key::F11)) {
                self.set_media_fullscreen(ctx, !self.media_fullscreen);
            } else if self.media_fullscreen && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.set_media_fullscreen(ctx, false);
            }
        } else if self.media_fullscreen {
            self.set_media_fullscreen(ctx, false);
        }

        if self.media_fullscreen {
            egui::CentralPanel::default()
                .frame(Frame::none().fill(pal.stage_dark).inner_margin(Margin::same(8.0)))
                .show(ctx, |ui| {
                    self.render_media_fullscreen(ctx, ui);
                });
            return;
        }

        egui::TopBottomPanel::top("senkron_top_header")
            .exact_height(60.0)
            .frame(
                Frame::none()
                    .fill(pal.surface_elevated)
                    .inner_margin(Margin::symmetric(20.0, 10.0))
                    .stroke(Stroke::new(1.0_f32, pal.border_whisper)),
            )
            .show(ctx, |ui| {
                self.render_header(ui);
            });

        egui::CentralPanel::default()
            .frame(Frame::none().fill(pal.canvas_bg).inner_margin(Margin::same(0.0)))
            .show(ctx, |ui| match self.page {
                ActivePage::Home => self.render_home(ui),
                ActivePage::Notes => self.render_notes(ui),
                ActivePage::Files => self.render_files(ui),
                ActivePage::Clipboard => self.render_clipboard(ui),
                ActivePage::Media => self.render_media(ctx, ui),
            });

        if self.connect_modal_open {
            self.render_connect_modal(ctx);
        }

        if self.pairing_modal.is_some() {
            self.render_pairing_modal(ctx);
        }

        if self.window_picker_open {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.window_picker_open = false;
            } else {
                self.render_window_picker_modal(ctx);
            }
        }

        if let Some((ok, ref msg, _)) = self.toast.clone() {
            egui::Area::new(egui::Id::new("senkron_toast"))
                .anchor(egui::Align2::RIGHT_BOTTOM, Vec2::new(-24.0, -24.0))
                .show(ctx, |ui| {
                    let (bg, fg, border) = if ok {
                        (
                            pal.emerald_wash,
                            pal.emerald,
                            pal.emerald_toast_border,
                        )
                    } else {
                        (
                            pal.crimson_wash,
                            pal.crimson,
                            pal.crimson_toast_border,
                        )
                    };
                    Frame::none()
                        .fill(bg)
                        .stroke(Stroke::new(1.0_f32, border))
                        .rounding(Rounding::same(12.0))
                        .inner_margin(Margin::symmetric(16.0, 10.0))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(msg)
                                    .font(FontId::new(
                                        13.0,
                                        FontFamily::Name("ui_semibold".into()),
                                    ))
                                    .color(fg),
                            );
                        });
                });
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.tray = None;
    }
}

impl SenkronApp {
    fn render_header(&mut self, ui: &mut egui::Ui) {
        let pal = self.palette();
        let header_w = ui.available_width();
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;

            if self.page != ActivePage::Home {
                let back_btn = egui::Button::new(
                    RichText::new(tr("<- Ana Sayfa", "<- Home"))
                        .font(FontId::new(13.0, FontFamily::Name("ui_semibold".into())))
                        .color(pal.ink_primary),
                )
                .fill(pal.surface_recessed)
                .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                .rounding(Rounding::same(10.0))
                .min_size(Vec2::new(0.0, 34.0));
                if ui.add(back_btn).clicked() {
                    self.flush_editor_if_dirty(true);
                    self.page = ActivePage::Home;
                }
            }

            let (logo_rect, logo_resp) =
                ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
            paint_brand_mark(ui.painter(), logo_rect, pal);
            if logo_resp.clicked() && self.page != ActivePage::Home {
                self.flush_editor_if_dirty(true);
                self.page = ActivePage::Home;
            }

            let title_text = match self.page {
                ActivePage::Home => "Senkron",
                ActivePage::Notes => tr("Not Defteri", "Notes"),
                ActivePage::Files => tr("Dosya Transferi", "File Transfer"),
                ActivePage::Clipboard => tr("Ortak Pano", "Shared Clipboard"),
                ActivePage::Media => tr("Medya & Ekran", "Media & Screen"),
            };
            ui.label(
                RichText::new(title_text)
                    .font(FontId::new(20.0, FontFamily::Name("display_bold".into())))
                    .color(pal.ink_primary),
            );

            if header_w >= 760.0 {
                Frame::none()
                    .fill(pal.surface_recessed)
                    .rounding(Rounding::same(8.0))
                    .inner_margin(Margin::symmetric(10.0, 5.0))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("{} · :{}", self.device_name, self.ws_port))
                                .font(FontId::new(11.5, FontFamily::Monospace))
                                .color(pal.ink_body),
                        );
                    });
            }

            let best = self.best_peer();
            let connected = best.is_some();
            let (pill_bg, pill_border, dot_col, text_col, status_txt) = match best {
                Some(p) if p.transport == "usb" => {
                    let lbl = tr("USB Kablolu", "USB Wired");
                    let txt = match p.rtt_ms {
                        Some(r) => format!("{lbl} · {r} ms"),
                        None => lbl.to_string(),
                    };
                    (
                        pal.surface_recessed,
                        pal.border_focused,
                        pal.emerald,
                        pal.ink_primary,
                        txt,
                    )
                }
                Some(p) if p.transport == "p2p" => {
                    let lbl = tr("Uzaktan P2P", "Remote P2P");
                    let txt = match p.rtt_ms {
                        Some(r) => format!("{lbl} · {r} ms"),
                        None => lbl.to_string(),
                    };
                    (
                        pal.terracotta_wash,
                        pal.terracotta_border,
                        pal.terracotta,
                        pal.terracotta,
                        txt,
                    )
                }
                Some(p) if p.transport == "bt" => {
                    let txt = match p.rtt_ms {
                        Some(r) => format!("Bluetooth · {r} ms"),
                        None => "Bluetooth".to_string(),
                    };
                    (pal.slate_wash, pal.slate_border, pal.slate_ink, pal.slate_ink, txt)
                }
                Some(p) => {
                    let lbl = tr("Ev Wi-Fi", "Home Wi-Fi");
                    let txt = match p.rtt_ms {
                        Some(r) => format!("{lbl} · {r} ms"),
                        None => lbl.to_string(),
                    };
                    (
                        pal.emerald_wash,
                        pal.emerald_border,
                        pal.emerald,
                        pal.emerald,
                        txt,
                    )
                }
                None => (
                    pal.amber_wash,
                    pal.amber_border,
                    pal.amber,
                    pal.amber,
                    tr("Cihaz Aranıyor...", "Searching for Devices...").to_string(),
                ),
            };

            Frame::none()
                .fill(pill_bg)
                .stroke(Stroke::new(1.0_f32, pill_border))
                .rounding(Rounding::same(255.0))
                .inner_margin(Margin::symmetric(12.0, 6.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 7.0;
                        let (dot_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                        let alpha = if connected {
                            let t = self.start_time.elapsed().as_secs_f32() * 2.6;
                            ((t.sin() * 0.3 + 0.7) * 255.0) as u8
                        } else {
                            255
                        };
                        let animated_dot = Color32::from_rgba_unmultiplied(
                            dot_col.r(),
                            dot_col.g(),
                            dot_col.b(),
                            alpha,
                        );
                        ui.painter()
                            .circle_filled(dot_rect.center(), 3.8, animated_dot);
                        ui.label(
                            RichText::new(status_txt)
                                .font(FontId::new(12.0, FontFamily::Monospace))
                                .color(text_col),
                        );
                    });
                });

            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 10.0;

                match self.page {
                    ActivePage::Notes => {
                        let new_btn = egui::Button::new(
                            RichText::new(tr("+ Yeni Not", "+ New Note"))
                                .font(FontId::new(13.0, FontFamily::Name("ui_semibold".into())))
                                .color(pal.on_accent),
                        )
                        .fill(pal.terracotta)
                        .stroke(Stroke::NONE)
                        .rounding(Rounding::same(10.0))
                        .min_size(Vec2::new(0.0, 38.0));
                        if ui.add(new_btn).clicked() {
                            self.create_new_note();
                        }

                        let search_w = if header_w < 820.0 { 140.0 } else { 210.0 };
                        Frame::none()
                            .fill(pal.surface_recessed)
                            .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                            .rounding(Rounding::same(10.0))
                            .inner_margin(Margin::symmetric(10.0, 6.0))
                            .show(ui, |ui| {
                                ui.add_sized(
                                    Vec2::new(search_w, 22.0),
                                    egui::TextEdit::singleline(&mut self.note_search)
                                        .hint_text(tr("Notlarda ara...", "Search notes..."))
                                        .frame(false)
                                        .font(FontId::new(13.0, FontFamily::Proportional)),
                                );
                            });
                    }
                    ActivePage::Files => {
                        let mut auto = self.auto_accept_files;
                        if toggle_switch(ui, tr("Otomatik Kabul", "Auto-Accept"), &mut auto, pal) {
                            self.auto_accept_files = auto;
                            self.engine.set_auto_accept_files(auto);
                        }
                    }
                    ActivePage::Clipboard => {
                        let mut auto = self.clipboard_bridge.auto_sync.load(Ordering::Relaxed);
                        if toggle_switch(ui,
                            tr("Otomatik Pano Senkronu", "Auto Clipboard Sync"),
                            &mut auto, pal) {
                            self.clipboard_bridge
                                .auto_sync
                                .store(auto, Ordering::Relaxed);
                        }
                    }
                    ActivePage::Media => {
                        for (label, mode) in [
                            (tr("2. Ekran Modu", "2nd Display Mode"), MediaMode::SecondDisplay),
                            (tr("PC Ekranını Paylaş", "Share PC Screen"), MediaMode::SharePc),
                            (
                                tr("Telefonu İzle & Yönet", "Watch & Control Phone"),
                                MediaMode::WatchPhone,
                            ),
                        ] {
                            let active = self.media_mode == mode;
                            let btn = egui::Button::new(
                                RichText::new(label)
                                    .font(FontId::new(12.0, FontFamily::Name("ui_semibold".into())))
                                    .color(if active { pal.chip_active_fg } else { pal.ink_primary }),
                            )
                            .fill(if active {
                                pal.chip_active_bg
                            } else {
                                pal.surface_recessed
                            })
                            .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                            .rounding(Rounding::same(10.0))
                            .min_size(Vec2::new(0.0, 34.0));
                            if ui.add(btn).clicked() {
                                self.media_mode = mode;
                                if mode == MediaMode::SecondDisplay {
                                    self.refresh_display_targets();
                                }
                            }
                        }
                    }
                    ActivePage::Home => {}
                }

                let lang_btn = egui::Button::new(
                    RichText::new(if is_en() { "TR" } else { "EN" })
                        .font(FontId::new(12.5, FontFamily::Monospace))
                        .color(pal.ink_primary),
                )
                .fill(pal.surface_recessed)
                .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                .rounding(Rounding::same(10.0))
                .min_size(Vec2::new(38.0, 36.0));
                if ui
                    .add(lang_btn)
                    .on_hover_text(tr("Switch to English", "Türkçeye geç"))
                    .clicked()
                {
                    let next = i18n::lang().toggled();
                    i18n::set_lang(next);
                    let store = Arc::clone(&self.engine.store);
                    self.rt.spawn(async move {
                        let _ = store.lock().await.set_language(next);
                    });
                }

                let (theme_rect, theme_resp) =
                    ui.allocate_exact_size(Vec2::new(38.0, 36.0), Sense::click());
                let theme_fill = if theme_resp.hovered() {
                    pal.surface_hover
                } else {
                    pal.surface_recessed
                };
                let theme_stroke = if theme_resp.hovered() {
                    pal.border_focused
                } else {
                    pal.border_whisper
                };
                ui.painter()
                    .rect_filled(theme_rect, Rounding::same(10.0), theme_fill);
                ui.painter().rect_stroke(
                    theme_rect,
                    Rounding::same(10.0),
                    Stroke::new(1.0_f32, theme_stroke),
                );
                paint_theme_toggle_icon(ui.painter(), theme_rect.center(), self.theme, pal.ink_primary);
                let theme_tip = if self.theme.is_dark() {
                    tr("Açık temaya geç", "Switch to Light theme")
                } else {
                    tr("Koyu temaya geç", "Switch to Dark theme")
                };
                if theme_resp.on_hover_text(theme_tip).clicked() {
                    let next = self.theme.toggled();
                    self.theme = next;
                    apply_theme_visuals(ui.ctx(), next);
                    let store = Arc::clone(&self.engine.store);
                    self.rt.spawn(async move {
                        let _ = store.lock().await.set_theme(next);
                    });
                }

                let ip_btn = egui::Button::new(
                    RichText::new(tr("IP ile Bağlan", "Connect via IP"))
                        .font(FontId::new(13.0, FontFamily::Name("ui_semibold".into())))
                        .color(pal.ink_primary),
                )
                .fill(pal.surface_recessed)
                .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                .rounding(Rounding::same(10.0))
                .min_size(Vec2::new(0.0, 36.0));
                if ui.add(ip_btn).clicked() {
                    self.connect_modal_open = true;
                }
            });
        });
    }

    fn render_home(&mut self, ui: &mut egui::Ui) {
        let pal = self.palette();
        egui::ScrollArea::vertical().show(ui, |ui| {
            Frame::none()
                .inner_margin(Margin::symmetric(24.0, 18.0))
                .show(ui, |ui| {
                    let avail_w = ui.available_width().clamp(260.0, 1260.0);
                    ui.set_width(avail_w);

                    // Compact title row (34px)
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(tr("Senkron Çalışma Alanı", "Senkron Workspace"))
                                .font(FontId::new(22.0, FontFamily::Name("display_bold".into())))
                                .color(pal.ink_primary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(self.primary_ip_port())
                                    .font(FontId::new(11.0, FontFamily::Monospace))
                                    .color(pal.ink_muted),
                            );
                        });
                    });

                    ui.add_space(10.0);
                    // Band 1: Kompakt Bağlantı Kanalları Şeridi + açılır Gelişmiş çekmecesi
                    self.render_connection_channels_strip(ui, avail_w);
                    if self.home_advanced_open {
                        ui.add_space(8.0);
                        self.render_home_advanced_drawer(ui, avail_w);
                    }

                    ui.add_space(14.0);

                    // Band 2: Dengeli Üst Kart Satırı (Not Defteri %60 | Eşleşmiş Cihazlar %40)
                    if avail_w >= 860.0 {
                        let gap = 16.0;
                        let left_w = ((avail_w - gap) * 0.60).floor();
                        let right_w = avail_w - gap - left_w;

                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            ui.allocate_ui_with_layout(
                                Vec2::new(left_w, 0.0),
                                egui::Layout::top_down(Align::Min),
                                |ui| {
                                    self.render_featured_notes_card(ui, left_w);
                                },
                            );
                            ui.allocate_ui_with_layout(
                                Vec2::new(right_w, 0.0),
                                egui::Layout::top_down(Align::Min),
                                |ui| {
                                    self.render_paired_devices_card(ui, right_w);
                                },
                            );
                        });

                        ui.add_space(16.0);
                        ui.label(
                            RichText::new(tr("MODÜLLER", "MODULES"))
                                .font(FontId::new(12.0, FontFamily::Name("display_bold".into())))
                                .color(pal.ink_muted),
                        );
                        ui.add_space(8.0);

                        // Band 3: 3 eşit sütun
                        let card_gap = 16.0;
                        let card_w = ((avail_w - card_gap * 2.0) / 3.0).floor();
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = card_gap;
                            self.render_files_module_card(ui, card_w);
                            self.render_clipboard_module_card(ui, card_w);
                            self.render_media_module_card(ui, card_w);
                        });
                    } else if avail_w >= 560.0 {
                        self.render_featured_notes_card(ui, avail_w);
                        ui.add_space(12.0);
                        self.render_paired_devices_card(ui, avail_w);
                        ui.add_space(14.0);
                        ui.label(
                            RichText::new(tr("MODÜLLER", "MODULES"))
                                .font(FontId::new(12.0, FontFamily::Name("display_bold".into())))
                                .color(pal.ink_muted),
                        );
                        ui.add_space(8.0);
                        let gap = 14.0;
                        let col_w = ((avail_w - gap) / 2.0).floor();
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            self.render_files_module_card(ui, col_w);
                            self.render_clipboard_module_card(ui, col_w);
                        });
                        ui.add_space(12.0);
                        self.render_media_module_card(ui, avail_w);
                    } else {
                        self.render_featured_notes_card(ui, avail_w);
                        ui.add_space(12.0);
                        self.render_paired_devices_card(ui, avail_w);
                        ui.add_space(14.0);
                        ui.label(
                            RichText::new(tr("MODÜLLER", "MODULES"))
                                .font(FontId::new(12.0, FontFamily::Name("display_bold".into())))
                                .color(pal.ink_muted),
                        );
                        ui.add_space(8.0);
                        self.render_files_module_card(ui, avail_w);
                        ui.add_space(10.0);
                        self.render_clipboard_module_card(ui, avail_w);
                        ui.add_space(10.0);
                        self.render_media_module_card(ui, avail_w);
                    }
                });
        });
    }

    fn render_featured_notes_card(&mut self, ui: &mut egui::Ui, width: f32) {
        let pal = self.palette();
        let total_notes = self.notes.len();
        let pinned_notes = self.notes.iter().filter(|n| n.pinned).count();
        let inner_w = (width - 40.0).max(160.0);
        Frame::none()
            .fill(pal.surface_elevated)
            .stroke(Stroke::new(1.5_f32, pal.border_whisper))
            .rounding(Rounding::same(20.0))
            .inner_margin(Margin::same(20.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        status_pill(
                            ui,
                            tr("Aktif Modül", "Active Module"),
                            pal.emerald,
                            pal.emerald_wash,
                        );
                        let synced = !self.peers.is_empty();
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(if synced {
                                    tr("Anlık Eşitlendi", "Live Synced")
                                } else {
                                    tr("Yerel Kayıt", "Local Only")
                                })
                                .font(FontId::new(12.0, FontFamily::Monospace))
                                .color(if synced { pal.emerald } else { pal.ink_muted }),
                            );
                        });
                    });
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(tr("Not Defteri", "Notes"))
                            .font(FontId::new(20.0, FontFamily::Name("display_bold".into())))
                            .color(pal.ink_primary),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(tr(
                            "Cihazlarınız arasında anlık paylaşılan not kartları. Sıfır bulut bağımlılığı, anlık eşitleme.",
                            "Note cards shared instantly across your devices. Zero cloud dependency, real-time sync.",
                        ))
                        .font(FontId::new(13.5, FontFamily::Proportional))
                        .color(pal.ink_body),
                    );
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        let notes_meta = if is_en() {
                            format!("{total_notes} Notes · {pinned_notes} Pinned")
                        } else {
                            format!("{total_notes} Not · {pinned_notes} Sabitlenen")
                        };
                        ui.label(
                            RichText::new(notes_meta)
                                .font(FontId::new(12.0, FontFamily::Monospace))
                                .color(pal.ink_muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            let open_btn = egui::Button::new(
                                RichText::new(tr("Not Defterini Aç", "Open Notes"))
                                    .font(FontId::new(13.0, FontFamily::Name("ui_semibold".into())))
                                    .color(pal.on_accent),
                            )
                            .fill(pal.terracotta)
                            .stroke(Stroke::NONE)
                            .rounding(Rounding::same(10.0))
                            .min_size(Vec2::new(0.0, 38.0));
                            if ui.add(open_btn).clicked() {
                                self.page = ActivePage::Notes;
                            }
                        });
                    });
                });
            });
    }

    fn render_files_module_card(&mut self, ui: &mut egui::Ui, card_w: f32) {
        let active_tr = self
            .transfers
            .iter()
            .filter(|t| {
                t.record.status == "transferring"
                    || t.record.status == "pending_approval"
                    || t.record.status == "verifying"
            })
            .count();
        let done_tr = self
            .transfers
            .iter()
            .filter(|t| t.record.status == "verified")
            .count();
        let telemetry = if is_en() {
            format!("{active_tr} Active · {done_tr} Completed")
        } else {
            format!("{active_tr} Aktif · {done_tr} Tamamlanan")
        };
        if self.render_active_module_card(
            ui,
            card_w,
            tr("Dosya Transferi", "File Transfer"),
            tr(
                "USB, Wi-Fi, Uzaktan veya Bluetooth ile hızlı dosya aktarımı.",
                "Fast file transfers over USB, Wi-Fi, Remote P2P, or Bluetooth.",
            ),
            &telemetry,
            tr("Dosya Transferini Aç", "Open File Transfer"),
        ) {
            self.page = ActivePage::Files;
        }
    }

    fn render_clipboard_module_card(&mut self, ui: &mut egui::Ui, card_w: f32) {
        let clip_count = self.clipboard_items.len();
        let telemetry = if is_en() {
            format!("{clip_count} Items · Last 30")
        } else {
            format!("{clip_count} Öğe · Son 30")
        };
        if self.render_active_module_card(
            ui,
            card_w,
            tr("Ortak Pano", "Shared Clipboard"),
            tr(
                "Cihazlar arası anlık metin, bağlantı ve görsel panosu.",
                "Real-time text, link, and image clipboard across devices.",
            ),
            &telemetry,
            tr("Ortak Panoyu Aç", "Open Clipboard"),
        ) {
            self.page = ActivePage::Clipboard;
        }
    }

    fn render_media_module_card(&mut self, ui: &mut egui::Ui, card_w: f32) {
        let pal = self.palette();
        let bt_only = self.is_bt_only();
        let telemetry = if self.second_display_active {
            tr("2. Ekran Aktif", "2nd Display Active").to_string()
        } else if self.pc_stream_active {
            tr("PC Yayını Aktif", "PC Stream Active").to_string()
        } else if self.phone_stream_active {
            if is_en() {
                format!("Live · {:.0} FPS", self.remote_screen_fps.max(1.0))
            } else {
                format!("Canlı · {:.0} FPS", self.remote_screen_fps.max(1.0))
            }
        } else if bt_only {
            tr("Bluetooth · Önizleme", "Bluetooth · Preview").to_string()
        } else {
            tr("Hazır · 60 FPS H.264", "Ready · 60 FPS H.264").to_string()
        };
        if self.render_active_module_card_colored(
            ui,
            card_w,
            tr("Medya & Ekran", "Media & Screen"),
            tr(
                "İki yönlü canlı ekran yansıtma, 2. ekran modu ve uzaktan kontrol.",
                "Two-way live screen mirroring, 2nd display mode, and remote control.",
            ),
            &telemetry,
            if bt_only { pal.slate_ink } else { pal.ink_muted },
            tr("Medya & Ekranı Aç", "Open Media & Screen"),
        ) {
            self.page = ActivePage::Media;
            self.refresh_display_targets();
        }
    }

    fn render_active_module_card(
        &self,
        ui: &mut egui::Ui,
        card_w: f32,
        title: &str,
        desc: &str,
        telemetry: &str,
        cta: &str,
    ) -> bool {
        let pal = self.palette();
        self.render_active_module_card_colored(
            ui,
            card_w,
            title,
            desc,
            telemetry,
            pal.ink_muted,
            cta,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn render_active_module_card_colored(
        &self,
        ui: &mut egui::Ui,
        card_w: f32,
        title: &str,
        desc: &str,
        telemetry: &str,
        telemetry_col: Color32,
        cta: &str,
    ) -> bool {
        let pal = self.palette();
        let mut clicked = false;
        let inner_w = (card_w - 36.0).max(140.0);
        Frame::none()
            .fill(pal.surface_elevated)
            .stroke(Stroke::new(1.2_f32, pal.border_whisper))
            .rounding(Rounding::same(16.0))
            .inner_margin(Margin::same(18.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.set_min_height(148.0);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        status_pill(
                            ui,
                            tr("Aktif Modül", "Active Module"),
                            pal.emerald,
                            pal.emerald_wash,
                        );
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(telemetry)
                                    .font(FontId::new(11.0, FontFamily::Monospace))
                                    .color(telemetry_col),
                            );
                        });
                    });
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(title)
                            .font(FontId::new(16.0, FontFamily::Name("display_bold".into())))
                            .color(pal.ink_primary),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(desc)
                            .font(FontId::new(12.5, FontFamily::Proportional))
                            .color(pal.ink_body),
                    );
                    ui.add_space(12.0);
                    let btn = egui::Button::new(
                        RichText::new(cta)
                            .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                            .color(pal.on_accent),
                    )
                    .fill(pal.terracotta)
                    .stroke(Stroke::NONE)
                    .rounding(Rounding::same(10.0));
                    if ui.add_sized([inner_w, 34.0], btn).clicked() {
                        clicked = true;
                    }
                });
            });
        clicked
    }

    fn render_paired_devices_card(&self, ui: &mut egui::Ui, width: f32) {
        let pal = self.palette();
        let inner_w = (width - 36.0).max(160.0);
        Frame::none()
            .fill(pal.surface_elevated)
            .stroke(Stroke::new(1.0_f32, pal.border_whisper))
            .rounding(Rounding::same(16.0))
            .inner_margin(Margin::same(18.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(tr("Eşleşmiş Cihazlar", "Paired Devices"))
                                .font(FontId::new(16.0, FontFamily::Name("display_bold".into())))
                                .color(pal.ink_primary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            status_pill(
                                ui,
                                &format!("{}", self.paired_devices.len()),
                                pal.ink_body,
                                pal.surface_recessed,
                            );
                        });
                    });
                    ui.add_space(12.0);

                    if self.paired_devices.is_empty() {
                        Frame::none()
                            .fill(pal.surface_muted)
                            .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                            .rounding(Rounding::same(12.0))
                            .inner_margin(Margin::same(14.0))
                            .show(ui, |ui| {
                                ui.set_width((inner_w - 28.0).max(120.0));
                                ui.label(
                                    RichText::new(tr(
                                        "Henüz eşleşmiş cihaz yok. İlk bağlantıda 3 sayılı güvenlik onayı istenecektir.",
                                        "No paired devices yet. A 3-number security confirmation will be requested on first connection.",
                                    ))
                                    .font(FontId::new(13.0, FontFamily::Proportional))
                                    .color(pal.ink_muted),
                                );
                            });
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt("home_paired_devices_scroll")
                            .max_height(140.0)
                            .show(ui, |ui| {
                                for dev in &self.paired_devices {
                                    Frame::none()
                                        .fill(pal.surface_muted)
                                        .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                                        .rounding(Rounding::same(12.0))
                                        .inner_margin(Margin::same(12.0))
                                        .show(ui, |ui| {
                                            ui.set_width((inner_w - 24.0).max(120.0));
                                            ui.horizontal(|ui| {
                                                let active_transport = self
                                                    .peers
                                                    .iter()
                                                    .filter(|p| p.device_id == dev.device_id)
                                                    .max_by_key(|p| transport_rank(&p.transport))
                                                    .map(|p| (p.transport.as_str(), p.rtt_ms));
                                                let (dot_col, status_txt) = match active_transport {
                                                    Some(("usb", r)) => (
                                                        pal.emerald,
                                                        r.map(|ms| format!("USB · {ms} ms"))
                                                            .unwrap_or_else(|| "USB".to_string()),
                                                    ),
                                                    Some(("p2p", r)) => {
                                                        let lbl = tr("Uzaktan P2P", "Remote P2P");
                                                        (
                                                            pal.terracotta,
                                                            r.map(|ms| format!("{lbl} · {ms} ms"))
                                                                .unwrap_or_else(|| lbl.to_string()),
                                                        )
                                                    }
                                                    Some(("bt", r)) => (
                                                        pal.slate_ink,
                                                        r.map(|ms| format!("Bluetooth · {ms} ms"))
                                                            .unwrap_or_else(|| "Bluetooth".to_string()),
                                                    ),
                                                    Some((_, r)) => {
                                                        let lbl = tr("Ev Wi-Fi", "Home Wi-Fi");
                                                        (
                                                            pal.emerald,
                                                            r.map(|ms| format!("{lbl} · {ms} ms"))
                                                                .unwrap_or_else(|| lbl.to_string()),
                                                        )
                                                    }
                                                    None if dev.online => {
                                                        let lbl = tr("Çevrimiçi", "Online");
                                                        (
                                                            pal.emerald,
                                                            dev.rtt_ms
                                                                .map(|ms| format!("{lbl} · {ms} ms"))
                                                                .unwrap_or_else(|| lbl.to_string()),
                                                        )
                                                    }
                                                    None => (
                                                        pal.ink_muted,
                                                        tr("Çevrimdışı", "Offline").to_string(),
                                                    ),
                                                };
                                                let (dot_r, _) = ui.allocate_exact_size(
                                                    Vec2::splat(8.0),
                                                    Sense::hover(),
                                                );
                                                ui.painter().circle_filled(dot_r.center(), 4.0, dot_col);
                                                ui.label(
                                                    RichText::new(&dev.device_name)
                                                        .font(FontId::new(
                                                            14.0,
                                                            FontFamily::Name("display_bold".into()),
                                                        ))
                                                        .color(pal.ink_primary),
                                                );
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        ui.label(
                                                            RichText::new(status_txt)
                                                                .font(FontId::new(
                                                                    11.5,
                                                                    FontFamily::Monospace,
                                                                ))
                                                                .color(dot_col),
                                                        );
                                                    },
                                                );
                                            });
                                            ui.add_space(6.0);
                                            ui.horizontal(|ui| {
                                                let plat = if dev.platform == "android" {
                                                    "Android"
                                                } else {
                                                    "Windows"
                                                };
                                                let sub_txt = if dev.last_ip.is_empty() {
                                                    plat.to_string()
                                                } else {
                                                    format!("{plat} · {}", dev.last_ip)
                                                };
                                                ui.label(
                                                    RichText::new(sub_txt)
                                                        .font(FontId::new(11.5, FontFamily::Monospace))
                                                        .color(pal.ink_muted),
                                                );
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        let unpair_btn = egui::Button::new(
                                                            RichText::new(tr(
                                                                "Eşleşmeyi Kaldır",
                                                                "Unpair",
                                                            ))
                                                                .font(FontId::new(
                                                                    12.0,
                                                                    FontFamily::Name("ui_semibold".into()),
                                                                ))
                                                                .color(pal.crimson),
                                                        )
                                                        .fill(pal.crimson_wash)
                                                        .stroke(Stroke::NONE)
                                                        .rounding(Rounding::same(8.0));
                                                        if ui.add(unpair_btn).clicked() {
                                                            let eng = Arc::clone(&self.engine);
                                                            let did = dev.device_id.clone();
                                                            self.rt.spawn(async move {
                                                                let _ = eng.unpair_device(&did).await;
                                                            });
                                                        }
                                                    },
                                                );
                                            });
                                        });
                                    ui.add_space(8.0);
                                }
                            });
                    }
                });
            });
    }

    fn render_channel_chip(
        ui: &mut egui::Ui,
        label: &str,
        bg: Color32,
        border: Color32,
        fg: Color32,
        dot: Color32,
        tooltip: Option<&str>,
    ) {
        let resp = Frame::none()
            .fill(bg)
            .stroke(Stroke::new(1.0_f32, border))
            .rounding(Rounding::same(255.0))
            .inner_margin(Margin::symmetric(10.0, 5.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (dot_r, _) = ui.allocate_exact_size(Vec2::splat(6.0), Sense::hover());
                    ui.painter().circle_filled(dot_r.center(), 3.0, dot);
                    ui.label(
                        RichText::new(label)
                            .font(FontId::new(11.5, FontFamily::Monospace))
                            .color(fg),
                    );
                });
            })
            .response;
        if let Some(tip) = tooltip {
            resp.on_hover_text(tip);
        }
    }

    fn render_connection_channels_strip(&mut self, ui: &mut egui::Ui, width: f32) {
        let pal = self.palette();
        let inner_w = (width - 36.0).max(160.0);
        let usb_peer = self.peer_for_transport("usb").map(|p| p.rtt_ms);
        let lan_peer = self.peer_for_transport("lan").map(|p| p.rtt_ms);
        let p2p_peer = self.peer_for_transport("p2p").map(|p| p.rtt_ms);
        let bt_peer = self.peer_for_transport("bt").map(|p| p.rtt_ms);
        let new_disc_count = self.discovered.iter().filter(|d| !d.connected).count();

        Frame::none()
            .fill(pal.surface_elevated)
            .stroke(Stroke::new(1.0_f32, pal.border_whisper))
            .rounding(Rounding::same(16.0))
            .inner_margin(Margin::symmetric(18.0, 14.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.vertical(|ui| {
                    // Row 1: Canlı Kanal Durum Çipleri + Keşfedilen Yeni Cihaz
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                        ui.label(
                            RichText::new(tr("BAĞLANTI KANALLARI", "CONNECTION CHANNELS"))
                                .font(FontId::new(11.0, FontFamily::Name("display_bold".into())))
                                .color(pal.ink_muted),
                        );

                        if let Some(rtt_ms) = usb_peer {
                            let lbl = rtt_ms
                                .map(|r| format!("USB · {r} ms"))
                                .unwrap_or_else(|| tr("USB · Bağlı", "USB · Connected").to_string());
                            Self::render_channel_chip(
                                ui,
                                &lbl,
                                pal.surface_recessed,
                                pal.border_focused,
                                pal.ink_primary,
                                pal.emerald,
                                Some(tr(
                                    "Kablo takıp telefonda USB Paylaşımını açın — otomatik geçer.",
                                    "Plug in USB and enable USB Tethering on your phone — switches automatically.",
                                )),
                            );
                        } else if self.usb_detected || self.adb_bridge_active {
                            Self::render_channel_chip(
                                ui,
                                tr("USB · Hazır", "USB · Ready"),
                                pal.amber_wash,
                                pal.amber_border,
                                pal.amber,
                                pal.amber,
                                Some(tr(
                                    "Kablo algılandı. Telefondan USB Paylaşımını açın veya USB Hata Ayıklamayı onaylayın.",
                                    "Cable detected. Enable USB Tethering or approve USB Debugging on your phone.",
                                )),
                            );
                        } else {
                            Self::render_channel_chip(
                                ui,
                                tr("USB · Bağlı Değil", "USB · Disconnected"),
                                pal.surface_muted,
                                pal.border_whisper,
                                pal.ink_muted,
                                pal.ink_muted,
                                Some(tr(
                                    "Kablo takıp telefonda USB Paylaşımını açın — otomatik geçer.",
                                    "Plug in USB and enable USB Tethering on your phone — switches automatically.",
                                )),
                            );
                        }

                        if let Some(rtt_ms) = lan_peer {
                            let lbl = rtt_ms
                                .map(|r| format!("Wi-Fi · {r} ms"))
                                .unwrap_or_else(|| {
                                    tr("Wi-Fi · Bağlı", "Wi-Fi · Connected").to_string()
                                });
                            Self::render_channel_chip(
                                ui,
                                &lbl,
                                pal.emerald_wash,
                                pal.emerald_border,
                                pal.emerald,
                                pal.emerald,
                                None,
                            );
                        } else {
                            Self::render_channel_chip(
                                ui,
                                tr("Wi-Fi · Hazır", "Wi-Fi · Ready"),
                                pal.surface_recessed,
                                pal.border_whisper,
                                pal.ink_body,
                                pal.ink_muted,
                                None,
                            );
                        }

                        if let Some(rtt_ms) = p2p_peer {
                            let lbl = rtt_ms
                                .map(|r| format!("P2P · {r} ms"))
                                .unwrap_or_else(|| tr("P2P · Bağlı", "P2P · Connected").to_string());
                            Self::render_channel_chip(
                                ui,
                                &lbl,
                                pal.terracotta_wash,
                                pal.terracotta_border,
                                pal.terracotta,
                                pal.terracotta,
                                None,
                            );
                        } else if self.remote_access_enabled {
                            Self::render_channel_chip(
                                ui,
                                tr("P2P · Hazır", "P2P · Ready"),
                                pal.emerald_wash,
                                pal.emerald_border,
                                pal.emerald,
                                pal.emerald,
                                None,
                            );
                        } else {
                            Self::render_channel_chip(
                                ui,
                                tr("P2P · Kapalı", "P2P · Off"),
                                pal.surface_muted,
                                pal.border_whisper,
                                pal.ink_muted,
                                pal.ink_muted,
                                None,
                            );
                        }

                        if let Some(rtt_ms) = bt_peer {
                            let lbl = rtt_ms
                                .map(|r| format!("Bluetooth · {r} ms"))
                                .unwrap_or_else(|| {
                                    tr("Bluetooth · Bağlı", "Bluetooth · Connected").to_string()
                                });
                            Self::render_channel_chip(
                                ui,
                                &lbl,
                                pal.slate_wash,
                                pal.slate_border,
                                pal.slate_ink,
                                pal.slate_ink,
                                None,
                            );
                        } else if !self.bluetooth_available {
                            Self::render_channel_chip(
                                ui,
                                tr("Bluetooth · Yok", "Bluetooth · Unavailable"),
                                pal.surface_muted,
                                pal.border_whisper,
                                pal.ink_muted,
                                pal.ink_muted,
                                None,
                            );
                        } else if self.bluetooth_enabled {
                            Self::render_channel_chip(
                                ui,
                                tr("Bluetooth · Hazır", "Bluetooth · Ready"),
                                pal.slate_wash,
                                pal.slate_border,
                                pal.slate_ink,
                                pal.slate_ink,
                                None,
                            );
                        } else {
                            Self::render_channel_chip(
                                ui,
                                tr("Bluetooth · Kapalı", "Bluetooth · Off"),
                                pal.surface_muted,
                                pal.border_whisper,
                                pal.ink_muted,
                                pal.ink_muted,
                                None,
                            );
                        }

                        if new_disc_count > 0 {
                            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                let disc_lbl = if is_en() {
                                    format!("{new_disc_count} New Devices")
                                } else {
                                    format!("{new_disc_count} Yeni Cihaz")
                                };
                                let disc_btn = egui::Button::new(
                                    RichText::new(disc_lbl)
                                        .font(FontId::new(
                                            11.5,
                                            FontFamily::Name("ui_semibold".into()),
                                        ))
                                        .color(pal.terracotta),
                                )
                                .fill(pal.terracotta_wash)
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    pal.terracotta_border,
                                ))
                                .rounding(Rounding::same(255.0))
                                .min_size(Vec2::new(0.0, 28.0));
                                if ui.add(disc_btn).clicked() {
                                    self.connect_modal_open = true;
                                }
                            });
                        }
                    });

                    // Divider
                    ui.add_space(8.0);
                    let (div_rect, _) =
                        ui.allocate_exact_size(Vec2::new(inner_w, 1.0), Sense::hover());
                    ui.painter().rect_filled(div_rect, Rounding::ZERO, pal.border_whisper);
                    ui.add_space(8.0);

                    // Row 2: Hızlı Kanal Anahtarları + Gelişmiş Çekmece Tetikleyici
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(16.0, 8.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.label(
                                RichText::new(tr("Uzaktan Erişim", "Remote Access"))
                                    .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                                    .color(pal.ink_primary),
                            )
                            .on_hover_text(tr(
                                "Ev dışındayken eşleşmiş telefonunuzdan şifreli doğrudan erişimi açar",
                                "Enables encrypted direct access from your paired phone when away from home",
                            ));
                            let mut enabled = self.remote_access_enabled;
                            if emerald_switch(ui, &mut enabled, pal) {
                                self.remote_access_enabled = enabled;
                                let eng = Arc::clone(&self.engine);
                                self.rt.spawn(async move {
                                    let _ = eng.set_remote_access_enabled(enabled).await;
                                });
                            }
                        });

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.label(
                                RichText::new("Bluetooth")
                                    .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                                    .color(if self.bluetooth_available {
                                        pal.ink_primary
                                    } else {
                                        pal.ink_muted
                                    }),
                            );
                            if self.bluetooth_available {
                                let mut bt_on = self.bluetooth_enabled;
                                if emerald_switch(ui, &mut bt_on, pal) {
                                    self.bluetooth_enabled = bt_on;
                                    let eng = Arc::clone(&self.engine);
                                    self.rt.spawn(async move {
                                        let _ = eng.set_bluetooth_enabled(bt_on).await;
                                    });
                                }
                            } else {
                                ui.add_enabled_ui(false, |ui| {
                                    let mut off = false;
                                    let _ = emerald_switch(ui, &mut off, pal);
                                });
                                ui.label(
                                    RichText::new(tr(
                                        "Bluetooth adaptörü algılanmadı",
                                        "No Bluetooth adapter detected",
                                    ))
                                        .font(FontId::new(11.5, FontFamily::Proportional))
                                        .color(pal.ink_muted),
                                );
                            }
                        });

                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            let adv_lbl = if self.home_advanced_open {
                                tr("v Gelişmiş", "v Advanced")
                            } else {
                                tr("> Gelişmiş", "> Advanced")
                            };
                            let adv_btn = egui::Button::new(
                                RichText::new(adv_lbl)
                                    .font(FontId::new(12.0, FontFamily::Name("ui_semibold".into())))
                                    .color(pal.ink_primary),
                            )
                            .fill(pal.surface_recessed)
                            .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                            .rounding(Rounding::same(8.0))
                            .min_size(Vec2::new(0.0, 30.0));
                            if ui.add(adv_btn).clicked() {
                                self.home_advanced_open = !self.home_advanced_open;
                            }
                        });
                    });
                });
            });
    }

    fn render_home_advanced_drawer(&mut self, ui: &mut egui::Ui, width: f32) {
        let pal = self.palette();
        let inner_w = (width - 32.0).max(180.0);
        Frame::none()
            .fill(pal.surface_muted)
            .stroke(Stroke::new(1.0_f32, pal.border_whisper))
            .rounding(Rounding::same(14.0))
            .inner_margin(Margin::same(16.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                if inner_w >= 760.0 {
                    let gap = 12.0;
                    let col_w = ((inner_w - gap) / 2.0).floor();
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        ui.allocate_ui_with_layout(
                            Vec2::new(col_w, 0.0),
                            egui::Layout::top_down(Align::Min),
                            |ui| {
                                self.render_adb_bridge_card(ui, col_w);
                                ui.add_space(12.0);
                                self.render_system_service_card(ui, col_w);
                                ui.add_space(12.0);
                                self.render_autostart_card(ui, col_w);
                            },
                        );
                        ui.allocate_ui_with_layout(
                            Vec2::new(col_w, 0.0),
                            egui::Layout::top_down(Align::Min),
                            |ui| {
                                self.render_suitability_card(ui, col_w);
                                ui.add_space(12.0);
                                self.render_smooth_edge_drawer_card(ui, col_w);
                            },
                        );
                    });
                } else {
                    self.render_adb_bridge_card(ui, inner_w);
                    ui.add_space(10.0);
                    self.render_suitability_card(ui, inner_w);
                    ui.add_space(10.0);
                    self.render_system_service_card(ui, inner_w);
                    ui.add_space(10.0);
                    self.render_autostart_card(ui, inner_w);
                    ui.add_space(10.0);
                    self.render_smooth_edge_drawer_card(ui, inner_w);
                }
            });
    }

    fn render_autostart_card(&mut self, ui: &mut egui::Ui, width: f32) {
        let pal = self.palette();
        let inner_w = (width - 32.0).max(120.0);
        Frame::none()
            .fill(pal.surface_elevated)
            .stroke(Stroke::new(1.0_f32, pal.border_whisper))
            .rounding(Rounding::same(14.0))
            .inner_margin(Margin::same(16.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.vertical(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                        ui.label(
                            RichText::new(tr("Windows ile Başlat", "Start with Windows"))
                                .font(FontId::new(13.5, FontFamily::Name("display_bold".into())))
                                .color(pal.ink_primary),
                        );
                        if self.windows_autostart_enabled {
                            status_pill(ui, tr("Açık", "Enabled"), pal.emerald, pal.emerald_wash);
                        } else {
                            status_pill(
                                ui,
                                tr("Kapalı", "Disabled"),
                                pal.ink_muted,
                                pal.surface_recessed,
                            );
                        }
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            let mut enabled = self.windows_autostart_enabled;
                            if emerald_switch(ui, &mut enabled, pal) {
                                match crate::autostart::set_windows_autostart_enabled(enabled) {
                                    Ok(()) => {
                                        self.windows_autostart_enabled = enabled;
                                        self.toast = Some((
                                            true,
                                            if enabled {
                                                tr(
                                                    "Windows başlangıcında sistem tepsisinde açılacak",
                                                    "Will start minimized to tray at Windows login",
                                                )
                                            } else {
                                                tr(
                                                    "Windows başlangıcından kaldırıldı",
                                                    "Removed from Windows startup",
                                                )
                                            }
                                            .to_string(),
                                            Instant::now(),
                                        ));
                                    }
                                    Err(err) => {
                                        self.toast = Some((false, err, Instant::now()));
                                    }
                                }
                            }
                        });
                    });
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(tr(
                            "Bilgisayar açıldığında pencere göstermeden sağ alt sistem tepsisinde düşük RAM ile başlar",
                            "Starts silently in the system tray with low memory footprint when Windows starts",
                        ))
                        .font(FontId::new(12.0, FontFamily::Proportional))
                        .color(pal.ink_body),
                    );
                });
            });
    }

    fn render_adb_bridge_card(&mut self, ui: &mut egui::Ui, width: f32) {
        let pal = self.palette();
        let inner_w = (width - 32.0).max(120.0);
        Frame::none()
            .fill(pal.surface_elevated)
            .stroke(Stroke::new(1.0_f32, pal.border_whisper))
            .rounding(Rounding::same(14.0))
            .inner_margin(Margin::same(16.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.vertical(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                        ui.label(
                            RichText::new(tr("Otomatik USB Köprüsü", "Automatic USB Bridge"))
                                .font(FontId::new(13.5, FontFamily::Name("display_bold".into())))
                                .color(pal.ink_primary),
                        );
                        if self.adb_bridge_active {
                            status_pill(ui, tr("Aktif", "Active"), pal.emerald, pal.emerald_wash);
                        } else {
                            status_pill(
                                ui,
                                tr("Beklemede", "Standby"),
                                pal.ink_muted,
                                pal.surface_recessed,
                            );
                        }
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            let mut enabled = self.adb_usb_bridge_enabled;
                            if emerald_switch(ui, &mut enabled, pal) {
                                self.adb_usb_bridge_enabled = enabled;
                                let eng = Arc::clone(&self.engine);
                                self.rt.spawn(async move {
                                    let _ = eng.set_adb_usb_bridge_enabled(enabled).await;
                                });
                            }
                        });
                    });
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(tr(
                            "USB Hata Ayıklama açık cihazlarda kablo takılınca sıfır tıkla otomatik bağlanır",
                            "Automatically connects with zero clicks when USB Debugging is enabled",
                        ))
                        .font(FontId::new(12.0, FontFamily::Proportional))
                        .color(pal.ink_body),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(if is_en() {
                            format!("Local USB bridge · Port {}", self.ws_port)
                        } else {
                            format!("Yerel USB köprüsü · Port {}", self.ws_port)
                        })
                            .font(FontId::new(11.0, FontFamily::Monospace))
                            .color(pal.ink_muted),
                    );
                });
            });
    }

    fn render_smooth_edge_drawer_card(&mut self, ui: &mut egui::Ui, width: f32) {
        let pal = self.palette();
        let inner_w = (width - 32.0).max(120.0);
        Frame::none()
            .fill(pal.surface_elevated)
            .stroke(Stroke::new(1.0_f32, pal.border_whisper))
            .rounding(Rounding::same(14.0))
            .inner_margin(Margin::same(16.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.vertical(|ui| {
                    let mut smooth_edge_cb = self.smooth_edge_cross;
                    if ui
                        .checkbox(
                            &mut smooth_edge_cb,
                            RichText::new(tr(
                                "Ekran Sınırı Takılmasını Kaldır (Akıcı Pencere Taşıma)",
                                "Remove Screen Edge Snapping (Smooth Window Dragging)",
                            ))
                                .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                                .color(pal.ink_primary),
                        )
                        .changed()
                        && set_smooth_edge_auto_enabled(smooth_edge_cb)
                    {
                        self.smooth_edge_cross = smooth_edge_cb;
                    }
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(tr(
                            "2. Ekran açıkken Windows kenar yapışmasını otomatik kaldırır",
                            "Automatically disables Windows edge snapping while 2nd Display is active",
                        ))
                        .font(FontId::new(12.0, FontFamily::Proportional))
                        .color(pal.ink_muted),
                    );
                    ui.add_space(8.0);
                    let link_btn = egui::Button::new(
                        RichText::new(tr(
                            "Sanal Ekran Sürücüsü -> Medya & Ekran",
                            "Virtual Display Driver -> Media & Screen",
                        ))
                            .font(FontId::new(12.0, FontFamily::Name("ui_semibold".into())))
                            .color(pal.ink_primary),
                    )
                    .fill(pal.surface_recessed)
                    .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                    .rounding(Rounding::same(8.0))
                    .min_size(Vec2::new(0.0, 30.0));
                    if ui.add(link_btn).clicked() {
                        self.page = ActivePage::Media;
                        self.media_mode = MediaMode::SecondDisplay;
                        self.settings_tools_open = true;
                        self.refresh_display_targets();
                    }
                });
            });
    }

    fn render_suitability_card(&mut self, ui: &mut egui::Ui, width: f32) {
        let pal = self.palette();
        let card_inner = (width - 32.0).max(120.0);
        Frame::none()
            .fill(pal.surface_elevated)
            .stroke(Stroke::new(1.0_f32, pal.border_whisper))
            .rounding(Rounding::same(14.0))
            .inner_margin(Margin::same(16.0))
            .show(ui, |ui| {
                ui.set_width(card_inner);
                ui.vertical(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                        ui.label(
                            RichText::new(tr("Bağlantı Uygunluğu", "Connection Suitability"))
                                .font(FontId::new(14.0, FontFamily::Name("display_bold".into())))
                                .color(pal.ink_primary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            let (btn_bg, btn_fg, btn_label) = if self.suitability_testing {
                                (
                                    pal.amber_wash,
                                    pal.amber,
                                    tr("Test Ediliyor...", "Testing..."),
                                )
                            } else {
                                (
                                    pal.surface_recessed,
                                    pal.ink_primary,
                                    tr("Bağlantı Uygunluğunu Test Et", "Test Connection Suitability"),
                                )
                            };
                            let test_btn = egui::Button::new(
                                RichText::new(btn_label)
                                    .font(FontId::new(12.0, FontFamily::Name("ui_semibold".into())))
                                    .color(btn_fg),
                            )
                            .fill(btn_bg)
                            .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                            .rounding(Rounding::same(10.0))
                            .min_size(Vec2::new(0.0, 32.0));
                            if ui
                                .add_enabled(!self.suitability_testing, test_btn)
                                .clicked()
                            {
                                self.suitability_testing = true;
                                let eng = Arc::clone(&self.engine);
                                self.rt.spawn(async move {
                                    eng.run_connection_suitability_test().await;
                                });
                            }
                        });
                    });

                    if let Some(ref report) = self.suitability_report {
                        ui.add_space(10.0);
                        let (bg, border, fg, title, subtitle) = match report.status {
                            SuitabilityStatus::DirectReady => (
                                pal.emerald_wash,
                                pal.emerald_border,
                                pal.emerald,
                                tr("Doğrudan Bağlantıya Uygun", "Direct Connection Ready"),
                                tr(
                                    "Aracısız hızlı uzaktan erişim hazır",
                                    "Fast direct remote access is ready",
                                ),
                            ),
                            SuitabilityStatus::Restricted => (
                                pal.amber_wash,
                                pal.amber_border,
                                pal.amber,
                                tr("Kısıtlı Ağ", "Restricted Network"),
                                tr(
                                    "Karşı cihaz uygunsa çalışır",
                                    "Works if the remote device is compatible",
                                ),
                            ),
                            SuitabilityStatus::Blocked => (
                                pal.crimson_wash,
                                pal.crimson_border,
                                pal.crimson,
                                tr("Engelli / İnternet Yok", "Blocked / No Internet"),
                                tr(
                                    "Ağ erişimi veya doğrudan bağlantı desteklenmiyor",
                                    "Network access or direct connection is not supported",
                                ),
                            ),
                        };
                        Frame::none()
                            .fill(bg)
                            .stroke(Stroke::new(1.0_f32, border))
                            .rounding(Rounding::same(12.0))
                            .inner_margin(Margin::same(12.0))
                            .show(ui, |ui| {
                                ui.set_width((card_inner - 24.0).max(100.0));
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(title)
                                            .font(FontId::new(
                                                13.0,
                                                FontFamily::Name("ui_semibold".into()),
                                            ))
                                            .color(fg),
                                    );
                                    ui.add_space(2.0);
                                    ui.label(
                                        RichText::new(subtitle)
                                            .font(FontId::new(12.5, FontFamily::Proportional))
                                            .color(pal.ink_body),
                                    );
                                });
                            });
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(&report.nat_label)
                                .font(FontId::new(11.0, FontFamily::Monospace))
                                .color(pal.ink_muted),
                        );
                    }
                });
            });
    }

    fn render_notes(&mut self, ui: &mut egui::Ui) {
        let pal = self.palette();
        let total_w = ui.available_width();
        let rail_w = if total_w < 860.0 { 170.0 } else { 220.0 };
        let editor_w = if total_w < 860.0 { 290.0 } else { 380.0 };

        egui::SidePanel::left("notes_left_rail")
            .exact_width(rail_w)
            .resizable(false)
            .frame(
                Frame::none()
                    .fill(pal.canvas_bg)
                    .inner_margin(Margin::same(14.0))
                    .stroke(Stroke::new(1.0_f32, pal.border_whisper)),
            )
            .show_inside(ui, |ui| {
                ui.label(
                    RichText::new(tr("FİLTRELER", "FILTERS"))
                        .font(FontId::new(11.5, FontFamily::Name("display_bold".into())))
                        .color(pal.ink_muted),
                );
                ui.add_space(8.0);

                let all_active = self.notes_filter == NotesFilter::All;
                let all_lbl = if is_en() {
                    format!("All Notes ({})", self.notes.len())
                } else {
                    format!("Tüm Notlar ({})", self.notes.len())
                };
                let all_btn = egui::Button::new(
                    RichText::new(all_lbl)
                        .font(FontId::new(13.0, FontFamily::Name("ui_semibold".into())))
                        .color(if all_active { pal.chip_active_fg } else { pal.ink_primary }),
                )
                .fill(if all_active {
                    pal.chip_active_bg
                } else {
                    pal.surface_recessed
                })
                .rounding(Rounding::same(255.0));
                if ui.add_sized([ui.available_width(), 34.0], all_btn).clicked() {
                    self.notes_filter = NotesFilter::All;
                }

                ui.add_space(6.0);
                let pin_count = self.notes.iter().filter(|n| n.pinned).count();
                let pin_active = self.notes_filter == NotesFilter::Pinned;
                let pin_lbl = if is_en() {
                    format!("Pinned ({pin_count})")
                } else {
                    format!("Sabitlenenler ({pin_count})")
                };
                let pin_btn = egui::Button::new(
                    RichText::new(pin_lbl)
                        .font(FontId::new(13.0, FontFamily::Name("ui_semibold".into())))
                        .color(if pin_active { pal.chip_active_fg } else { pal.ink_primary }),
                )
                .fill(if pin_active {
                    pal.chip_active_bg
                } else {
                    pal.surface_recessed
                })
                .rounding(Rounding::same(255.0));
                if ui.add_sized([ui.available_width(), 34.0], pin_btn).clicked() {
                    self.notes_filter = NotesFilter::Pinned;
                }

                ui.add_space(22.0);
                ui.label(
                    RichText::new(tr("AĞDAKİ CİHAZLAR", "DEVICES ON NETWORK"))
                        .font(FontId::new(11.5, FontFamily::Name("display_bold".into())))
                        .color(pal.ink_muted),
                );
                ui.add_space(8.0);
                if self.peers.is_empty() && self.discovered.is_empty() {
                    ui.label(
                        RichText::new(tr(
                            "Ağda cihaz aranıyor...",
                            "Searching for devices on network...",
                        ))
                            .font(FontId::new(12.5, FontFamily::Proportional))
                            .color(pal.ink_muted),
                    );
                } else {
                    for p in &self.peers {
                        Frame::none()
                            .fill(pal.surface_elevated)
                            .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                            .rounding(Rounding::same(10.0))
                            .inner_margin(Margin::symmetric(10.0, 8.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    let (dr, _) =
                                        ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                                    ui.painter().circle_filled(dr.center(), 3.5, pal.emerald);
                                    ui.label(
                                        RichText::new(&p.device_name)
                                            .font(FontId::new(
                                                12.5,
                                                FontFamily::Name("ui_semibold".into()),
                                            ))
                                            .color(pal.ink_primary),
                                    );
                                });
                                let rtt = p
                                    .rtt_ms
                                    .map(|r| format!("{r} ms"))
                                    .unwrap_or_else(|| tr("Bağlı", "Connected").to_string());
                                let endpoint = format_peer_endpoint(p);
                                ui.label(
                                    RichText::new(format!("{endpoint} · {rtt}"))
                                        .font(FontId::new(11.0, FontFamily::Monospace))
                                        .color(pal.ink_muted),
                                );
                            });
                        ui.add_space(6.0);
                    }
                }

                ui.with_layout(egui::Layout::bottom_up(Align::Min), |ui| {
                    Frame::none()
                        .fill(pal.surface_recessed)
                        .rounding(Rounding::same(10.0))
                        .inner_margin(Margin::symmetric(10.0, 8.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(format!(
                                    "{} · :{}",
                                    tr("Bu Cihaz", "This Device"),
                                    self.ws_port
                                ))
                                    .font(FontId::new(11.5, FontFamily::Monospace))
                                    .color(pal.ink_body),
                            );
                        });
                });
            });

        egui::SidePanel::right("notes_editor_pane")
            .exact_width(editor_w)
            .resizable(false)
            .frame(
                Frame::none()
                    .fill(tint_for(&self.editor_color, self.theme).fill)
                    .inner_margin(Margin::same(18.0))
                    .stroke(Stroke::new(1.0_f32, pal.border_whisper)),
            )
            .show_inside(ui, |ui| {
                self.render_note_editor(ui);
            });

        egui::CentralPanel::default()
            .frame(Frame::none().fill(pal.canvas_bg).inner_margin(Margin::same(18.0)))
            .show_inside(ui, |ui| {
                let query = self.note_search.trim().to_lowercase();
                let filtered: Vec<NoteCard> = self
                    .notes
                    .iter()
                    .filter(|n| {
                        if self.notes_filter == NotesFilter::Pinned && !n.pinned {
                            return false;
                        }
                        if query.is_empty() {
                            return true;
                        }
                        n.title.to_lowercase().contains(&query)
                            || n.body.to_lowercase().contains(&query)
                    })
                    .cloned()
                    .collect();

                if filtered.is_empty() {
                    ui.centered_and_justified(|ui| {
                        ui.vertical_centered(|ui| {
                            let (ill_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(72.0), Sense::hover());
                            paint_empty_notebook_illustration(ui.painter(), ill_rect, pal);
                            ui.add_space(12.0);
                            ui.label(
                                RichText::new(tr("Henüz not yok", "No notes yet"))
                                    .font(FontId::new(18.0, FontFamily::Name("display_bold".into())))
                                    .color(pal.ink_primary),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(tr(
                                    "İlk notunuzu oluşturun, bağlı cihazlarınıza anında yansısın.",
                                    "Create your first note and it will sync instantly to your connected devices.",
                                ))
                                .font(FontId::new(13.5, FontFamily::Proportional))
                                .color(pal.ink_muted),
                            );
                            ui.add_space(14.0);
                            let btn = egui::Button::new(
                                RichText::new(tr("+ Yeni Not", "+ New Note"))
                                    .font(FontId::new(13.0, FontFamily::Name("ui_semibold".into())))
                                    .color(pal.on_accent),
                            )
                            .fill(pal.terracotta)
                            .rounding(Rounding::same(10.0))
                            .min_size(Vec2::new(0.0, 38.0));
                            if ui.add(btn).clicked() {
                                self.create_new_note();
                            }
                        });
                    });
                    return;
                }

                egui::ScrollArea::vertical().show(ui, |ui| {
                    let pinned: Vec<NoteCard> =
                        filtered.iter().filter(|n| n.pinned).cloned().collect();
                    let others: Vec<NoteCard> =
                        filtered.iter().filter(|n| !n.pinned).cloned().collect();

                    if !pinned.is_empty() {
                        ui.label(
                            RichText::new(tr("SABİTLENENLER", "PINNED"))
                                .font(FontId::new(11.5, FontFamily::Name("display_bold".into())))
                                .color(pal.ink_muted),
                        );
                        ui.add_space(8.0);
                        self.render_note_cards_grid(ui, &pinned);
                        ui.add_space(18.0);
                    }

                    if !others.is_empty() {
                        if !pinned.is_empty() {
                            ui.label(
                                RichText::new(tr("DİĞER NOTLAR", "OTHER NOTES"))
                                    .font(FontId::new(11.5, FontFamily::Name("display_bold".into())))
                                    .color(pal.ink_muted),
                            );
                            ui.add_space(8.0);
                        }
                        self.render_note_cards_grid(ui, &others);
                    }
                });
            });
    }

    fn render_note_cards_grid(&mut self, ui: &mut egui::Ui, cards: &[NoteCard]) {
        let pal = self.palette();
        let avail = ui.available_width();
        let gap = 14.0;
        let cols = ((avail + gap) / 234.0).floor().max(1.0) as usize;
        let card_w = (avail - gap * ((cols - 1) as f32)) / (cols as f32);

        for chunk in cards.chunks(cols) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for card in chunk {
                    let selected = self.selected_note_id.as_deref() == Some(&card.id);
                    let tint = tint_for(&card.color, self.theme);
                    let border_stroke = if selected {
                        Stroke::new(1.5_f32, pal.terracotta)
                    } else {
                        Stroke::new(1.0_f32, tint.border)
                    };
                    let resp = Frame::none()
                        .fill(tint.fill)
                        .stroke(border_stroke)
                        .rounding(Rounding::same(16.0))
                        .inner_margin(Margin::same(16.0))
                        .show(ui, |ui| {
                            ui.set_width((card_w - 32.0).max(120.0));
                            ui.set_min_height(110.0);

                            ui.horizontal(|ui| {
                                let title_str = if card.title.trim().is_empty() {
                                    tr("Başlıksız Not", "Untitled Note")
                                } else {
                                    card.title.as_str()
                                };
                                ui.label(
                                    RichText::new(truncate_chars(title_str, 40))
                                        .font(FontId::new(
                                            15.5,
                                            FontFamily::Name("display_bold".into()),
                                        ))
                                        .color(pal.ink_primary),
                                );
                                if card.pinned {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(tr("Sabit", "Pinned"))
                                                    .font(FontId::new(10.5, FontFamily::Monospace))
                                                    .color(pal.terracotta),
                                            );
                                        },
                                    );
                                }
                            });
                            ui.add_space(6.0);
                            let body_preview = if card.body.trim().is_empty() {
                                tr("İçerik eklemek için yazın...", "Type to add content...")
                            } else {
                                card.body.as_str()
                            };
                            ui.label(
                                RichText::new(truncate_chars(body_preview, 120))
                                    .font(FontId::new(13.5, FontFamily::Proportional))
                                    .color(if card.body.trim().is_empty() {
                                        pal.ink_muted
                                    } else {
                                        pal.ink_body
                                    }),
                            );
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format_hhmm(card.updated_at))
                                        .font(FontId::new(11.5, FontFamily::Monospace))
                                        .color(pal.ink_muted),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(Align::Center),
                                    |ui| {
                                        let src = if card.updated_by == self.device_id {
                                            tr("Bu Cihaz", "This Device").to_string()
                                        } else {
                                            self.peers
                                                .iter()
                                                .find(|p| p.device_id == card.updated_by)
                                                .map(|p| p.device_name.clone())
                                                .unwrap_or_else(|| tr("Ağ", "Network").to_string())
                                        };
                                        ui.label(
                                            RichText::new(src)
                                                .font(FontId::new(11.0, FontFamily::Monospace))
                                                .color(pal.ink_muted),
                                        );
                                    },
                                );
                            });
                        })
                        .response
                        .interact(Sense::click());

                    if resp.clicked() {
                        self.flush_editor_if_dirty(true);
                        self.load_note_into_editor(card.clone());
                    }
                }
            });
            ui.add_space(gap);
        }
    }

    fn render_note_editor(&mut self, ui: &mut egui::Ui) {
        let pal = self.palette();
        let Some(note_id) = self.selected_note_id.clone() else {
            ui.centered_and_justified(|ui| {
                ui.label(
                    RichText::new(tr(
                        "Düzenlemek için bir not seçin veya + Yeni Not oluşturun.",
                        "Select a note to edit or create a + New Note.",
                    ))
                        .font(FontId::new(14.0, FontFamily::Proportional))
                        .color(pal.ink_muted),
                );
            });
            return;
        };

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for tint in note_tints(self.theme) {
                let is_curr = self.editor_color == tint.key;
                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                ui.painter().circle_filled(rect.center(), 8.5, tint.swatch);
                ui.painter().circle_stroke(
                    rect.center(),
                    8.5,
                    Stroke::new(
                        if is_curr { 2.0 } else { 1.0_f32 },
                        if is_curr {
                            pal.terracotta
                        } else {
                            pal.border_focused
                        },
                    ),
                );
                if resp.on_hover_text(tint.label()).clicked() {
                    self.editor_color = tint.key.to_string();
                    self.editor_dirty_at = Some(Instant::now());
                    self.flush_editor_if_dirty(true);
                }
            }

            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                let del_btn = egui::Button::new(
                    RichText::new(tr("Sil", "Delete"))
                        .font(FontId::new(12.0, FontFamily::Name("ui_semibold".into())))
                        .color(pal.crimson),
                )
                .fill(pal.crimson_wash)
                .stroke(Stroke::NONE)
                .rounding(Rounding::same(8.0));
                if ui.add(del_btn).clicked() {
                    let eng = Arc::clone(&self.engine);
                    let del_id = note_id.clone();
                    self.selected_note_id = None;
                    self.editor_dirty_at = None;
                    self.rt.spawn(async move {
                        let _ = eng.local_delete(&del_id).await;
                    });
                }

                let pin_btn = egui::Button::new(
                    RichText::new(if self.editor_pinned {
                        tr("Sabitlendi", "Pinned")
                    } else {
                        tr("Sabitle", "Pin")
                    })
                    .font(FontId::new(12.0, FontFamily::Name("ui_semibold".into())))
                    .color(if self.editor_pinned {
                        pal.terracotta
                    } else {
                        pal.ink_primary
                    }),
                )
                .fill(if self.editor_pinned {
                    pal.terracotta_wash
                } else {
                    pal.surface_recessed
                })
                .rounding(Rounding::same(8.0));
                if ui.add(pin_btn).clicked() {
                    self.editor_pinned = !self.editor_pinned;
                    self.editor_dirty_at = Some(Instant::now());
                    self.flush_editor_if_dirty(true);
                }
            });
        });

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if self.peers.is_empty() {
                status_pill(
                    ui,
                    tr("Yerel Kayıt", "Local Only"),
                    pal.ink_muted,
                    pal.surface_recessed,
                );
            } else {
                status_pill(
                    ui,
                    tr("Anlık Eşitlendi", "Live Synced"),
                    pal.emerald,
                    pal.emerald_wash,
                );
            }
        });
        ui.add_space(12.0);
        ui.separator();
        ui.add_space(12.0);

        let title_resp = ui.add(
            egui::TextEdit::singleline(&mut self.editor_title)
                .hint_text(tr("Not başlığı...", "Note title..."))
                .frame(false)
                .desired_width(f32::INFINITY)
                .font(FontId::new(23.0, FontFamily::Name("display_bold".into())))
                .text_color(pal.ink_primary),
        );
        if title_resp.changed() {
            self.editor_dirty_at = Some(Instant::now());
        }

        ui.add_space(10.0);

        egui::ScrollArea::vertical().show(ui, |ui| {
            let body_resp = ui.add_sized(
                ui.available_size(),
                egui::TextEdit::multiline(&mut self.editor_body)
                    .hint_text(tr("Notunuzu buraya yazın...", "Write your note here..."))
                    .frame(false)
                    .font(FontId::new(15.0, FontFamily::Proportional))
                    .text_color(pal.ink_body),
            );
            if body_resp.changed() {
                self.editor_dirty_at = Some(Instant::now());
            }
        });
    }

    fn render_files(&mut self, ui: &mut egui::Ui) {
        let pal = self.palette();
        let is_hovering_file = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
        let bt_only = self.is_bt_only();
        if !bt_only {
            self.bt_large_file_warned = false;
        }
        let has_large_active_transfer = self.transfers.iter().any(|t| {
            (t.record.status == "transferring"
                || t.record.status == "pending_approval"
                || t.record.status == "verifying")
                && t.record.file_size > BT_LARGE_FILE_WARN_BYTES
        });
        let show_bt_large_warn =
            bt_only && (self.bt_large_file_warned || has_large_active_transfer);

        egui::ScrollArea::vertical().show(ui, |ui| {
            Frame::none().inner_margin(Margin::same(24.0)).show(ui, |ui| {
                let avail_w = ui.available_width().clamp(260.0, 1260.0);
                ui.set_width(avail_w);

                if show_bt_large_warn {
                    Frame::none()
                        .fill(pal.slate_wash)
                        .stroke(Stroke::new(1.0_f32, pal.slate_border))
                        .rounding(Rounding::same(12.0))
                        .inner_margin(Margin::symmetric(14.0, 10.0))
                        .show(ui, |ui| {
                            ui.set_width((avail_w - 28.0).max(160.0));
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                let (dot_r, _) =
                                    ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                                ui.painter().circle_filled(dot_r.center(), 3.5, pal.slate_ink);
                                ui.label(
                                    RichText::new(tr(
                                        "Bluetooth üzerinden büyük dosya aktarımı yavaş olabilir (~200 KB/sn). Ev Wi-Fi veya USB önerilir.",
                                        "Large file transfers over Bluetooth can be slow (~200 KB/s). Home Wi-Fi or USB is recommended.",
                                    ))
                                    .font(FontId::new(12.5, FontFamily::Proportional))
                                    .color(pal.slate_ink),
                                );
                            });
                        });
                    ui.add_space(12.0);
                }

                let (dz_bg, dz_border) = if is_hovering_file {
                    (pal.terracotta_wash, Stroke::new(2.0_f32, pal.terracotta))
                } else {
                    (pal.surface_elevated, Stroke::new(1.5_f32, pal.border_focused))
                };
                Frame::none()
                    .fill(dz_bg)
                    .stroke(dz_border)
                    .rounding(Rounding::same(16.0))
                    .inner_margin(Margin::same(24.0))
                    .show(ui, |ui| {
                        ui.set_width((avail_w - 48.0).max(160.0));
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new(tr(
                                    "Bağlı cihazlarınıza anında dosya gönderin",
                                    "Send files instantly to your connected devices",
                                ))
                                    .font(FontId::new(20.0, FontFamily::Name("display_bold".into())))
                                    .color(pal.ink_primary),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(tr(
                                    "Dosyaları buraya bırakın veya seçin — uçtan uca şifreli doğrudan dosya aktarımı, SHA-256 doğrulama",
                                    "Drop files here or select them — end-to-end encrypted direct transfer with SHA-256 verification",
                                ))
                                .font(FontId::new(13.5, FontFamily::Proportional))
                                .color(pal.ink_body),
                            );
                            ui.add_space(14.0);

                            let connected = !self.peers.is_empty();
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                                if self.peers.len() > 1 {
                                    let current_name = self
                                        .selected_file_peer_id
                                        .as_deref()
                                        .and_then(|id| {
                                            self.peers.iter().find(|p| p.device_id == id)
                                        })
                                        .or_else(|| self.peers.first())
                                        .map(|p| p.device_name.clone())
                                        .unwrap_or_else(|| {
                                            tr("Hedef Cihaz", "Target Device").to_string()
                                        });
                                    egui::ComboBox::from_id_salt("file_target_peer")
                                        .selected_text(current_name)
                                        .show_ui(ui, |ui| {
                                            for p in &self.peers {
                                                ui.selectable_value(
                                                    &mut self.selected_file_peer_id,
                                                    Some(p.device_id.clone()),
                                                    format!("{} ({})", p.device_name, format_peer_endpoint(p)),
                                                );
                                            }
                                        });
                                }

                                let pick_btn = egui::Button::new(
                                    RichText::new(tr("Dosya Seç ve Gönder", "Select & Send Files"))
                                        .font(FontId::new(
                                            13.5,
                                            FontFamily::Name("ui_semibold".into()),
                                        ))
                                        .color(pal.on_accent),
                                )
                                .fill(if connected {
                                    pal.terracotta
                                } else {
                                    pal.ink_muted
                                })
                                .stroke(Stroke::NONE)
                                .rounding(Rounding::same(10.0))
                                .min_size(Vec2::new(0.0, 40.0));

                                if ui.add_enabled(connected, pick_btn).clicked() {
                                    let tx = self.picked_files_tx.clone();
                                    let ctx = ui.ctx().clone();
                                    std::thread::spawn(move || {
                                        if let Some(files) = rfd::FileDialog::new().pick_files() {
                                            let _ = tx.send(files);
                                            ctx.request_repaint();
                                        }
                                    });
                                }

                                let open_dir_btn = egui::Button::new(
                                    RichText::new(tr("Klasörü Aç", "Open Folder"))
                                        .font(FontId::new(
                                            13.0,
                                            FontFamily::Name("ui_semibold".into()),
                                        ))
                                        .color(pal.ink_primary),
                                )
                                .fill(pal.surface_recessed)
                                .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                                .rounding(Rounding::same(10.0))
                                .min_size(Vec2::new(0.0, 40.0));
                                if ui.add(open_dir_btn).clicked() {
                                    open_folder_select_file(None, &self.downloads_dir);
                                }

                                let change_dir_btn = egui::Button::new(
                                    RichText::new(tr("Klasör Değiştir", "Change Folder"))
                                        .font(FontId::new(
                                            13.0,
                                            FontFamily::Name("ui_semibold".into()),
                                        ))
                                        .color(pal.ink_primary),
                                )
                                .fill(pal.surface_recessed)
                                .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                                .rounding(Rounding::same(10.0))
                                .min_size(Vec2::new(0.0, 40.0));
                                if ui.add(change_dir_btn).clicked() {
                                    let tx = self.picked_folder_tx.clone();
                                    let ctx = ui.ctx().clone();
                                    let cur = PathBuf::from(&self.downloads_dir);
                                    std::thread::spawn(move || {
                                        let mut dlg = rfd::FileDialog::new();
                                        if cur.exists() {
                                            dlg = dlg.set_directory(&cur);
                                        }
                                        if let Some(folder) = dlg.pick_folder() {
                                            let _ = tx.send(folder);
                                            ctx.request_repaint();
                                        }
                                    });
                                }

                                let reset_dir_btn = egui::Button::new(
                                    RichText::new(tr("Varsayılan", "Default"))
                                        .font(FontId::new(
                                            12.5,
                                            FontFamily::Name("ui_semibold".into()),
                                        ))
                                        .color(pal.ink_body),
                                )
                                .fill(pal.surface_elevated)
                                .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                                .rounding(Rounding::same(10.0))
                                .min_size(Vec2::new(0.0, 40.0));
                                if ui.add(reset_dir_btn).clicked() {
                                    let eng = Arc::clone(&self.engine);
                                    self.rt.spawn(async move {
                                        match eng.set_custom_downloads_dir(None).await {
                                            Ok(p) => eng.notify_connect_status(
                                                true,
                                                if is_en() {
                                                    format!("Default folder restored: {p}")
                                                } else {
                                                    format!("Varsayılan klasör geri yüklendi: {p}")
                                                },
                                            ),
                                            Err(e) => eng.notify_connect_status(false, e),
                                        }
                                    });
                                }
                            });
                            if !connected {
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new(tr(
                                        "Önce bir telefon bağlayın (USB, Wi-Fi, Uzaktan veya Bluetooth)",
                                        "Connect a phone first (USB, Wi-Fi, Remote P2P, or Bluetooth)",
                                    ))
                                        .font(FontId::new(12.0, FontFamily::Proportional))
                                        .color(pal.amber),
                                );
                            }

                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(if is_en() {
                                    format!("Save folder: {}", self.downloads_dir)
                                } else {
                                    format!("Kayıt klasörü: {}", self.downloads_dir)
                                })
                                    .font(FontId::new(11.5, FontFamily::Monospace))
                                    .color(pal.ink_muted),
                            );
                        });
                    });

                ui.add_space(20.0);

                let active: Vec<TransferView> = self
                    .transfers
                    .iter()
                    .filter(|t| {
                        t.record.status == "pending_approval"
                            || t.record.status == "transferring"
                            || t.record.status == "verifying"
                    })
                    .cloned()
                    .collect();
                let completed: Vec<TransferView> = self
                    .transfers
                    .iter()
                    .filter(|t| {
                        t.record.status != "pending_approval"
                            && t.record.status != "transferring"
                            && t.record.status != "verifying"
                    })
                    .cloned()
                    .collect();

                if avail_w >= 780.0 {
                    let gap = 20.0;
                    let left_w = ((avail_w - gap) * 0.54).floor();
                    let right_w = avail_w - gap - left_w;

                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        ui.allocate_ui_with_layout(
                            Vec2::new(left_w, 0.0),
                            egui::Layout::top_down(Align::Min),
                            |ui| {
                                self.render_active_transfers_col(ui, left_w, &active);
                            },
                        );
                        ui.allocate_ui_with_layout(
                            Vec2::new(right_w, 0.0),
                            egui::Layout::top_down(Align::Min),
                            |ui| {
                                self.render_completed_transfers_col(ui, right_w, &completed);
                            },
                        );
                    });
                } else {
                    self.render_active_transfers_col(ui, avail_w, &active);
                    ui.add_space(18.0);
                    self.render_completed_transfers_col(ui, avail_w, &completed);
                }
            });
        });
    }

    fn render_active_transfers_col(
        &self,
        ui: &mut egui::Ui,
        col_w: f32,
        active: &[TransferView],
    ) {
        let pal = self.palette();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(tr("Aktif Transferler", "Active Transfers"))
                    .font(FontId::new(16.0, FontFamily::Name("display_bold".into())))
                    .color(pal.ink_primary),
            );
            let active_lbl = if is_en() {
                format!("{} Active", active.len())
            } else {
                format!("{} İşlem", active.len())
            };
            status_pill(ui, &active_lbl, pal.ink_body, pal.surface_recessed);
        });
        ui.add_space(10.0);

        if active.is_empty() {
            Frame::none()
                .fill(pal.surface_elevated)
                .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                .rounding(Rounding::same(16.0))
                .inner_margin(Margin::same(20.0))
                .show(ui, |ui| {
                    ui.set_width((col_w - 40.0).max(160.0));
                    ui.label(
                        RichText::new(tr(
                            "Aktif dosya aktarımı yok.",
                            "No active file transfers.",
                        ))
                            .font(FontId::new(13.5, FontFamily::Proportional))
                            .color(pal.ink_muted),
                    );
                });
        } else {
            for tv in active {
                self.render_active_transfer_card(ui, col_w, tv);
                ui.add_space(10.0);
            }
        }
    }

    fn render_completed_transfers_col(
        &self,
        ui: &mut egui::Ui,
        col_w: f32,
        completed: &[TransferView],
    ) {
        let pal = self.palette();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(tr("Tamamlananlar", "Completed"))
                    .font(FontId::new(16.0, FontFamily::Name("display_bold".into())))
                    .color(pal.ink_primary),
            );
            let done_lbl = if is_en() {
                format!("{} Files", completed.len())
            } else {
                format!("{} Dosya", completed.len())
            };
            status_pill(ui, &done_lbl, pal.ink_body, pal.surface_recessed);
            if !completed.is_empty() {
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    let clr_btn = egui::Button::new(
                        RichText::new(tr("Tümünü Temizle", "Clear All"))
                            .font(FontId::new(12.0, FontFamily::Proportional))
                            .color(pal.ink_muted),
                    )
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE);
                    if ui.add(clr_btn).clicked() {
                        let eng = Arc::clone(&self.engine);
                        self.rt.spawn(async move {
                            eng.clear_completed_transfers().await;
                        });
                    }
                });
            }
        });
        ui.add_space(10.0);

        if completed.is_empty() {
            Frame::none()
                .fill(pal.surface_elevated)
                .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                .rounding(Rounding::same(16.0))
                .inner_margin(Margin::same(20.0))
                .show(ui, |ui| {
                    ui.set_width((col_w - 40.0).max(160.0));
                    ui.label(
                        RichText::new(tr(
                            "Henüz tamamlanan aktarım yok.",
                            "No completed transfers yet.",
                        ))
                            .font(FontId::new(13.5, FontFamily::Proportional))
                            .color(pal.ink_muted),
                    );
                });
        } else {
            for tv in completed {
                self.render_completed_transfer_card(ui, col_w, tv);
                ui.add_space(10.0);
            }
        }
    }

    fn render_active_transfer_card(&self, ui: &mut egui::Ui, col_w: f32, tv: &TransferView) {
        let pal = self.palette();
        let rec = &tv.record;
        let inner_w = (col_w - 32.0).max(160.0);
        Frame::none()
            .fill(pal.surface_elevated)
            .stroke(Stroke::new(1.0_f32, pal.border_whisper))
            .rounding(Rounding::same(16.0))
            .inner_margin(Margin::same(16.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);

                let this_dev = tr("Bu Cihaz", "This Device");
                let dir_label = if rec.direction == "send" {
                    format!("{this_dev} -> {}", rec.peer_device_name)
                } else {
                    format!("{} -> {this_dev}", rec.peer_device_name)
                };

                let pct = if rec.file_size == 0 {
                    if rec.status == "verifying" {
                        100.0
                    } else {
                        0.0
                    }
                } else {
                    ((tv.bytes_transferred as f64 / rec.file_size as f64) * 100.0).clamp(0.0, 100.0)
                };
                let speed_mb = tv.speed_bps / (1024.0 * 1024.0);

                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(&rec.file_name)
                                .font(FontId::new(15.0, FontFamily::Name("display_bold".into())))
                                .color(pal.ink_primary),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{} · {}",
                                format_bytes(rec.file_size),
                                dir_label
                            ))
                            .font(FontId::new(12.0, FontFamily::Monospace))
                            .color(pal.ink_muted),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if rec.status == "pending_approval" {
                            status_pill(
                                ui,
                                tr("Onay Bekliyor", "Pending Approval"),
                                pal.amber,
                                pal.amber_wash,
                            );
                        } else if rec.status == "verifying" {
                            status_pill(
                                ui,
                                tr("Doğrulanıyor", "Verifying"),
                                pal.emerald,
                                pal.emerald_wash,
                            );
                        } else {
                            let spd_txt = if is_en() {
                                format!("{speed_mb:.1} MB/s · {pct:.0}%")
                            } else {
                                format!("{speed_mb:.1} MB/sn · %{pct:.0}")
                            };
                            ui.label(
                                RichText::new(spd_txt)
                                    .font(FontId::new(12.5, FontFamily::Monospace))
                                    .color(pal.terracotta),
                            );
                        }
                    });
                });

                ui.add_space(10.0);
                let (bar_rect, _) =
                    ui.allocate_exact_size(Vec2::new(inner_w, 6.0), Sense::hover());
                ui.painter()
                    .rect_filled(bar_rect, Rounding::same(3.0), pal.surface_recessed);
                let fill_w = bar_rect.width() * ((pct as f32) / 100.0);
                if fill_w > 0.0 {
                    let fill_rect =
                        Rect::from_min_size(bar_rect.min, Vec2::new(fill_w, bar_rect.height()));
                    ui.painter()
                        .rect_filled(fill_rect, Rounding::same(3.0), pal.terracotta);
                }

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} / {}",
                            format_bytes(tv.bytes_transferred),
                            format_bytes(rec.file_size)
                        ))
                        .font(FontId::new(11.5, FontFamily::Monospace))
                        .color(pal.ink_muted),
                    );
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if rec.direction == "receive" && rec.status == "pending_approval" {
                            let accept_btn = egui::Button::new(
                                RichText::new(tr("Kabul Et", "Accept"))
                                    .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                                    .color(pal.on_accent),
                            )
                            .fill(pal.emerald)
                            .rounding(Rounding::same(8.0));
                            if ui.add(accept_btn).clicked() {
                                let eng = Arc::clone(&self.engine);
                                let tid = rec.transfer_id.clone();
                                self.rt.spawn(async move {
                                    let _ = eng.accept_incoming_file(&tid).await;
                                });
                            }

                            let reject_btn = egui::Button::new(
                                RichText::new(tr("Reddet", "Reject"))
                                    .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                                    .color(pal.crimson),
                            )
                            .fill(pal.crimson_wash)
                            .rounding(Rounding::same(8.0));
                            if ui.add(reject_btn).clicked() {
                                let eng = Arc::clone(&self.engine);
                                let tid = rec.transfer_id.clone();
                                let reason = tr("Kullanıcı reddetti", "Rejected by user");
                                self.rt.spawn(async move {
                                    eng.reject_incoming_file(&tid, reason).await;
                                });
                            }
                        } else {
                            let cancel_btn = egui::Button::new(
                                RichText::new(tr("İptal Et", "Cancel"))
                                    .font(FontId::new(12.0, FontFamily::Name("ui_semibold".into())))
                                    .color(pal.crimson),
                            )
                            .fill(pal.crimson_wash)
                            .rounding(Rounding::same(8.0));
                            if ui.add(cancel_btn).clicked() {
                                let eng = Arc::clone(&self.engine);
                                let tid = rec.transfer_id.clone();
                                self.rt.spawn(async move {
                                    eng.cancel_transfer(&tid).await;
                                });
                            }
                        }
                    });
                });
            });
    }

    fn render_completed_transfer_card(&self, ui: &mut egui::Ui, col_w: f32, tv: &TransferView) {
        let pal = self.palette();
        let rec = &tv.record;
        let inner_w = (col_w - 28.0).max(160.0);
        Frame::none()
            .fill(pal.surface_elevated)
            .stroke(Stroke::new(1.0_f32, pal.border_whisper))
            .rounding(Rounding::same(14.0))
            .inner_margin(Margin::same(14.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(&rec.file_name)
                                .font(FontId::new(14.0, FontFamily::Name("display_bold".into())))
                                .color(pal.ink_primary),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{} · {}",
                                format_bytes(rec.file_size),
                                format_hhmm(rec.updated_at)
                            ))
                            .font(FontId::new(11.5, FontFamily::Monospace))
                            .color(pal.ink_muted),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        match rec.status.as_str() {
                            "verified" => status_pill(
                                ui,
                                tr("Doğrulandı", "Verified"),
                                pal.emerald,
                                pal.emerald_wash,
                            ),
                            "rejected" => status_pill(
                                ui,
                                tr("Reddedildi", "Rejected"),
                                pal.crimson,
                                pal.crimson_wash,
                            ),
                            "cancelled" => status_pill(
                                ui,
                                tr("İptal", "Cancelled"),
                                pal.ink_muted,
                                pal.surface_recessed,
                            ),
                            "checksum_mismatch" => status_pill(
                                ui,
                                tr("SHA-256 Hata", "SHA-256 Mismatch"),
                                pal.crimson,
                                pal.crimson_wash,
                            ),
                            _ => status_pill(
                                ui,
                                tr("Hata", "Error"),
                                pal.crimson,
                                pal.crimson_wash,
                            ),
                        }
                    });
                });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let this_dev = tr("Bu Cihaz", "This Device");
                    let dir = if rec.direction == "send" {
                        format!("{this_dev} -> {}", rec.peer_device_name)
                    } else {
                        format!("{} -> {this_dev}", rec.peer_device_name)
                    };
                    ui.label(
                        RichText::new(dir)
                            .font(FontId::new(12.0, FontFamily::Proportional))
                            .color(pal.ink_body),
                    );
                    if rec.status == "verified" {
                        let saved_exists = rec
                            .saved_path
                            .as_deref()
                            .is_some_and(|p| Path::new(p).exists());
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            let folder_btn = egui::Button::new(
                                RichText::new(tr("Klasörü Aç", "Open Folder"))
                                    .font(FontId::new(12.0, FontFamily::Name("ui_semibold".into())))
                                    .color(pal.ink_primary),
                            )
                            .fill(pal.surface_recessed)
                            .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                            .rounding(Rounding::same(8.0));
                            if ui.add(folder_btn).clicked() {
                                open_folder_select_file(
                                    rec.saved_path.as_deref(),
                                    &self.downloads_dir,
                                );
                            }

                            if saved_exists {
                                let open_file_btn = egui::Button::new(
                                    RichText::new(tr("Dosyayı Aç", "Open File"))
                                        .font(FontId::new(
                                            12.0,
                                            FontFamily::Name("ui_semibold".into()),
                                        ))
                                        .color(pal.terracotta),
                                )
                                .fill(pal.terracotta_wash)
                                .rounding(Rounding::same(8.0));
                                if ui.add(open_file_btn).clicked() {
                                    if let Some(ref sp) = rec.saved_path {
                                        open_file_no_window(sp);
                                    }
                                }
                            }
                        });
                    }
                });
            });
    }

    fn render_clipboard(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        egui::ScrollArea::vertical().show(ui, |ui| {
            Frame::none().inner_margin(Margin::same(24.0)).show(ui, |ui| {
                let avail_w = ui.available_width().clamp(260.0, 1260.0);
                ui.set_width(avail_w);

                if avail_w >= 780.0 {
                    let gap = 22.0;
                    let left_w = ((avail_w - gap) * 0.40).floor();
                    let right_w = avail_w - gap - left_w;

                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        ui.allocate_ui_with_layout(
                            Vec2::new(left_w, 0.0),
                            egui::Layout::top_down(Align::Min),
                            |ui| {
                                self.render_clipboard_composer_col(ui, left_w);
                            },
                        );
                        ui.allocate_ui_with_layout(
                            Vec2::new(right_w, 0.0),
                            egui::Layout::top_down(Align::Min),
                            |ui| {
                                self.render_clipboard_history_col(&ctx, ui, right_w);
                            },
                        );
                    });
                } else {
                    self.render_clipboard_composer_col(ui, avail_w);
                    ui.add_space(18.0);
                    self.render_clipboard_history_col(&ctx, ui, avail_w);
                }
            });
        });
    }

    fn render_clipboard_composer_col(&mut self, ui: &mut egui::Ui, col_w: f32) {
        let pal = self.palette();
        let inner_w = (col_w - 40.0).max(160.0);
        Frame::none()
            .fill(pal.surface_elevated)
            .stroke(Stroke::new(1.0_f32, pal.border_whisper))
            .rounding(Rounding::same(16.0))
            .inner_margin(Margin::same(20.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.label(
                    RichText::new(tr("Hızlı Pano Paylaşımı", "Quick Clipboard Share"))
                        .font(FontId::new(17.0, FontFamily::Name("display_bold".into())))
                        .color(pal.ink_primary),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(tr(
                        "Metin, bağlantı veya sistem panosundaki görseli (Win+Shift+S) eşleşmiş cihazlara anında gönderin.",
                        "Instantly send text, links, or system clipboard images (Win+Shift+S) to paired devices.",
                    ))
                    .font(FontId::new(13.0, FontFamily::Proportional))
                    .color(pal.ink_muted),
                );
                ui.add_space(12.0);

                Frame::none()
                    .fill(pal.surface_recessed)
                    .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                    .rounding(Rounding::same(12.0))
                    .inner_margin(Margin::same(12.0))
                    .show(ui, |ui| {
                        ui.add_sized(
                            Vec2::new((inner_w - 24.0).max(120.0), 130.0),
                            egui::TextEdit::multiline(&mut self.clipboard_composer)
                                .hint_text(tr(
                                    "Metin veya bağlantı yapıştırın...",
                                    "Paste text or link...",
                                ))
                                .frame(false)
                                .font(FontId::new(14.0, FontFamily::Proportional)),
                        );
                    });

                ui.add_space(12.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                    let paste_btn = egui::Button::new(
                        RichText::new(tr("Sistem Panosunu Yapıştır", "Paste System Clipboard"))
                            .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                            .color(pal.ink_primary),
                    )
                    .fill(pal.surface_recessed)
                    .rounding(Rounding::same(10.0))
                    .min_size(Vec2::new(0.0, 36.0));
                    if ui.add(paste_btn).clicked() {
                        if let Ok(mut cb) = Clipboard::new() {
                            if let Ok(txt) = cb.get_text() {
                                if !txt.trim().is_empty() {
                                    self.clipboard_composer = txt;
                                }
                            } else if let Ok(img) = cb.get_image() {
                                if img.width > 0 && img.height > 0 && !img.bytes.is_empty() {
                                    let w = img.width as u32;
                                    let h = img.height as u32;
                                    let rgba = img.bytes.into_owned();
                                    let eng = Arc::clone(&self.engine);
                                    self.rt.spawn(async move {
                                        let _ = eng
                                            .local_clipboard_push_image_rgba(w, h, rgba, false)
                                            .await;
                                    });
                                    self.toast = Some((
                                        true,
                                        tr(
                                            "Sistem panosundaki görsel gönderildi",
                                            "System clipboard image sent",
                                        )
                                        .to_string(),
                                        Instant::now(),
                                    ));
                                }
                            }
                        }
                    }

                    let send_btn = egui::Button::new(
                        RichText::new(tr("Panoyu Gönder", "Send Clipboard"))
                            .font(FontId::new(13.0, FontFamily::Name("ui_semibold".into())))
                            .color(pal.on_accent),
                    )
                    .fill(pal.terracotta)
                    .stroke(Stroke::NONE)
                    .rounding(Rounding::same(10.0))
                    .min_size(Vec2::new(0.0, 36.0));
                    if ui.add(send_btn).clicked() {
                        let content = self.clipboard_composer.trim().to_string();
                        if !content.is_empty() {
                            self.clipboard_composer.clear();
                            let eng = Arc::clone(&self.engine);
                            self.rt.spawn(async move {
                                let _ = eng.local_clipboard_push(content, false).await;
                            });
                        } else if let Ok(mut cb) = Clipboard::new() {
                            if let Ok(img) = cb.get_image() {
                                if img.width > 0 && img.height > 0 && !img.bytes.is_empty() {
                                    let w = img.width as u32;
                                    let h = img.height as u32;
                                    let rgba = img.bytes.into_owned();
                                    let eng = Arc::clone(&self.engine);
                                    self.rt.spawn(async move {
                                        let _ = eng
                                            .local_clipboard_push_image_rgba(w, h, rgba, false)
                                            .await;
                                    });
                                }
                            }
                        }
                    }
                });
            });
    }

    fn render_clipboard_history_col(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        col_w: f32,
    ) {
        let pal = self.palette();
        let inner_w = (col_w - 36.0).max(160.0);
        Frame::none()
            .fill(pal.surface_elevated)
            .stroke(Stroke::new(1.0_f32, pal.border_whisper))
            .rounding(Rounding::same(16.0))
            .inner_margin(Margin::same(18.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(tr("Son Pano Öğeleri", "Recent Clipboard Items"))
                            .font(FontId::new(17.0, FontFamily::Name("display_bold".into())))
                            .color(pal.ink_primary),
                    );
                    ui.label(
                        RichText::new(format!("({} / 30)", self.clipboard_items.len()))
                            .font(FontId::new(12.0, FontFamily::Monospace))
                            .color(pal.ink_muted),
                    );
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let clr = egui::Button::new(
                            RichText::new(tr("Geçmişi Temizle", "Clear History"))
                                .font(FontId::new(12.0, FontFamily::Name("ui_semibold".into())))
                                .color(pal.crimson),
                        )
                        .fill(pal.crimson_wash)
                        .rounding(Rounding::same(8.0));
                        if ui.add(clr).clicked() {
                            let eng = Arc::clone(&self.engine);
                            self.rt.spawn(async move {
                                let _ = eng.local_clipboard_clear_unpinned().await;
                            });
                        }
                    });
                });

                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    for (f, label) in [
                        (ClipboardFilter::All, tr("Tümü", "All")),
                        (ClipboardFilter::Pinned, tr("Sabitlenenler", "Pinned")),
                        (ClipboardFilter::Text, tr("Metin", "Text")),
                        (ClipboardFilter::Url, tr("Bağlantı", "Link")),
                        (ClipboardFilter::Image, tr("Görsel", "Image")),
                    ] {
                        let active = self.clipboard_filter == f;
                        let btn = egui::Button::new(
                            RichText::new(label)
                                .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                                .color(if active { pal.chip_active_fg } else { pal.ink_primary }),
                        )
                        .fill(if active {
                            pal.chip_active_bg
                        } else {
                            pal.surface_recessed
                        })
                        .rounding(Rounding::same(255.0));
                        if ui.add(btn).clicked() {
                            self.clipboard_filter = f;
                        }
                    }
                });

                ui.add_space(10.0);
                Frame::none()
                    .fill(pal.surface_recessed)
                    .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                    .rounding(Rounding::same(10.0))
                    .inner_margin(Margin::symmetric(10.0, 6.0))
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.clipboard_search)
                                .hint_text(tr(
                                    "Pano geçmişinde ara...",
                                    "Search clipboard history...",
                                ))
                                .frame(false)
                                .desired_width(f32::INFINITY)
                                .font(FontId::new(13.0, FontFamily::Proportional)),
                        );
                    });
            });

        ui.add_space(12.0);
        let q = self.clipboard_search.trim().to_lowercase();
        let items: Vec<ClipboardItem> = self
            .clipboard_items
            .iter()
            .filter(|item| match self.clipboard_filter {
                ClipboardFilter::All => true,
                ClipboardFilter::Pinned => item.pinned,
                ClipboardFilter::Text => item.kind == "text",
                ClipboardFilter::Url => item.kind == "url",
                ClipboardFilter::Image => item.kind == "image",
            })
            .filter(|item| q.is_empty() || item.content.to_lowercase().contains(&q))
            .cloned()
            .collect();

        if items.is_empty() {
            Frame::none()
                .fill(pal.surface_elevated)
                .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                .rounding(Rounding::same(14.0))
                .inner_margin(Margin::same(20.0))
                .show(ui, |ui| {
                    ui.set_width((col_w - 40.0).max(160.0));
                    ui.label(
                        RichText::new(tr("Henüz pano öğesi yok.", "No clipboard items yet."))
                            .font(FontId::new(13.5, FontFamily::Proportional))
                            .color(pal.ink_muted),
                    );
                });
        } else {
            for item in items {
                self.render_clipboard_card(ctx, ui, col_w, &item);
                ui.add_space(10.0);
            }
        }
    }

    fn render_clipboard_card(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        col_w: f32,
        item: &ClipboardItem,
    ) {
        let pal = self.palette();
        let card_bg = if item.pinned { pal.pinned_fill } else { pal.surface_elevated };
        let card_border = if item.pinned {
            pal.pinned_border
        } else {
            pal.border_whisper
        };
        let inner_w = (col_w - 32.0).max(160.0);
        let tex_opt = if item.kind == "image" {
            self.ensure_clipboard_texture(ctx, item)
        } else {
            None
        };

        Frame::none()
            .fill(card_bg)
            .stroke(Stroke::new(1.0_f32, card_border))
            .rounding(Rounding::same(14.0))
            .inner_margin(Margin::same(16.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.horizontal(|ui| {
                    match item.kind.as_str() {
                        "url" => {
                            status_pill(ui, tr("Bağlantı", "Link"), pal.ink_primary, pal.slate_wash)
                        }
                        "image" => status_pill(
                            ui,
                            tr("Görsel", "Image"),
                            pal.terracotta,
                            pal.terracotta_wash,
                        ),
                        _ => status_pill(
                            ui,
                            tr("Metin", "Text"),
                            pal.ink_body,
                            pal.surface_recessed,
                        ),
                    }
                    ui.label(
                        RichText::new(&item.source_device_name)
                            .font(FontId::new(12.0, FontFamily::Name("ui_semibold".into())))
                            .color(pal.ink_body),
                    );
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format_hhmm(item.created_at))
                                .font(FontId::new(11.5, FontFamily::Monospace))
                                .color(pal.ink_muted),
                        );
                    });
                });

                ui.add_space(8.0);
                if item.kind == "image" {
                    let dims = match (item.image_width, item.image_height) {
                        (Some(w), Some(h)) => format!("{w} × {h} px"),
                        _ => item.content.clone(),
                    };
                    if let Some(ref tex) = tex_opt {
                        let ts = tex.size_vec2();
                        let max_w = inner_w.min(360.0);
                        let max_h = 180.0;
                        let scale = (max_w / ts.x.max(1.0)).min(max_h / ts.y.max(1.0)).min(1.0);
                        let disp = Vec2::new((ts.x * scale).max(24.0), (ts.y * scale).max(24.0));
                        Frame::none()
                            .fill(pal.surface_recessed)
                            .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                            .rounding(Rounding::same(10.0))
                            .inner_margin(Margin::same(4.0))
                            .show(ui, |ui| {
                                ui.image((tex.id(), disp));
                            });
                        ui.add_space(6.0);
                    }
                    ui.label(
                        RichText::new(dims)
                            .font(FontId::new(12.0, FontFamily::Monospace))
                            .color(pal.ink_muted),
                    );
                } else {
                    let content_font = if item.kind == "url" {
                        FontId::new(13.0, FontFamily::Monospace)
                    } else {
                        FontId::new(14.0, FontFamily::Proportional)
                    };
                    ui.label(
                        RichText::new(truncate_chars(&item.content, 280))
                            .font(content_font)
                            .color(if item.kind == "url" {
                                pal.terracotta
                            } else {
                                pal.ink_primary
                            }),
                    );
                }

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let is_copied = self
                        .copied_feedback
                        .as_ref()
                        .is_some_and(|(id, _)| id == &item.id);
                    let copy_label = if is_copied {
                        tr("Kopyalandı", "Copied")
                    } else if item.kind == "image" {
                        tr("Panoya Kopyala", "Copy Image")
                    } else {
                        tr("Kopyala", "Copy")
                    };
                    let copy_btn = egui::Button::new(
                        RichText::new(copy_label)
                            .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                            .color(pal.on_accent),
                    )
                    .fill(if is_copied {
                        pal.emerald
                    } else {
                        pal.terracotta
                    })
                    .rounding(Rounding::same(8.0));
                    if ui.add(copy_btn).clicked() {
                        if item.kind == "image" {
                            if let Some((w, h, rgba)) = self.load_item_rgba(item) {
                                self.clipboard_bridge
                                    .write_os_clipboard_image_loop_safe(w, h, &rgba);
                                self.copied_feedback = Some((item.id.clone(), Instant::now()));
                            }
                        } else {
                            self.clipboard_bridge
                                .write_os_clipboard_loop_safe(&item.content);
                            self.copied_feedback = Some((item.id.clone(), Instant::now()));
                        }
                    }

                    if item.kind == "image" {
                        let save_btn = egui::Button::new(
                            RichText::new(tr("Kaydet", "Save"))
                                .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                                .color(pal.ink_primary),
                        )
                        .fill(pal.surface_recessed)
                        .rounding(Rounding::same(8.0));
                        if ui.add(save_btn).clicked() {
                            if let Some(raw) = self.load_item_raw_bytes(item) {
                                let ext = if item.mime_type.as_deref() == Some("image/jpeg") {
                                    "jpg"
                                } else {
                                    "png"
                                };
                                let default_name = format!("senkron-pano-{}.{ext}", &item.id[..8.min(item.id.len())]);
                                let start_dir = PathBuf::from(&self.downloads_dir);
                                std::thread::spawn(move || {
                                    let _ = std::fs::create_dir_all(&start_dir);
                                    if let Some(dest) = rfd::FileDialog::new()
                                        .set_directory(&start_dir)
                                        .set_file_name(&default_name)
                                        .save_file()
                                    {
                                        let _ = std::fs::write(dest, &raw);
                                    }
                                });
                            }
                        }
                    }

                    let pin_btn = egui::Button::new(
                        RichText::new(if item.pinned {
                            tr("Sabitlendi", "Pinned")
                        } else {
                            tr("Sabitle", "Pin")
                        })
                        .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                        .color(if item.pinned {
                            pal.terracotta
                        } else {
                            pal.ink_primary
                        }),
                    )
                    .fill(if item.pinned {
                        pal.terracotta_wash
                    } else {
                        pal.surface_recessed
                    })
                    .rounding(Rounding::same(8.0));
                    if ui.add(pin_btn).clicked() {
                        let eng = Arc::clone(&self.engine);
                        let id = item.id.clone();
                        self.rt.spawn(async move {
                            let _ = eng.local_clipboard_toggle_pin(&id).await;
                        });
                    }

                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let del_btn = egui::Button::new(
                            RichText::new(tr("Sil", "Delete"))
                                .font(FontId::new(12.0, FontFamily::Name("ui_semibold".into())))
                                .color(pal.crimson),
                        )
                        .fill(pal.crimson_wash)
                        .rounding(Rounding::same(8.0));
                        if ui.add(del_btn).clicked() {
                            let eng = Arc::clone(&self.engine);
                            let id = item.id.clone();
                            self.rt.spawn(async move {
                                let _ = eng.local_clipboard_delete(&id).await;
                            });
                        }
                    });
                });
            });
    }

    fn send_phone_input(&self, ev: RemoteInputEvent) {
        let eng = Arc::clone(&self.engine);
        self.rt.spawn(async move {
            eng.send_remote_input(ev).await;
        });
    }

    fn set_media_fullscreen(&mut self, ctx: &egui::Context, enabled: bool) {
        self.media_fullscreen = enabled;
        self.fs_drawer_open = false;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(enabled));
    }

    fn apply_quality_preset(&mut self, preset: ScreenQualityPreset) {
        self.quality_preset = preset;
        let eng = Arc::clone(&self.engine);
        let watch_active = self.phone_stream_active;
        let share_active = self.pc_stream_active;
        let second_active = self.second_display_active;
        if watch_active {
            let e1 = Arc::clone(&eng);
            self.rt.spawn(async move {
                e1.request_phone_screen_start(
                    preset.fps(),
                    preset.phone_max_width(),
                    preset.quality(),
                    preset.bitrate_kbps(),
                    Some("h264".to_string()),
                    Some(preset.preset_key().to_string()),
                )
                .await;
            });
        }
        if share_active {
            let e2 = Arc::clone(&eng);
            self.rt.spawn(async move {
                e2.start_pc_screen_share(
                    preset.fps(),
                    preset.pc_max_width(),
                    preset.quality(),
                    preset.bitrate_kbps(),
                    Some("h264".to_string()),
                    Some(preset.preset_key().to_string()),
                )
                .await;
            });
        }
        if second_active {
            self.start_selected_second_display();
        }
    }

    fn refresh_display_targets(&mut self) {
        self.monitors = list_monitors();
        self.windows = list_capturable_windows();

        let monitor_still_valid = self
            .selected_monitor_id
            .as_ref()
            .is_some_and(|id| self.monitors.iter().any(|m| &m.id == id));
        if !monitor_still_valid {
            self.selected_monitor_id = self
                .monitors
                .iter()
                .find(|m| !m.is_primary)
                .or_else(|| self.monitors.first())
                .map(|m| m.id.clone());
        }

        let win_still_valid = self
            .selected_window_hwnd
            .is_some_and(|h| self.windows.iter().any(|w| w.hwnd == h));
        if !win_still_valid {
            self.selected_window_hwnd = self.windows.first().map(|w| w.hwnd);
        }

        // Auto-prefer Monitor mode when 2+ extended monitors exist; keep Window choice otherwise when windows exist
        if self.monitors.len() >= 2 {
            self.second_display_use_window = false;
        } else if !self.windows.is_empty() && !self.second_display_active {
            self.second_display_use_window = true;
        }
    }

    fn start_selected_second_display(&mut self) {
        let mut restore_hwnd: Option<isize> = None;
        let mut need_auto_extend = false;
        let mut preferred_monitor_id: Option<String> = self.selected_monitor_id.clone();

        let source = if self.second_display_use_window {
            let win = self
                .selected_window_hwnd
                .and_then(|h| self.windows.iter().find(|w| w.hwnd == h))
                .or_else(|| self.windows.first())
                .cloned();
            match win {
                Some(w) => {
                    if w.is_minimized {
                        restore_hwnd = Some(w.hwnd);
                    }
                    SecondDisplaySource::Window {
                        hwnd: w.hwnd,
                        title: w.title,
                        rect: w.rect,
                    }
                }
                None => {
                    self.toast = Some((
                        false,
                        tr(
                            "Yansıtılacak açık pencere bulunamadı",
                            "No open window found to mirror",
                        )
                        .to_string(),
                        Instant::now(),
                    ));
                    return;
                }
            }
        } else {
            let mon = self
                .selected_monitor_id
                .as_ref()
                .and_then(|id| self.monitors.iter().find(|m| &m.id == id))
                .or_else(|| self.monitors.iter().find(|m| !m.is_primary))
                .or_else(|| self.monitors.first())
                .cloned();
            match mon {
                Some(m) => {
                    if !monitors_are_extended(&self.monitors) {
                        need_auto_extend = true;
                        preferred_monitor_id = Some(m.id.clone());
                    }
                    SecondDisplaySource::Monitor {
                        device_name: m.device_name,
                        label: m.label,
                        rect: m.rect,
                    }
                }
                None => {
                    need_auto_extend = true;
                    SecondDisplaySource::Monitor {
                        device_name: String::new(),
                        label: tr("Ekran 2", "Display 2").to_string(),
                        rect: crate::protocol::CaptureRect {
                            left: 0,
                            top: 0,
                            width: 1920,
                            height: 1080,
                        },
                    }
                }
            }
        };

        if need_auto_extend {
            self.pending_monitors_refresh_at = Some(Instant::now() + Duration::from_millis(900));
            self.toast = Some((
                true,
                tr(
                    "Windows Uzat modu açılıyor, 2. Ekran yayına alınıyor...",
                    "Switching to Windows Extend mode, starting 2nd Display...",
                )
                .to_string(),
                Instant::now(),
            ));
        }

        let eng = Arc::clone(&self.engine);
        let preset = self.quality_preset;
        self.rt.spawn(async move {
            if let Some(hwnd) = restore_hwnd {
                let _ = tokio::task::spawn_blocking(move || restore_window_if_minimized(hwnd))
                    .await;
            }
            let final_source = if need_auto_extend {
                let _ = tokio::task::spawn_blocking(switch_display_extend).await;
                let mut resolved: Option<SecondDisplaySource> = None;
                for _ in 0..16 {
                    tokio::time::sleep(Duration::from_millis(150)).await;
                    let mons = tokio::task::spawn_blocking(list_monitors)
                        .await
                        .unwrap_or_default();
                    if monitors_are_extended(&mons) {
                        let chosen = mons
                            .iter()
                            .find(|m| !m.is_primary)
                            .or_else(|| {
                                preferred_monitor_id
                                    .as_ref()
                                    .and_then(|id| mons.iter().find(|m| &m.id == id))
                            })
                            .or_else(|| mons.first());
                        if let Some(m) = chosen {
                            resolved = Some(SecondDisplaySource::Monitor {
                                device_name: m.device_name.clone(),
                                label: m.label.clone(),
                                rect: m.rect,
                            });
                            break;
                        }
                    }
                }
                resolved.unwrap_or(source)
            } else {
                source
            };
            eng.start_second_display_share(
                final_source,
                preset.fps(),
                preset.pc_max_width(),
                preset.quality(),
                preset.bitrate_kbps(),
                Some("h264".to_string()),
                Some(preset.preset_key().to_string()),
            )
            .await;
        });
    }

    fn toggle_pc_dim(&mut self) {
        let eng = Arc::clone(&self.engine);
        self.rt.spawn(async move {
            let _ = eng.toggle_pc_screen_dim().await;
        });
    }

    fn render_preset_selector(&mut self, ui: &mut egui::Ui, dark: bool) {
        let pal = self.palette();
        if self.is_bt_only() {
            status_pill(
                ui,
                "640p · 5–8 FPS · Bluetooth",
                if dark { pal.on_accent } else { pal.slate_ink },
                if dark {
                    Color32::from_rgba_unmultiplied(43, 76, 126, 210)
                } else {
                    pal.slate_wash
                },
            );
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
            for preset in [
                ScreenQualityPreset::Auto,
                ScreenQualityPreset::Fast,
                ScreenQualityPreset::Balanced,
                ScreenQualityPreset::Sharp,
            ] {
                let selected = self.quality_preset == preset;
                let (fill, text_col) = if selected {
                    (pal.terracotta, pal.on_accent)
                } else if dark {
                    (Color32::from_rgba_unmultiplied(63, 63, 70, 210), pal.on_accent)
                } else {
                    (pal.surface_recessed, pal.ink_primary)
                };
                let btn = egui::Button::new(
                    RichText::new(preset.label())
                        .font(FontId::new(12.0, FontFamily::Name("ui_semibold".into())))
                        .color(text_col),
                )
                .fill(fill)
                .stroke(if dark {
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 40))
                } else {
                    Stroke::new(1.0_f32, pal.border_whisper)
                })
                .rounding(Rounding::same(8.0))
                .min_size(Vec2::new(0.0, 30.0));
                if ui.add(btn).clicked() && !selected {
                    self.apply_quality_preset(preset);
                }
            }
        });
    }

    fn render_media_fullscreen(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let pal = self.palette();
        let avail = ui.available_size();
        let box_w = (avail.x - 16.0).max(200.0);
        let box_h = (avail.y - 16.0).max(200.0);
        ui.vertical_centered(|ui| {
            self.render_phone_canvas(ctx, ui, box_w, box_h, true);
        });

        // Top-right corner: semi-transparent "Kontroller" drawer toggle + "×" exit button
        egui::Area::new(egui::Id::new("media_fullscreen_top_actions"))
            .anchor(egui::Align2::RIGHT_TOP, Vec2::new(-16.0, 16.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let drawer_btn = egui::Button::new(
                        RichText::new(if self.fs_drawer_open {
                            tr("Kontroller ×", "Controls ×")
                        } else {
                            tr("Kontroller", "Controls")
                        })
                        .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                        .color(pal.on_accent),
                    )
                    .fill(if self.fs_drawer_open {
                        pal.terracotta
                    } else {
                        Color32::from_rgba_unmultiplied(24, 24, 27, 185)
                    })
                    .stroke(Stroke::new(
                        1.0_f32,
                        Color32::from_rgba_unmultiplied(255, 255, 255, 90),
                    ))
                    .rounding(Rounding::same(20.0))
                    .min_size(Vec2::new(0.0, 38.0));
                    if ui.add(drawer_btn).clicked() {
                        self.fs_drawer_open = !self.fs_drawer_open;
                    }

                    let close_btn = egui::Button::new(
                        RichText::new("×")
                            .font(FontId::new(20.0, FontFamily::Name("display_bold".into())))
                            .color(pal.on_accent),
                    )
                    .fill(Color32::from_rgba_unmultiplied(24, 24, 27, 185))
                    .stroke(Stroke::new(
                        1.0_f32,
                        Color32::from_rgba_unmultiplied(255, 255, 255, 90),
                    ))
                    .rounding(Rounding::same(255.0))
                    .min_size(Vec2::splat(38.0));
                    if ui
                        .add(close_btn)
                        .on_hover_text(tr(
                            "Tam Ekrandan Çık (Esc / F11)",
                            "Exit Fullscreen (Esc / F11)",
                        ))
                        .clicked()
                    {
                        self.set_media_fullscreen(ctx, false);
                    }
                });
            });

        // Collapsible translucent right-top drawer (rgba(24,24,27,0.74) -> alpha 189)
        if self.fs_drawer_open {
            egui::Area::new(egui::Id::new("media_fullscreen_drawer"))
                .anchor(egui::Align2::RIGHT_TOP, Vec2::new(-16.0, 64.0))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    Frame::none()
                        .fill(Color32::from_rgba_unmultiplied(24, 24, 27, 189))
                        .stroke(Stroke::new(
                            1.0_f32,
                            Color32::from_rgba_unmultiplied(255, 255, 255, 55),
                        ))
                        .rounding(Rounding::same(16.0))
                        .inner_margin(Margin::same(16.0))
                        .show(ui, |ui| {
                            ui.set_width(276.0);
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(tr("ÇÖZÜNÜRLÜK", "RESOLUTION"))
                                        .font(FontId::new(10.5, FontFamily::Monospace))
                                        .color(pal.on_stage_muted),
                                );
                                ui.add_space(6.0);
                                self.render_preset_selector(ui, true);

                                ui.add_space(12.0);
                                ui.label(
                                    RichText::new(tr("GEZİNME & DONANIM", "NAVIGATION & HARDWARE"))
                                        .font(FontId::new(10.5, FontFamily::Monospace))
                                        .color(pal.on_stage_muted),
                                );
                                ui.add_space(6.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                                    for (label, action, danger) in [
                                        (tr("Geri", "Back"), "nav_back", false),
                                        (tr("Ana Ekran", "Home"), "nav_home", false),
                                        (tr("Son Uygulamalar", "Recents"), "nav_recents", false),
                                        (tr("Ses -", "Vol -"), "vol_down", false),
                                        (tr("Ses +", "Vol +"), "vol_up", false),
                                        (
                                            tr("Ekranı Karart (%5)", "Dim Screen (5%)"),
                                            "screen_dim_toggle",
                                            false,
                                        ),
                                        (tr("Ekranı Kilitle", "Lock Screen"), "screen_lock", false),
                                        (tr("Ekranı Aç", "Wake Screen"), "screen_wake", false),
                                        (tr("Güç / Kapat", "Power Menu"), "power_menu", true),
                                    ] {
                                        let btn = egui::Button::new(
                                            RichText::new(label)
                                                .font(FontId::new(
                                                    12.0,
                                                    FontFamily::Name("ui_semibold".into()),
                                                ))
                                                .color(pal.on_accent),
                                        )
                                        .fill(if danger {
                                            pal.terracotta
                                        } else {
                                            Color32::from_rgba_unmultiplied(63, 63, 70, 210)
                                        })
                                        .rounding(Rounding::same(8.0))
                                        .min_size(Vec2::new(0.0, 30.0));
                                        if ui.add(btn).clicked() {
                                            self.send_phone_input(RemoteInputEvent::phone_action(
                                                action,
                                            ));
                                        }
                                    }
                                });

                                ui.add_space(10.0);
                                let pc_dim_lbl = if self.pc_dimmed {
                                    tr("PC Ekranını Aydınlat", "Restore PC Brightness")
                                } else {
                                    tr("PC Ekranını Karart (%5)", "Dim PC Screen (5%)")
                                };
                                let pc_dim_btn = egui::Button::new(
                                    RichText::new(pc_dim_lbl)
                                        .font(FontId::new(
                                            12.0,
                                            FontFamily::Name("ui_semibold".into()),
                                        ))
                                        .color(pal.on_accent),
                                )
                                .fill(if self.pc_dimmed {
                                    pal.terracotta
                                } else {
                                    Color32::from_rgba_unmultiplied(63, 63, 70, 210)
                                })
                                .rounding(Rounding::same(8.0))
                                .min_size(Vec2::new(276.0, 32.0));
                                if ui.add(pc_dim_btn).clicked() {
                                    self.toggle_pc_dim();
                                }
                            });
                        });
                });
        }
    }

    fn render_phone_canvas(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        box_w: f32,
        stage_h: f32,
        is_fullscreen: bool,
    ) {
        let pal = self.palette();
        let tex_info = self
            .remote_screen_tex
            .as_ref()
            .map(|t| (t.id(), t.size_vec2()));
        if let Some((tex_id, tex_size)) = tex_info {
            let aspect = if tex_size.y > 0.0 {
                tex_size.x / tex_size.y
            } else {
                9.0 / 16.0
            };
            let mut draw_w = box_w;
            let mut draw_h = draw_w / aspect;
            if draw_h > stage_h {
                draw_h = stage_h;
                draw_w = draw_h * aspect;
            }
            let fit_size = Vec2::new(draw_w.max(64.0), draw_h.max(64.0));
            ui.vertical_centered(|ui| {
                let (img_rect, resp) = ui.allocate_exact_size(fit_size, Sense::click_and_drag());
                ui.painter().image(
                    tex_id,
                    img_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );

                let to_norm = |pos: Pos2| -> (f64, f64) {
                    let nx = ((pos.x - img_rect.left()) / img_rect.width().max(1.0))
                        .clamp(0.0, 1.0) as f64;
                    let ny = ((pos.y - img_rect.top()) / img_rect.height().max(1.0))
                        .clamp(0.0, 1.0) as f64;
                    (nx, ny)
                };

                if resp.is_pointer_button_down_on() && self.drag_start_norm.is_none() {
                    if let Some(pos) = ctx.pointer_interact_pos() {
                        let (nx, ny) = to_norm(pos);
                        self.drag_start_norm = Some((nx, ny, Instant::now()));
                        self.drag_hold_triggered = false;
                    }
                }

                // Live hold feedback ring (#C85A32) and immediate long_press trigger at 420 ms
                if let Some((sx, sy, t0)) = self.drag_start_norm {
                    let primary_down = ctx.input(|i| i.pointer.primary_down());
                    if primary_down && !self.drag_hold_triggered {
                        if let Some(pos) = ctx.pointer_interact_pos() {
                            let (cx, cy) = to_norm(pos);
                            let dist_px = ((cx - sx) * img_rect.width() as f64)
                                .hypot((cy - sy) * img_rect.height() as f64);
                            if dist_px < 10.0 {
                                let elapsed = t0.elapsed();
                                let progress = (elapsed.as_secs_f32() / 0.42).clamp(0.15, 1.0);
                                let radius = 12.0 + 10.0 * progress;
                                ui.painter().circle_filled(
                                    pos,
                                    radius,
                                    Color32::from_rgba_unmultiplied(0xC8, 0x5A, 0x32, 48),
                                );
                                ui.painter().circle_stroke(
                                    pos,
                                    radius,
                                    Stroke::new(2.5_f32, pal.terracotta),
                                );
                                ctx.request_repaint_after(Duration::from_millis(16));
                                if elapsed >= Duration::from_millis(420) {
                                    self.drag_hold_triggered = true;
                                    self.send_phone_input(RemoteInputEvent {
                                        target: "phone".to_string(),
                                        action: "long_press".to_string(),
                                        x: Some(cx),
                                        y: Some(cy),
                                        x2: None,
                                        y2: None,
                                        duration_ms: Some(LONG_PRESS_DEFAULT_MS),
                                        delta_y: None,
                                        text: None,
                                    });
                                }
                            }
                        }
                    }
                }

                if resp.secondary_clicked() {
                    if let Some(pos) = ctx.pointer_interact_pos() {
                        let (nx, ny) = to_norm(pos);
                        self.send_phone_input(RemoteInputEvent {
                            target: "phone".to_string(),
                            action: "long_press".to_string(),
                            x: Some(nx),
                            y: Some(ny),
                            x2: None,
                            y2: None,
                            duration_ms: Some(LONG_PRESS_DEFAULT_MS),
                            delta_y: None,
                            text: None,
                        });
                    }
                }

                let released = ctx.input(|i| i.pointer.primary_released());
                if released {
                    let already_held = std::mem::take(&mut self.drag_hold_triggered);
                    if let Some((sx, sy, t0)) = self.drag_start_norm.take() {
                        if !already_held {
                            let release_pos = ctx
                                .pointer_interact_pos()
                                .or_else(|| ctx.input(|i| i.pointer.latest_pos()));
                            if let Some(pos) = release_pos {
                                let (ex, ey) = to_norm(pos);
                                let dist_px = ((ex - sx) * img_rect.width() as f64)
                                    .hypot((ey - sy) * img_rect.height() as f64);
                                let elapsed_ms = t0.elapsed().as_millis() as i64;
                                if dist_px >= 10.0 {
                                    self.send_phone_input(RemoteInputEvent {
                                        target: "phone".to_string(),
                                        action: "swipe".to_string(),
                                        x: Some(sx),
                                        y: Some(sy),
                                        x2: Some(ex),
                                        y2: Some(ey),
                                        duration_ms: Some(elapsed_ms.clamp(120, 800)),
                                        delta_y: None,
                                        text: None,
                                    });
                                } else {
                                    self.send_phone_input(RemoteInputEvent {
                                        target: "phone".to_string(),
                                        action: "tap".to_string(),
                                        x: Some(ex),
                                        y: Some(ey),
                                        x2: None,
                                        y2: None,
                                        duration_ms: None,
                                        delta_y: None,
                                        text: None,
                                    });
                                }
                            }
                        }
                    }
                }

                if resp.hovered() {
                    let scroll_y = ctx.input(|i| i.smooth_scroll_delta.y);
                    let can_scroll = self
                        .last_scroll_sent
                        .is_none_or(|t| t.elapsed() >= Duration::from_millis(140));
                    if scroll_y.abs() > 2.0 && can_scroll {
                        self.last_scroll_sent = Some(Instant::now());
                        let nx = resp
                            .hover_pos()
                            .map(|p| to_norm(p).0)
                            .unwrap_or(0.5);
                        let (y1, y2) = if scroll_y > 0.0 {
                            (0.35, 0.72)
                        } else {
                            (0.72, 0.35)
                        };
                        self.send_phone_input(RemoteInputEvent {
                            target: "phone".to_string(),
                            action: "swipe".to_string(),
                            x: Some(nx),
                            y: Some(y1),
                            x2: Some(nx),
                            y2: Some(y2),
                            duration_ms: Some(220),
                            delta_y: None,
                            text: None,
                        });
                    }
                }
            });
        } else {
            ui.vertical_centered(|ui| {
                ui.add_space((stage_h * 0.36).max(40.0));
                ui.label(
                    RichText::new(tr("Telefon Ekranı Bekleniyor", "Waiting for Phone Screen"))
                        .font(FontId::new(18.0, FontFamily::Name("display_bold".into())))
                        .color(pal.on_accent),
                );
                ui.add_space(6.0);
                let hint = if is_fullscreen {
                    tr(
                        "Telefondan Ekranımı Yansıt'ı başlatın veya Esc / × ile tam ekrandan çıkın.",
                        "Start Screen Mirroring on your phone or press Esc / × to exit fullscreen.",
                    )
                } else {
                    tr(
                        "Sağdaki panelden Telefon Ekranını İzle butonuna basın veya telefondan Ekranımı Yansıt'ı başlatın.",
                        "Click Watch Phone Screen on the right panel or start Screen Mirroring on your phone.",
                    )
                };
                ui.label(
                    RichText::new(hint)
                        .font(FontId::new(13.0, FontFamily::Proportional))
                        .color(pal.on_stage_muted),
                );
            });
        }
    }

    fn render_audio_toggle_button(&mut self, ui: &mut egui::Ui, connected: bool) {
        let pal = self.palette();
        if self.is_bt_only() {
            let bt_disabled = egui::Button::new(
                RichText::new(tr(
                    "Ses (Wi-Fi / USB Gerekli)",
                    "Audio (Wi-Fi / USB Required)",
                ))
                    .font(FontId::new(12.0, FontFamily::Name("ui_semibold".into())))
                    .color(pal.ink_muted),
            )
            .fill(pal.surface_recessed)
            .stroke(Stroke::new(1.0_f32, pal.border_whisper))
            .rounding(Rounding::same(10.0))
            .min_size(Vec2::new(0.0, 36.0));
            ui.add_enabled(false, bt_disabled).on_disabled_hover_text(tr(
                "Canlı ses aktarımı için Ev Wi-Fi veya USB gerekir",
                "Home Wi-Fi or USB is required for live audio streaming",
            ));
            return;
        }
        let active = self.audio_enabled;
        let (bg, border, fg, label) = if active {
            (
                pal.emerald_wash,
                pal.emerald_border,
                pal.emerald,
                tr("Ses Açık · Kapat", "Audio On · Mute"),
            )
        } else {
            (
                pal.surface_recessed,
                pal.border_whisper,
                pal.ink_body,
                tr("Ses Aç / Kapat", "Toggle Audio"),
            )
        };
        let btn = egui::Button::new(
            RichText::new(label)
                .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                .color(fg),
        )
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .rounding(Rounding::same(10.0))
        .min_size(Vec2::new(0.0, 36.0));
        if ui
            .add_enabled(connected, btn)
            .on_hover_text(tr(
                "Ses Aç / Kapat (Bilgisayar sesini telefona aktar)",
                "Toggle Audio (Stream PC audio to phone)",
            ))
            .clicked()
        {
            let next = !self.audio_enabled;
            self.audio_enabled = next;
            let eng = Arc::clone(&self.engine);
            self.rt.spawn(async move {
                eng.set_audio_enabled(next, true).await;
            });
        }
    }

    fn render_bt_media_banner(&mut self, ui: &mut egui::Ui, avail_w: f32) {
        let pal = self.palette();
        if !self.is_bt_only() {
            return;
        }
        let is_second = self.media_mode == MediaMode::SecondDisplay;
        let body = if is_second {
            tr(
                "2. Ekran modu ve canlı ses aktarımı için Ev Wi-Fi veya USB bağlantısı gereklidir. Fare, klavye ve dosya paylaşımı Bluetooth üzerinden kesintisiz çalışır.",
                "Home Wi-Fi or USB connection is required for 2nd Display mode and live audio. Mouse, keyboard, and file sharing work seamlessly over Bluetooth.",
            )
        } else {
            tr(
                "Yüksek hızlı ekran ve canlı ses için Ev Wi-Fi veya USB önerilir. İsterseniz düşük hızlı önizleme (640p · 5–8 FPS) başlatabilirsiniz.",
                "Home Wi-Fi or USB is recommended for high-speed screen mirroring and live audio. You can still start a low-speed preview (640p · 5–8 FPS).",
            )
        };
        Frame::none()
            .fill(pal.slate_wash)
            .stroke(Stroke::new(1.0_f32, pal.slate_border))
            .rounding(Rounding::same(12.0))
            .inner_margin(Margin::symmetric(16.0, 12.0))
            .show(ui, |ui| {
                ui.set_width((avail_w - 32.0).max(200.0));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(10.0, 6.0);
                    let (dot_r, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                    ui.painter().circle_filled(dot_r.center(), 4.0, pal.slate_ink);
                    ui.vertical(|ui| {
                        ui.set_max_width((avail_w - 240.0).max(180.0));
                        ui.label(
                            RichText::new(tr(
                                "Bluetooth Bağlantısı Aktif",
                                "Bluetooth Connection Active",
                            ))
                                .font(FontId::new(13.0, FontFamily::Name("display_bold".into())))
                                .color(pal.slate_ink),
                        );
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(body)
                                .font(FontId::new(12.5, FontFamily::Proportional))
                                .color(pal.ink_body),
                        );
                    });
                });
            });
        ui.add_space(12.0);
    }

    fn render_media(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let pal = self.palette();
        egui::ScrollArea::vertical().show(ui, |ui| {
            Frame::none().inner_margin(Margin::same(24.0)).show(ui, |ui| {
                let avail_w = ui.available_width().clamp(260.0, 1260.0);
                ui.set_width(avail_w);

                // Compact single 40px telemetry & audio strip (DESIGN.md §16.3.C)
                let connected = !self.peers.is_empty();
                let (badge_txt, badge_known) = self.format_wifi_badge();
                let (badge_fg, badge_bg) = if self.is_bt_only() {
                    (pal.slate_ink, pal.slate_wash)
                } else if self.best_peer().is_some_and(|p| p.transport == "usb") {
                    (pal.ink_primary, pal.surface_recessed)
                } else if self.best_peer().is_some_and(|p| p.transport == "p2p") {
                    (pal.terracotta, pal.terracotta_wash)
                } else if badge_known {
                    (pal.emerald, pal.emerald_wash)
                } else {
                    (pal.ink_muted, pal.surface_recessed)
                };
                Frame::none()
                    .fill(pal.surface_elevated)
                    .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                    .rounding(Rounding::same(12.0))
                    .inner_margin(Margin::symmetric(16.0, 8.0))
                    .show(ui, |ui| {
                        ui.set_width((avail_w - 32.0).max(200.0));
                        ui.set_min_height(36.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(10.0, 6.0);
                            status_pill(
                                ui,
                                if connected {
                                    &badge_txt
                                } else {
                                    tr("Bağlı Değil", "Disconnected")
                                },
                                if connected { badge_fg } else { pal.ink_muted },
                                if connected { badge_bg } else { pal.surface_recessed },
                            );
                            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                self.render_audio_toggle_button(ui, connected);
                            });
                        });
                    });
                ui.add_space(12.0);
                self.render_bt_media_banner(ui, avail_w);

                if self.media_mode == MediaMode::SharePc {
                    self.render_media_share_pc(ui, avail_w);
                    return;
                }
                if self.media_mode == MediaMode::SecondDisplay {
                    self.render_media_second_display(ui, avail_w);
                    return;
                }

                if avail_w >= 860.0 {
                    let gap = 20.0;
                    let rail_w = 320.0;
                    let stage_w = (avail_w - gap - rail_w).max(360.0);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        ui.allocate_ui_with_layout(
                            Vec2::new(stage_w, 0.0),
                            egui::Layout::top_down(Align::Min),
                            |ui| {
                                self.render_media_watch_stage(ctx, ui, stage_w);
                            },
                        );
                        ui.allocate_ui_with_layout(
                            Vec2::new(rail_w, 0.0),
                            egui::Layout::top_down(Align::Min),
                            |ui| {
                                self.render_media_watch_controls(ui, rail_w);
                            },
                        );
                    });
                } else {
                    self.render_media_watch_stage(ctx, ui, avail_w);
                    ui.add_space(16.0);
                    self.render_media_watch_controls(ui, avail_w);
                }
            });
        });
    }

    fn render_media_watch_stage(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, width: f32) {
        let pal = self.palette();
        let inner_w = (width - 36.0).max(200.0);
        Frame::none()
            .fill(pal.surface_elevated)
            .stroke(Stroke::new(1.2_f32, pal.border_whisper))
            .rounding(Rounding::same(16.0))
            .inner_margin(Margin::same(18.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        let rtt_txt = self
                            .best_rtt_ms()
                            .map(|r| format!("{r} ms"))
                            .unwrap_or_else(|| "LAN".to_string());
                        let (w, h) = self.remote_screen_size;
                        let tele_txt = if self.phone_stream_active && w > 0 && h > 0 {
                            format!(
                                "{} · {:.0} FPS · {} · {}x{}",
                                self.active_screen_codec,
                                self.remote_screen_fps.max(1.0),
                                rtt_txt,
                                w,
                                h
                            )
                        } else {
                            format!(
                                "{} · {} · {rtt_txt}",
                                self.active_screen_codec,
                                tr("Beklemede", "Standby")
                            )
                        };
                        if self.phone_stream_active {
                            status_pill(ui, &tele_txt, pal.emerald, pal.emerald_wash);
                        } else {
                            status_pill(ui, &tele_txt, pal.ink_muted, pal.surface_recessed);
                        }
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            let fs_btn = egui::Button::new(
                                RichText::new(tr("Tam Ekran", "Fullscreen"))
                                    .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                                    .color(pal.chip_active_fg),
                            )
                            .fill(pal.chip_active_bg)
                            .rounding(Rounding::same(8.0))
                            .min_size(Vec2::new(0.0, 30.0));
                            if ui
                                .add(fs_btn)
                                .on_hover_text(tr("F11 ile tam ekran", "Press F11 for fullscreen"))
                                .clicked()
                            {
                                self.set_media_fullscreen(ctx, true);
                            }
                            if inner_w >= 460.0 {
                                ui.label(
                                    RichText::new(tr(
                                        "Tıkla · Basılı Tut (420ms) · Sürükle",
                                        "Click · Hold (420ms) · Drag",
                                    ))
                                        .font(FontId::new(11.0, FontFamily::Monospace))
                                        .color(pal.ink_muted),
                                );
                            }
                        });
                    });

                    ui.add_space(12.0);

                    let stage_h = 520.0f32.min((ctx.screen_rect().height() - 240.0).max(320.0));
                    Frame::none()
                        .fill(pal.stage_dark)
                        .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                        .rounding(Rounding::same(16.0))
                        .inner_margin(Margin::same(12.0))
                        .show(ui, |ui| {
                            let box_w = (inner_w - 24.0).max(160.0);
                            ui.set_min_size(Vec2::new(box_w, stage_h));
                            self.render_phone_canvas(ctx, ui, box_w, stage_h, false);
                        });
                });
            });
    }

    fn render_media_watch_controls(&mut self, ui: &mut egui::Ui, width: f32) {
        let pal = self.palette();
        let inner_w = (width - 36.0).max(160.0);

        // 1. Stream control card
        Frame::none()
            .fill(pal.surface_elevated)
            .stroke(Stroke::new(1.2_f32, pal.border_whisper))
            .rounding(Rounding::same(16.0))
            .inner_margin(Margin::same(18.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(tr("YAYIN KONTROLÜ", "STREAM CONTROL"))
                            .font(FontId::new(11.5, FontFamily::Monospace))
                            .color(pal.ink_muted),
                    );
                    ui.add_space(10.0);
                    let connected = !self.peers.is_empty();
                    let bt_only = self.is_bt_only();
                    if !self.phone_stream_active {
                        let start_lbl = if bt_only {
                            tr("Düşük Hızlı Önizleme Başlat", "Start Low-Speed Preview")
                        } else {
                            tr("Telefon Ekranını İzle", "Watch Phone Screen")
                        };
                        let start_btn = egui::Button::new(
                            RichText::new(start_lbl)
                                .font(FontId::new(13.5, FontFamily::Name("ui_semibold".into())))
                                .color(if connected && bt_only {
                                    pal.chip_active_fg
                                } else {
                                    pal.on_accent
                                }),
                        )
                        .fill(if !connected {
                            pal.ink_muted
                        } else if bt_only {
                            pal.slate_ink
                        } else {
                            pal.terracotta
                        })
                        .rounding(Rounding::same(10.0))
                        .min_size(Vec2::new(inner_w, 38.0));
                        if ui.add_enabled(connected, start_btn).clicked() {
                            let eng = Arc::clone(&self.engine);
                            let preset = self.quality_preset;
                            self.rt.spawn(async move {
                                if bt_only {
                                    eng.request_phone_screen_start(
                                        BT_MAX_VIDEO_FPS,
                                        480,
                                        62,
                                        BT_MAX_VIDEO_BITRATE_KBPS,
                                        Some("h264".to_string()),
                                        Some("bt_preview".to_string()),
                                    )
                                    .await;
                                } else {
                                    eng.request_phone_screen_start(
                                        preset.fps(),
                                        preset.phone_max_width(),
                                        preset.quality(),
                                        preset.bitrate_kbps(),
                                        Some("h264".to_string()),
                                        Some(preset.preset_key().to_string()),
                                    )
                                    .await;
                                }
                            });
                        }
                        if !connected {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(tr(
                                    "Önce bir telefon bağlayın (USB, Wi-Fi, Uzaktan veya Bluetooth)",
                                    "Connect a phone first (USB, Wi-Fi, Remote P2P, or Bluetooth)",
                                ))
                                    .font(FontId::new(12.0, FontFamily::Proportional))
                                    .color(pal.amber),
                            );
                        }
                    } else {
                        let stop_btn = egui::Button::new(
                            RichText::new(tr("Yayını Durdur", "Stop Stream"))
                                .font(FontId::new(13.5, FontFamily::Name("ui_semibold".into())))
                                .color(pal.crimson),
                        )
                        .fill(pal.crimson_wash)
                        .rounding(Rounding::same(10.0))
                        .min_size(Vec2::new(inner_w, 38.0));
                        if ui.add(stop_btn).clicked() {
                            self.phone_stream_active = false;
                            let eng = Arc::clone(&self.engine);
                            self.rt.spawn(async move {
                                eng.stop_phone_screen_share("user_stopped").await;
                            });
                        }
                    }

                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(tr("ÇÖZÜNÜRLÜK", "RESOLUTION"))
                            .font(FontId::new(10.5, FontFamily::Monospace))
                            .color(pal.ink_muted),
                    );
                    ui.add_space(6.0);
                    self.render_preset_selector(ui, false);

                    if let Some(ref msg) = self.screen_status_msg {
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(msg)
                                .font(FontId::new(12.5, FontFamily::Proportional))
                                .color(pal.ink_body),
                        );
                    }
                });
            });

        ui.add_space(14.0);

        // 2. Android navigation bar card
        Frame::none()
            .fill(pal.surface_elevated)
            .stroke(Stroke::new(1.2_f32, pal.border_whisper))
            .rounding(Rounding::same(16.0))
            .inner_margin(Margin::same(18.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(tr("ANDROİD GEZİNME", "ANDROID NAVIGATION"))
                            .font(FontId::new(11.5, FontFamily::Monospace))
                            .color(pal.ink_muted),
                    );
                    ui.add_space(10.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                        for (label, action) in [
                            (tr("Geri", "Back"), "nav_back"),
                            (tr("Ana Ekran", "Home"), "nav_home"),
                            (tr("Son Uygulamalar", "Recents"), "nav_recents"),
                        ] {
                            let nav_btn = egui::Button::new(
                                RichText::new(label)
                                    .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                                    .color(pal.ink_primary),
                            )
                            .fill(pal.surface_recessed)
                            .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                            .rounding(Rounding::same(10.0))
                            .min_size(Vec2::new(0.0, 34.0));
                            if ui.add(nav_btn).clicked() {
                                self.send_phone_input(RemoteInputEvent::phone_action(action));
                            }
                        }
                    });
                });
            });

        ui.add_space(14.0);

        // 2b. Volume & Power control card
        Frame::none()
            .fill(pal.surface_elevated)
            .stroke(Stroke::new(1.2_f32, pal.border_whisper))
            .rounding(Rounding::same(16.0))
            .inner_margin(Margin::same(18.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(tr("SES & GÜÇ", "VOLUME & POWER"))
                            .font(FontId::new(11.5, FontFamily::Monospace))
                            .color(pal.ink_muted),
                    );
                    ui.add_space(10.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                        for (label, action, is_power) in [
                            (tr("Ses -", "Vol -"), "vol_down", false),
                            (tr("Ses +", "Vol +"), "vol_up", false),
                            (tr("Telefonu Karart (%5)", "Dim Phone (5%)"), "screen_dim_toggle", false),
                            (tr("Ekranı Kilitle", "Lock Screen"), "screen_lock", false),
                            (tr("Ekranı Aç", "Wake Screen"), "screen_wake", false),
                            (tr("Güç / Kapat", "Power Menu"), "power_menu", true),
                        ] {
                            let btn = egui::Button::new(
                                RichText::new(label)
                                    .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                                    .color(if is_power {
                                        pal.crimson
                                    } else {
                                        pal.ink_primary
                                    }),
                            )
                            .fill(if is_power {
                                pal.crimson_wash
                            } else {
                                pal.surface_recessed
                            })
                            .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                            .rounding(Rounding::same(10.0))
                            .min_size(Vec2::new(0.0, 34.0));
                            if ui.add(btn).clicked() {
                                self.send_phone_input(RemoteInputEvent::phone_action(action));
                            }
                        }

                        let pc_dim_btn = egui::Button::new(
                            RichText::new(if self.pc_dimmed {
                                tr("PC Ekranını Aydınlat", "Restore PC Brightness")
                            } else {
                                tr("PC Ekranını Karart (%5)", "Dim PC Screen (5%)")
                            })
                            .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                            .color(if self.pc_dimmed {
                                pal.on_accent
                            } else {
                                pal.ink_primary
                            }),
                        )
                        .fill(if self.pc_dimmed {
                            pal.terracotta
                        } else {
                            pal.surface_recessed
                        })
                        .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                        .rounding(Rounding::same(10.0))
                        .min_size(Vec2::new(0.0, 34.0));
                        if ui.add(pc_dim_btn).clicked() {
                            self.toggle_pc_dim();
                        }
                    });
                });
            });

        ui.add_space(14.0);

        // 3. Remote keyboard input card
        Frame::none()
            .fill(pal.surface_elevated)
            .stroke(Stroke::new(1.2_f32, pal.border_whisper))
            .rounding(Rounding::same(16.0))
            .inner_margin(Margin::same(18.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(tr("TELEFONA METİN GÖNDER", "SEND TEXT TO PHONE"))
                            .font(FontId::new(11.5, FontFamily::Monospace))
                            .color(pal.ink_muted),
                    );
                    ui.add_space(10.0);
                    let edit = egui::TextEdit::singleline(&mut self.media_text_input)
                        .hint_text(tr(
                            "Telefona metin gönder...",
                            "Type text to send to phone...",
                        ))
                        .desired_width(inner_w);
                    let edit_resp = ui.add(edit);
                    let enter_pressed = edit_resp.lost_focus()
                        && ui.input(|i| i.key_pressed(egui::Key::Enter));

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let send_btn = egui::Button::new(
                            RichText::new(tr("Gönder", "Send"))
                                .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                                .color(pal.on_accent),
                        )
                        .fill(pal.terracotta)
                        .rounding(Rounding::same(8.0))
                        .min_size(Vec2::new(0.0, 34.0));
                        if (ui.add(send_btn).clicked() || enter_pressed)
                            && !self.media_text_input.is_empty()
                        {
                            let txt = std::mem::take(&mut self.media_text_input);
                            self.send_phone_input(RemoteInputEvent {
                                target: "phone".to_string(),
                                action: "key_text".to_string(),
                                x: None,
                                y: None,
                                x2: None,
                                y2: None,
                                duration_ms: None,
                                delta_y: None,
                                text: Some(txt),
                            });
                        }

                        let ret_btn = egui::Button::new(
                            RichText::new("Enter")
                                .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                                .color(pal.ink_primary),
                        )
                        .fill(pal.surface_recessed)
                        .rounding(Rounding::same(8.0))
                        .min_size(Vec2::new(0.0, 34.0));
                        if ui.add(ret_btn).clicked() {
                            self.send_phone_input(RemoteInputEvent {
                                target: "phone".to_string(),
                                action: "key_text".to_string(),
                                x: None,
                                y: None,
                                x2: None,
                                y2: None,
                                duration_ms: None,
                                delta_y: None,
                                text: Some("\n".to_string()),
                            });
                        }

                        let bs_btn = egui::Button::new(
                            RichText::new(tr("Sil", "Backspace"))
                                .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                                .color(pal.ink_primary),
                        )
                        .fill(pal.surface_recessed)
                        .rounding(Rounding::same(8.0))
                        .min_size(Vec2::new(0.0, 34.0));
                        if ui.add(bs_btn).clicked() {
                            self.send_phone_input(RemoteInputEvent {
                                target: "phone".to_string(),
                                action: "key_text".to_string(),
                                x: None,
                                y: None,
                                x2: None,
                                y2: None,
                                duration_ms: None,
                                delta_y: None,
                                text: Some("\x08".to_string()),
                            });
                        }
                    });
                });
            });
    }

    fn render_media_share_pc(&mut self, ui: &mut egui::Ui, avail_w: f32) {
        let pal = self.palette();
        let inner_w = (avail_w - 48.0).max(200.0);
        Frame::none()
            .fill(pal.surface_elevated)
            .stroke(Stroke::new(1.2_f32, pal.border_whisper))
            .rounding(Rounding::same(16.0))
            .inner_margin(Margin::same(24.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        if self.pc_stream_active {
                            status_pill(
                                ui,
                                tr("PC Yayını Aktif", "PC Stream Active"),
                                pal.emerald,
                                pal.emerald_wash,
                            );
                        } else {
                            status_pill(
                                ui,
                                tr("Paylaşıma Hazır", "Ready to Share"),
                                pal.ink_muted,
                                pal.surface_recessed,
                            );
                        }
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            if self.is_bt_only() {
                                status_pill(
                                    ui,
                                    "640p · 5–8 FPS · Bluetooth",
                                    pal.slate_ink,
                                    pal.slate_wash,
                                );
                            } else {
                                let p = self.quality_preset;
                                let codec_badge = format!(
                                    "{} · {} FPS",
                                    self.active_screen_codec,
                                    if self.active_screen_codec == "JPEG" {
                                        p.jpeg_fps()
                                    } else {
                                        p.fps()
                                    }
                                );
                                status_pill(
                                    ui,
                                    &codec_badge,
                                    if self.active_screen_codec.starts_with("H.264") {
                                        pal.emerald
                                    } else {
                                        pal.amber
                                    },
                                    if self.active_screen_codec.starts_with("H.264") {
                                        pal.emerald_wash
                                    } else {
                                        pal.amber_wash
                                    },
                                );
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new(format!(
                                        "{}px · {} kbps",
                                        p.pc_max_width(),
                                        p.bitrate_kbps()
                                    ))
                                    .font(FontId::new(12.0, FontFamily::Monospace))
                                    .color(pal.ink_muted),
                                );
                            }
                        });
                    });
                    ui.add_space(14.0);
                    ui.label(
                        RichText::new(tr(
                            "PC Ekranını Telefona Yansıt",
                            "Mirror PC Screen to Phone",
                        ))
                            .font(FontId::new(20.0, FontFamily::Name("display_bold".into())))
                            .color(pal.ink_primary),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(tr(
                            "Eşleşmiş telefonunuz canlı masaüstü görüntüsünü alabilir; dokunma, sağ tık, sürükleme ve klavye girişiyle bilgisayarı yönetebilir.",
                            "Your paired phone can view your live desktop and control your PC with touch, right-click, drag, and keyboard input.",
                        ))
                        .font(FontId::new(14.0, FontFamily::Proportional))
                        .color(pal.ink_body),
                    );
                    ui.add_space(14.0);
                    ui.label(
                        RichText::new(tr("ÇÖZÜNÜRLÜK", "RESOLUTION"))
                            .font(FontId::new(11.0, FontFamily::Monospace))
                            .color(pal.ink_muted),
                    );
                    ui.add_space(6.0);
                    self.render_preset_selector(ui, false);
                    ui.add_space(14.0);
                    let connected = !self.peers.is_empty();
                    let bt_only = self.is_bt_only();
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        if !self.pc_stream_active {
                            let share_lbl = if bt_only {
                                tr("Düşük Hızlı Önizleme Başlat", "Start Low-Speed Preview")
                            } else {
                                tr("PC Ekranını Paylaş", "Share PC Screen")
                            };
                            let btn = egui::Button::new(
                                RichText::new(share_lbl)
                                    .font(FontId::new(13.5, FontFamily::Name("ui_semibold".into())))
                                    .color(if connected && bt_only {
                                        pal.chip_active_fg
                                    } else {
                                        pal.on_accent
                                    }),
                            )
                            .fill(if !connected {
                                pal.ink_muted
                            } else if bt_only {
                                pal.slate_ink
                            } else {
                                pal.terracotta
                            })
                            .rounding(Rounding::same(10.0))
                            .min_size(Vec2::new(0.0, 40.0));
                            if ui.add_enabled(connected, btn).clicked() {
                                let eng = Arc::clone(&self.engine);
                                let preset = self.quality_preset;
                                self.rt.spawn(async move {
                                    if bt_only {
                                        eng.start_pc_screen_share(
                                            BT_MAX_VIDEO_FPS,
                                            640,
                                            62,
                                            BT_MAX_VIDEO_BITRATE_KBPS,
                                            Some("h264".to_string()),
                                            Some("bt_preview".to_string()),
                                        )
                                        .await;
                                    } else {
                                        eng.start_pc_screen_share(
                                            preset.fps(),
                                            preset.pc_max_width(),
                                            preset.quality(),
                                            preset.bitrate_kbps(),
                                            Some("h264".to_string()),
                                            Some(preset.preset_key().to_string()),
                                        )
                                        .await;
                                    }
                                });
                            }
                        } else {
                            let stop_btn = egui::Button::new(
                                RichText::new(tr("Paylaşımı Durdur", "Stop Sharing"))
                                    .font(FontId::new(13.5, FontFamily::Name("ui_semibold".into())))
                                    .color(pal.crimson),
                            )
                            .fill(pal.crimson_wash)
                            .rounding(Rounding::same(10.0))
                            .min_size(Vec2::new(0.0, 40.0));
                            if ui.add(stop_btn).clicked() {
                                let eng = Arc::clone(&self.engine);
                                self.rt.spawn(async move {
                                    eng.stop_pc_screen_share("user_stopped", true).await;
                                });
                            }
                        }

                        let dim_btn = egui::Button::new(
                            RichText::new(if self.pc_dimmed {
                                tr("PC Ekranını Aydınlat", "Restore PC Brightness")
                            } else {
                                tr("PC Ekranını Karart (%5)", "Dim PC Screen (5%)")
                            })
                            .font(FontId::new(13.0, FontFamily::Name("ui_semibold".into())))
                            .color(if self.pc_dimmed {
                                pal.on_accent
                            } else {
                                pal.ink_primary
                            }),
                        )
                        .fill(if self.pc_dimmed {
                            pal.terracotta
                        } else {
                            pal.surface_recessed
                        })
                        .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                        .rounding(Rounding::same(10.0))
                        .min_size(Vec2::new(0.0, 40.0));
                        if ui.add(dim_btn).clicked() {
                            self.toggle_pc_dim();
                        }
                    });
                    if !connected && !self.pc_stream_active {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(tr(
                                "Önce bir telefon bağlayın (USB, Wi-Fi, Uzaktan veya Bluetooth)",
                                "Connect a phone first (USB, Wi-Fi, Remote P2P, or Bluetooth)",
                            ))
                                .font(FontId::new(12.0, FontFamily::Proportional))
                                .color(pal.amber),
                        );
                    }
                    if let Some(ref msg) = self.screen_status_msg {
                        ui.add_space(12.0);
                        ui.label(
                            RichText::new(msg)
                                .font(FontId::new(12.5, FontFamily::Monospace))
                                .color(pal.ink_body),
                        );
                    }
                });
            });
    }

    fn render_media_second_display(&mut self, ui: &mut egui::Ui, avail_w: f32) {
        let pal = self.palette();
        if self.monitors.is_empty() && self.windows.is_empty() {
            self.refresh_display_targets();
        }
        let inner_w = (avail_w - 40.0).max(220.0);
        let has_second_monitor = self.monitors.len() >= 2;
        let connected = !self.peers.is_empty();

        // Active source summary for Hero Bar
        let src_prefix = tr("Aktif kaynak", "Active source");
        let active_source_summary = if self.second_display_use_window {
            self.selected_window_hwnd
                .and_then(|h| self.windows.iter().find(|w| w.hwnd == h))
                .or_else(|| self.windows.first())
                .map(|w| {
                    format!(
                        "{src_prefix}: {} ({}×{})",
                        truncate_chars(&w.title, 42),
                        w.rect.width,
                        w.rect.height
                    )
                })
                .unwrap_or_else(|| {
                    tr(
                        "Aktif kaynak: Açık pencere seçilmedi",
                        "Active source: No open window selected",
                    )
                    .to_string()
                })
        } else {
            self.selected_monitor_id
                .as_ref()
                .and_then(|id| self.monitors.iter().find(|m| &m.id == id))
                .or_else(|| self.monitors.iter().find(|m| !m.is_primary))
                .or_else(|| self.monitors.first())
                .map(|m| {
                    format!(
                        "{src_prefix}: {} ({}×{})",
                        m.label, m.rect.width, m.rect.height
                    )
                })
                .unwrap_or_else(|| {
                    tr(
                        "Aktif kaynak: Monitör algılanamadı",
                        "Active source: No monitor detected",
                    )
                    .to_string()
                })
        };

        // 1. Üst Hero Çubuğu (Pure Paper, tek durum + Wi-Fi adaptif rozet + codec/FPS + tek CTA)
        Frame::none()
            .fill(pal.surface_elevated)
            .stroke(Stroke::new(1.2_f32, pal.border_whisper))
            .rounding(Rounding::same(16.0))
            .inner_margin(Margin::same(20.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.vertical(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                        if self.second_display_active {
                            status_pill(
                                ui,
                                tr("2. Ekran Yayında", "2nd Display Live"),
                                pal.emerald,
                                pal.emerald_wash,
                            );
                        } else if has_second_monitor {
                            status_pill(
                                ui,
                                tr("2. Ekran Hazır", "2nd Display Ready"),
                                pal.emerald,
                                pal.emerald_wash,
                            );
                        } else {
                            status_pill(
                                ui,
                                tr("Pencere Modu Hazır", "Window Mode Ready"),
                                pal.amber,
                                pal.amber_wash,
                            );
                        }

                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            if self.is_bt_only() {
                                status_pill(
                                    ui,
                                    tr("Wi-Fi / USB Gerekli", "Wi-Fi / USB Required"),
                                    pal.slate_ink,
                                    pal.slate_wash,
                                );
                            } else {
                                let p = self.quality_preset;
                                let show_fps = if self.active_screen_codec == "JPEG" {
                                    p.jpeg_fps()
                                } else {
                                    p.fps()
                                };
                                let codec_badge = if let Some(kbps) = self.live_bitrate_kbps {
                                    if self.second_display_active
                                        && self.active_screen_codec.starts_with("H.264")
                                    {
                                        format!(
                                            "{} · {} FPS · {:.1} Mbps",
                                            self.active_screen_codec,
                                            show_fps,
                                            (kbps as f32) / 1000.0
                                        )
                                    } else {
                                        format!("{} · {} FPS", self.active_screen_codec, show_fps)
                                    }
                                } else {
                                    format!("{} · {} FPS", self.active_screen_codec, show_fps)
                                };
                                status_pill(
                                    ui,
                                    &codec_badge,
                                    if self.active_screen_codec.starts_with("H.264") {
                                        pal.emerald
                                    } else {
                                        pal.amber
                                    },
                                    if self.active_screen_codec.starts_with("H.264") {
                                        pal.emerald_wash
                                    } else {
                                        pal.amber_wash
                                    },
                                );
                            }
                        });
                    });

                    let bt_only = self.is_bt_only();
                    ui.add_space(12.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(12.0, 10.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(tr("2. Ekran Modu", "2nd Display Mode"))
                                    .font(FontId::new(20.0, FontFamily::Name("display_bold".into())))
                                    .color(pal.ink_primary),
                            );
                            ui.add_space(3.0);
                            ui.label(
                                RichText::new(&active_source_summary)
                                    .font(FontId::new(13.5, FontFamily::Proportional))
                                    .color(pal.ink_body),
                            );
                        });

                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            if !self.second_display_active {
                                let can_start = connected && !bt_only;
                                let start_btn = egui::Button::new(
                                    RichText::new(tr("2. Ekranı Başlat", "Start 2nd Display"))
                                        .font(FontId::new(
                                            13.5,
                                            FontFamily::Name("ui_semibold".into()),
                                        ))
                                        .color(if bt_only { pal.ink_muted } else { pal.on_accent }),
                                )
                                .fill(if bt_only {
                                    pal.surface_recessed
                                } else if connected {
                                    pal.terracotta
                                } else {
                                    pal.ink_muted
                                })
                                .stroke(if bt_only {
                                    Stroke::new(1.0_f32, pal.border_whisper)
                                } else {
                                    Stroke::NONE
                                })
                                .rounding(Rounding::same(10.0))
                                .min_size(Vec2::new(152.0, 40.0));
                                if ui.add_enabled(can_start, start_btn).clicked() {
                                    self.start_selected_second_display();
                                }
                            } else {
                                let stop_btn = egui::Button::new(
                                    RichText::new(tr("2. Ekranı Durdur", "Stop 2nd Display"))
                                        .font(FontId::new(
                                            13.5,
                                            FontFamily::Name("ui_semibold".into()),
                                        ))
                                        .color(pal.crimson),
                                )
                                .fill(pal.crimson_wash)
                                .rounding(Rounding::same(10.0))
                                .min_size(Vec2::new(152.0, 40.0));
                                if ui.add(stop_btn).clicked() {
                                    let eng = Arc::clone(&self.engine);
                                    self.rt.spawn(async move {
                                        eng.stop_pc_screen_share("user_stopped", true).await;
                                    });
                                }
                            }
                        });
                    });
                    if bt_only && !self.second_display_active {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(tr(
                                "Ev Wi-Fi veya USB bağlandığında otomatik etkinleşir.",
                                "Automatically enabled when connected via Home Wi-Fi or USB.",
                            ))
                                .font(FontId::new(12.0, FontFamily::Proportional))
                                .color(pal.slate_ink),
                        );
                    } else if !connected && !self.second_display_active {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(tr(
                                "Önce bir telefon bağlayın (USB, Wi-Fi, Uzaktan veya Bluetooth)",
                                "Connect a phone first (USB, Wi-Fi, Remote P2P, or Bluetooth)",
                            ))
                                .font(FontId::new(12.0, FontFamily::Proportional))
                                .color(pal.amber),
                        );
                    }
                });
            });

        ui.add_space(14.0);

        // 2. Tekli Kaynak Sekmesi + Görsel Kart Izgarası
        Frame::none()
            .fill(pal.surface_elevated)
            .stroke(Stroke::new(1.2_f32, pal.border_whisper))
            .rounding(Rounding::same(16.0))
            .inner_margin(Margin::same(20.0))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.vertical(|ui| {
                    // Üst kontroller satırı: Sol segmente kaynak sekmesi + Sağ kompakt kalite hapları
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(10.0, 8.0);
                        Frame::none()
                            .fill(pal.surface_recessed)
                            .rounding(Rounding::same(10.0))
                            .inner_margin(Margin::same(4.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    let mon_tab = egui::Button::new(
                                        RichText::new(tr(
                                            "Monitör / 2. Ekran",
                                            "Monitor / 2nd Display",
                                        ))
                                            .font(FontId::new(
                                                12.5,
                                                FontFamily::Name("ui_semibold".into()),
                                            ))
                                            .color(if !self.second_display_use_window {
                                                pal.chip_active_fg
                                            } else {
                                                pal.ink_body
                                            }),
                                    )
                                    .fill(if !self.second_display_use_window {
                                        pal.chip_active_bg
                                    } else {
                                        Color32::TRANSPARENT
                                    })
                                    .rounding(Rounding::same(8.0))
                                    .min_size(Vec2::new(0.0, 30.0));
                                    if ui.add(mon_tab).clicked() {
                                        self.second_display_use_window = false;
                                    }

                                    let win_tab = egui::Button::new(
                                        RichText::new(tr(
                                            "Uygulama Penceresi",
                                            "Application Window",
                                        ))
                                            .font(FontId::new(
                                                12.5,
                                                FontFamily::Name("ui_semibold".into()),
                                            ))
                                            .color(if self.second_display_use_window {
                                                pal.chip_active_fg
                                            } else {
                                                pal.ink_body
                                            }),
                                    )
                                    .fill(if self.second_display_use_window {
                                        pal.chip_active_bg
                                    } else {
                                        Color32::TRANSPARENT
                                    })
                                    .rounding(Rounding::same(8.0))
                                    .min_size(Vec2::new(0.0, 30.0));
                                    if ui.add(win_tab).clicked() {
                                        self.second_display_use_window = true;
                                    }
                                });
                            });

                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            self.render_preset_selector(ui, false);
                        });
                    });

                    ui.add_space(14.0);

                    // Koşullu tek içerik bölgesi (yalnızca seçili sekme gösterilir)
                    if !self.second_display_use_window {
                        let gap = 12.0;
                        let cols = if inner_w >= 540.0 { 2usize } else { 1usize };
                        let card_w = ((inner_w - gap * ((cols - 1) as f32)) / cols as f32)
                            .floor()
                            .max(180.0);
                        let mut switch_now = false;
                        let monitors = self.monitors.clone();
                        for row in monitors.chunks(cols) {
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for mon in row {
                                    let selected =
                                        self.selected_monitor_id.as_deref() == Some(mon.id.as_str());
                                    let card_resp = Frame::none()
                                        .fill(if selected {
                                            pal.terracotta_wash
                                        } else {
                                            pal.surface_muted
                                        })
                                        .stroke(Stroke::new(
                                            if selected { 1.5 } else { 1.0_f32 },
                                            if selected {
                                                pal.terracotta
                                            } else {
                                                pal.border_whisper
                                            },
                                        ))
                                        .rounding(Rounding::same(12.0))
                                        .inner_margin(Margin::same(14.0))
                                        .show(ui, |ui| {
                                            ui.set_width((card_w - 28.0).max(120.0));
                                            ui.vertical(|ui| {
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        RichText::new(&mon.label)
                                                            .font(FontId::new(
                                                                13.5,
                                                                FontFamily::Name(
                                                                    "ui_semibold".into(),
                                                                ),
                                                            ))
                                                            .color(pal.ink_primary),
                                                    );
                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(Align::Center),
                                                        |ui| {
                                                            status_pill(
                                                                ui,
                                                                if mon.is_primary {
                                                                    tr("Birincil", "Primary")
                                                                } else {
                                                                    tr("Uzatılmış", "Extended")
                                                                },
                                                                if mon.is_primary {
                                                                    pal.ink_muted
                                                                } else {
                                                                    pal.emerald
                                                                },
                                                                if mon.is_primary {
                                                                    pal.surface_recessed
                                                                } else {
                                                                    pal.emerald_wash
                                                                },
                                                            );
                                                        },
                                                    );
                                                });
                                                ui.add_space(6.0);
                                                ui.label(
                                                    RichText::new(format!(
                                                        "{}×{}",
                                                        mon.rect.width, mon.rect.height
                                                    ))
                                                    .font(FontId::new(12.0, FontFamily::Monospace))
                                                    .color(pal.ink_body),
                                                );
                                            });
                                        })
                                        .response
                                        .interact(Sense::click());
                                    if card_resp.clicked() {
                                        self.selected_monitor_id = Some(mon.id.clone());
                                        if !mon.is_primary && !monitors_are_extended(&self.monitors) {
                                            switch_display_extend();
                                            self.pending_monitors_refresh_at =
                                                Some(Instant::now() + Duration::from_millis(900));
                                            self.toast = Some((
                                                true,
                                                tr(
                                                    "2. Ekran seçildi — Windows Uzat modu etkinleştirildi",
                                                    "2nd Display selected — Windows Extend mode enabled",
                                                )
                                                .to_string(),
                                                Instant::now(),
                                            ));
                                        }
                                        if self.second_display_active {
                                            switch_now = true;
                                        }
                                    }
                                }
                            });
                            ui.add_space(10.0);
                        }
                        if switch_now {
                            self.start_selected_second_display();
                        }
                        if !has_second_monitor {
                            Frame::none()
                                .fill(pal.surface_recessed)
                                .rounding(Rounding::same(10.0))
                                .inner_margin(Margin::same(12.0))
                                .show(ui, |ui| {
                                    ui.set_width((inner_w - 24.0).max(160.0));
                                    ui.label(
                                        RichText::new(tr(
                                            "Şu an tek ekran aktif (Yalnızca Bilgisayar Ekranı). '2. Ekranı Başlat' dediğinizde Windows otomatik Uzat moduna geçer; yayını kapattığınızda ise otomatik olarak yalnızca bilgisayar ekranına döner.",
                                            "Only one display is currently active (PC Screen Only). Clicking 'Start 2nd Display' automatically switches Windows to Extend mode, and stopping the stream restores PC Screen Only.",
                                        ))
                                        .font(FontId::new(12.5, FontFamily::Proportional))
                                        .color(pal.ink_body),
                                    );
                                });
                        }
                    } else {
                        // Uygulama Penceresi sekmesi
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(tr(
                                    "Yakalanabilir Pencereler (Odak Çalmadan)",
                                    "Capturable Windows (Without Stealing Focus)",
                                ))
                                    .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                                    .color(pal.ink_body),
                            );
                            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                let picker_btn = egui::Button::new(
                                    RichText::new(tr("Win+Tab Seçici", "Win+Tab Picker"))
                                        .font(FontId::new(
                                            12.5,
                                            FontFamily::Name("ui_semibold".into()),
                                        ))
                                        .color(pal.chip_active_fg),
                                )
                                .fill(pal.chip_active_bg)
                                .rounding(Rounding::same(8.0))
                                .min_size(Vec2::new(0.0, 32.0));
                                if ui.add(picker_btn).clicked() {
                                    self.open_window_picker(ui.ctx());
                                }

                                let ref_btn = egui::Button::new(
                                    RichText::new(tr("Listeyi Yenile", "Refresh List"))
                                        .font(FontId::new(
                                            12.5,
                                            FontFamily::Name("ui_semibold".into()),
                                        ))
                                        .color(pal.ink_primary),
                                )
                                .fill(pal.surface_recessed)
                                .rounding(Rounding::same(8.0))
                                .min_size(Vec2::new(0.0, 32.0));
                                if ui.add(ref_btn).clicked() {
                                    self.refresh_display_targets();
                                }
                            });
                        });
                        ui.add_space(10.0);

                        if self.windows.is_empty() {
                            ui.label(
                                RichText::new(tr(
                                    "Yakalanabilir açık pencere bulunamadı. Listeyi Yenile'ye basın.",
                                    "No capturable open windows found. Click Refresh List.",
                                ))
                                .font(FontId::new(13.0, FontFamily::Proportional))
                                .color(pal.ink_muted),
                            );
                        } else {
                            let gap = 12.0;
                            let cols = if inner_w >= 820.0 {
                                3usize
                            } else if inner_w >= 480.0 {
                                2usize
                            } else {
                                1usize
                            };
                            let card_w = ((inner_w - gap * ((cols - 1) as f32)) / cols as f32)
                                .floor()
                                .max(160.0);
                            let mut switch_win_now = false;
                            let wins = self.windows.clone();
                            egui::ScrollArea::vertical()
                                .id_salt("second_display_windows_grid")
                                .max_height(260.0)
                                .show(ui, |ui| {
                                    for row in wins.chunks(cols) {
                                        ui.horizontal_top(|ui| {
                                            ui.spacing_mut().item_spacing.x = gap;
                                            for win in row {
                                                let selected =
                                                    self.selected_window_hwnd == Some(win.hwnd);
                                                let card_resp = Frame::none()
                                                    .fill(if selected {
                                                        pal.terracotta_wash
                                                    } else {
                                                        pal.surface_muted
                                                    })
                                                    .stroke(Stroke::new(
                                                        if selected { 1.5 } else { 1.0_f32 },
                                                        if selected {
                                                            pal.terracotta
                                                        } else {
                                                            pal.border_whisper
                                                        },
                                                    ))
                                                    .rounding(Rounding::same(12.0))
                                                    .inner_margin(Margin::same(12.0))
                                                    .show(ui, |ui| {
                                                        ui.set_width((card_w - 24.0).max(110.0));
                                                        ui.vertical(|ui| {
                                                            ui.label(
                                                                RichText::new(truncate_chars(
                                                                    &win.title, 28,
                                                                ))
                                                                .font(FontId::new(
                                                                    13.0,
                                                                    FontFamily::Name(
                                                                        "ui_semibold".into(),
                                                                    ),
                                                                ))
                                                                .color(pal.ink_primary),
                                                            );
                                                            ui.add_space(4.0);
                                                            ui.horizontal(|ui| {
                                                                ui.label(
                                                                    RichText::new(format!(
                                                                        "{}×{}",
                                                                        win.rect.width,
                                                                        win.rect.height
                                                                    ))
                                                                    .font(FontId::new(
                                                                        11.5,
                                                                        FontFamily::Monospace,
                                                                    ))
                                                                    .color(pal.ink_muted),
                                                                );
                                                                if win.is_minimized {
                                                                    ui.add_space(6.0);
                                                                    status_pill(
                                                                        ui,
                                                                        tr("Simge", "Min"),
                                                                        pal.amber,
                                                                        pal.amber_wash,
                                                                    );
                                                                }
                                                            });
                                                        });
                                                    })
                                                    .response
                                                    .interact(Sense::click());
                                                if card_resp.clicked() {
                                                    self.selected_window_hwnd = Some(win.hwnd);
                                                    if self.second_display_active {
                                                        switch_win_now = true;
                                                    }
                                                }
                                            }
                                        });
                                        ui.add_space(10.0);
                                    }
                                });
                            if switch_win_now {
                                self.start_selected_second_display();
                            }
                        }
                    }
                });
            });

        ui.add_space(12.0);

        // 3. Varsayılan Kapalı "Gelişmiş & Sürücü" Açılır Bölümü
        let adv_btn = egui::Button::new(
            RichText::new(if self.settings_tools_open {
                tr("v Gelişmiş & Sürücü", "v Advanced & Driver")
            } else {
                tr("> Gelişmiş & Sürücü", "> Advanced & Driver")
            })
            .font(FontId::new(13.0, FontFamily::Name("ui_semibold".into())))
            .color(pal.ink_primary),
        )
        .fill(if self.settings_tools_open {
            pal.surface_recessed
        } else {
            pal.surface_muted
        })
        .stroke(Stroke::new(1.0_f32, pal.border_whisper))
        .rounding(Rounding::same(12.0))
        .min_size(Vec2::new(inner_w, 38.0));
        if ui.add(adv_btn).clicked() {
            self.settings_tools_open = !self.settings_tools_open;
        }

        if self.settings_tools_open {
            ui.add_space(8.0);
            Frame::none()
                .fill(pal.surface_elevated)
                .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                .rounding(Rounding::same(12.0))
                .inner_margin(Margin::same(16.0))
                .show(ui, |ui| {
                    ui.set_width(inner_w);
                    ui.vertical(|ui| {
                        // Satır 1: Sanal Ekran Sürücüsü (MttVDD)
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                            let install_btn = egui::Button::new(
                                RichText::new(tr(
                                    "Sanal Ekran Kur (MttVDD)",
                                    "Install Virtual Display (MttVDD)",
                                ))
                                    .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                                    .color(pal.chip_active_fg),
                            )
                            .fill(pal.chip_active_bg)
                            .rounding(Rounding::same(8.0))
                            .min_size(Vec2::new(0.0, 34.0));
                            if ui.add(install_btn).clicked() {
                                launch_virtual_display_driver_install();
                                self.toast = Some((
                                    true,
                                    tr(
                                        "Sanal ekran sürücüsü kurulumu için PowerShell açıldı",
                                        "PowerShell opened for virtual display driver installation",
                                    )
                                    .to_string(),
                                    Instant::now(),
                                ));
                            }

                            let already_extended = monitors_are_extended(&self.monitors);
                            let extend_btn = egui::Button::new(
                                RichText::new(if already_extended {
                                    tr(
                                        "Uzat Modu Etkin (Yeniden Uygula)",
                                        "Extend Mode Active (Re-apply)",
                                    )
                                } else {
                                    tr("Uzat Moduna Geç", "Switch to Extend Mode")
                                })
                                .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                                .color(if already_extended {
                                    pal.emerald
                                } else {
                                    pal.ink_primary
                                }),
                            )
                            .fill(if already_extended {
                                pal.emerald_wash
                            } else {
                                pal.surface_recessed
                            })
                            .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                            .rounding(Rounding::same(8.0))
                            .min_size(Vec2::new(0.0, 34.0));
                            if ui.add(extend_btn).clicked() {
                                switch_display_extend();
                                self.pending_monitors_refresh_at =
                                    Some(Instant::now() + Duration::from_millis(900));
                            }

                            let disp_btn = egui::Button::new(
                                RichText::new(tr(
                                    "Windows Ekran Ayarları",
                                    "Windows Display Settings",
                                ))
                                    .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                                    .color(pal.ink_primary),
                            )
                            .fill(pal.surface_recessed)
                            .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                            .rounding(Rounding::same(8.0))
                            .min_size(Vec2::new(0.0, 34.0));
                            if ui.add(disp_btn).clicked() {
                                open_windows_display_settings();
                            }

                            let ref_btn = egui::Button::new(
                                RichText::new(tr("Monitörleri Yenile", "Refresh Monitors"))
                                    .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                                    .color(pal.ink_primary),
                            )
                            .fill(pal.surface_recessed)
                            .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                            .rounding(Rounding::same(8.0))
                            .min_size(Vec2::new(0.0, 34.0));
                            if ui.add(ref_btn).clicked() {
                                self.refresh_display_targets();
                            }
                        });

                        // Satır 2: Monitör Çözünürlük Önayarları
                        if let Some(sel_mon) = self
                            .selected_monitor_id
                            .as_ref()
                            .and_then(|id| self.monitors.iter().find(|m| &m.id == id))
                            .or_else(|| self.monitors.iter().find(|m| !m.is_primary))
                            .or_else(|| self.monitors.first())
                            .cloned()
                        {
                            ui.add_space(10.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                                let res_lbl = if is_en() {
                                    format!(
                                        "Monitor Resolution ({}×{}):",
                                        sel_mon.rect.width, sel_mon.rect.height
                                    )
                                } else {
                                    format!(
                                        "Monitör Çözünürlüğü ({}×{}):",
                                        sel_mon.rect.width, sel_mon.rect.height
                                    )
                                };
                                ui.label(
                                    RichText::new(res_lbl)
                                        .font(FontId::new(12.0, FontFamily::Monospace))
                                        .color(pal.ink_body),
                                );
                                for (rw, rh) in [(1920u32, 1080u32), (1600, 900), (1280, 720)] {
                                    let is_cur = sel_mon.rect.width as u32 == rw
                                        && sel_mon.rect.height as u32 == rh;
                                    let rbtn = egui::Button::new(
                                        RichText::new(format!("{rw}×{rh}"))
                                            .font(FontId::new(
                                                12.0,
                                                FontFamily::Name("ui_semibold".into()),
                                            ))
                                            .color(if is_cur { pal.on_accent } else { pal.ink_primary }),
                                    )
                                    .fill(if is_cur { pal.emerald } else { pal.surface_recessed })
                                    .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                                    .rounding(Rounding::same(8.0))
                                    .min_size(Vec2::new(0.0, 30.0));
                                    if ui.add(rbtn).clicked() {
                                        match set_monitor_resolution(&sel_mon.device_name, rw, rh, 60)
                                        {
                                            Ok(()) => {
                                                self.refresh_display_targets();
                                                self.selected_monitor_id = Some(sel_mon.id.clone());
                                                if self.second_display_active
                                                    && !self.second_display_use_window
                                                {
                                                    self.start_selected_second_display();
                                                }
                                                self.toast = Some((
                                                    true,
                                                    if is_en() {
                                                        format!("Monitor resolution set to {rw}×{rh}")
                                                    } else {
                                                        format!(
                                                            "Monitör çözünürlüğü {rw}×{rh} olarak ayarlandı"
                                                        )
                                                    },
                                                    Instant::now(),
                                                ));
                                            }
                                            Err(e) => {
                                                self.toast = Some((false, e, Instant::now()));
                                            }
                                        }
                                    }
                                }
                            });
                        }

                        // Satır 3: Pencere Etkileşim & Ekran Sınırı Seçenekleri
                        ui.add_space(10.0);
                        let mut focus_return_cb = self.window_focus_and_return;
                        if ui
                            .checkbox(
                                &mut focus_return_cb,
                                RichText::new(tr(
                                    "Odaklanıp Tıkla & Geri Dön (Opera/Chrome)",
                                    "Focus, Click & Return (Opera/Chrome)",
                                ))
                                    .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                                    .color(pal.ink_primary),
                            )
                            .changed()
                        {
                            self.window_focus_and_return = focus_return_cb;
                            self.engine.set_window_focus_and_return(focus_return_cb);
                        }

                        ui.add_space(6.0);
                        let mut smooth_edge_cb = self.smooth_edge_cross;
                        if ui
                            .checkbox(
                                &mut smooth_edge_cb,
                                RichText::new(tr(
                                    "Ekran Sınırı Takılmasını Kaldır (Akıcı Pencere Taşıma)",
                                    "Remove Screen Edge Snapping (Smooth Window Dragging)",
                                ))
                                .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                                .color(pal.ink_primary),
                            )
                            .changed()
                            && set_smooth_edge_auto_enabled(smooth_edge_cb)
                        {
                            self.smooth_edge_cross = smooth_edge_cb;
                            self.toast = Some((
                                true,
                                if smooth_edge_cb {
                                    tr(
                                        "Ekran kenarı takılması kapatıldı — pencereler sınırdan akıcı geçer",
                                        "Screen edge snapping disabled — windows glide smoothly across displays",
                                    )
                                    .to_string()
                                } else {
                                    tr(
                                        "Windows kenar yapışma ayarı eski haline döndürüldü",
                                        "Windows edge snapping setting restored",
                                    )
                                    .to_string()
                                },
                                Instant::now(),
                            ));
                        }
                        ui.label(
                            RichText::new(tr(
                                "Ekranlar uzatılmışken uygulama açılışında ve 2. Ekran (Uzat) açıkken Windows kenar yapışması otomatik devre dışı kalır; seçenek kapatıldığında veya uygulama kapandığında eski haline döner. Boyut sıçraması olursa iki ekran ölçeğini (%100) eşitleyin.",
                                "When displays are extended, Windows edge snapping is automatically disabled on launch and while 2nd Display (Extend) is active; it is restored when turned off or when the app closes. If window sizes jump, match both displays' scaling (100%).",
                            ))
                            .font(FontId::new(11.5, FontFamily::Proportional))
                            .color(pal.ink_muted),
                        );

                        ui.add_space(14.0);
                        self.render_system_service_card(ui, (inner_w - 32.0).max(200.0));
                    });
                });
        }
    }

    fn render_system_service_card(&mut self, ui: &mut egui::Ui, width: f32) {
        let pal = self.palette();
        if self.last_service_check.elapsed() >= Duration::from_secs(2) {
            self.service_status = query_service_status_safe();
            self.last_service_check = Instant::now();
        }
        let st = self.service_status;
        let (pill_fg, pill_bg, badge_txt) = match st {
            ServiceInstallStatus::Running => (
                pal.emerald,
                pal.emerald_wash,
                tr("Kurulu ve Çalışıyor", "Installed & Running"),
            ),
            ServiceInstallStatus::Stopped => (
                pal.amber,
                pal.amber_wash,
                tr("Kurulu (Durduruldu)", "Installed (Stopped)"),
            ),
            ServiceInstallStatus::NotInstalled => (
                pal.ink_muted,
                pal.surface_recessed,
                tr("Kurulu Değil", "Not Installed"),
            ),
        };
        Frame::none()
            .fill(pal.surface_muted)
            .stroke(Stroke::new(1.0_f32, pal.border_whisper))
            .rounding(Rounding::same(14.0))
            .inner_margin(Margin::same(16.0))
            .show(ui, |ui| {
                ui.set_width((width - 32.0).max(160.0));
                ui.vertical(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(10.0, 6.0);
                        ui.label(
                            RichText::new(tr(
                                "Sistem Servisi (UAC & Kilit Ekranı)",
                                "System Service (UAC & Lock Screen)",
                            ))
                                .font(FontId::new(14.0, FontFamily::Name("display_bold".into())))
                                .color(pal.ink_primary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            status_pill(ui, badge_txt, pill_fg, pill_bg);
                        });
                    });
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(tr(
                            "Yönetici onay pencereleri ve kilit ekranında kontrolü korur",
                            "Keeps control active on UAC prompts and the Windows lock screen",
                        ))
                        .font(FontId::new(12.0, FontFamily::Proportional))
                        .color(pal.ink_muted),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if !st.is_installed() {
                            let install_btn = egui::Button::new(
                                RichText::new(tr("Servisi Kur", "Install Service"))
                                    .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                                    .color(pal.on_accent),
                            )
                            .fill(pal.terracotta)
                            .stroke(Stroke::NONE)
                            .rounding(Rounding::same(10.0))
                            .min_size(Vec2::new(0.0, 34.0));
                            if ui.add(install_btn).clicked() {
                                let dir_opt = (!self.data_dir.as_os_str().is_empty())
                                    .then_some(self.data_dir.as_path());
                                match launch_elevated_service_action(true, dir_opt) {
                                    Ok(()) => {
                                        self.last_service_check =
                                            Instant::now() - Duration::from_secs(2);
                                        self.toast = Some((
                                            true,
                                            tr(
                                                "Sistem servisi kurulumu başlatıldı",
                                                "System service installation started",
                                            )
                                            .to_string(),
                                            Instant::now(),
                                        ));
                                    }
                                    Err(e) => {
                                        self.toast = Some((false, e, Instant::now()));
                                    }
                                }
                            }
                        } else {
                            let uninstall_btn = egui::Button::new(
                                RichText::new(tr("Servisi Kaldır", "Uninstall Service"))
                                    .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                                    .color(pal.crimson),
                            )
                            .fill(pal.crimson_wash)
                            .stroke(Stroke::new(
                                1.0_f32,
                                pal.crimson_border,
                            ))
                            .rounding(Rounding::same(10.0))
                            .min_size(Vec2::new(0.0, 34.0));
                            if ui.add(uninstall_btn).clicked() {
                                match launch_elevated_service_action(false, None) {
                                    Ok(()) => {
                                        self.last_service_check =
                                            Instant::now() - Duration::from_secs(2);
                                        self.toast = Some((
                                            true,
                                            tr(
                                                "Sistem servisi kaldırılıyor",
                                                "Uninstalling system service",
                                            )
                                            .to_string(),
                                            Instant::now(),
                                        ));
                                    }
                                    Err(e) => {
                                        self.toast = Some((false, e, Instant::now()));
                                    }
                                }
                            }
                        }

                        let refresh_btn = egui::Button::new(
                            RichText::new(tr("Durumu Yenile", "Refresh Status"))
                                .font(FontId::new(12.0, FontFamily::Name("ui_semibold".into())))
                                .color(pal.ink_primary),
                        )
                        .fill(pal.surface_recessed)
                        .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                        .rounding(Rounding::same(10.0))
                        .min_size(Vec2::new(0.0, 34.0));
                        if ui.add(refresh_btn).clicked() {
                            self.service_status = query_service_status_safe();
                            self.last_service_check = Instant::now();
                        }
                    });
                });
            });
    }

    fn render_window_picker_modal(&mut self, ctx: &egui::Context) {
        let pal = self.palette();
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.window_picker_open = false;
            return;
        }
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("window_picker_backdrop"))
            .fixed_pos(screen.min)
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                ui.painter().rect_filled(
                    screen,
                    Rounding::ZERO,
                    pal.window_picker_backdrop,
                );
            });

        let modal_w = (screen.width() * 0.92).max(320.0);
        let modal_h = (screen.height() * 0.88).max(320.0);

        egui::Window::new("window_picker_modal")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .fixed_size(Vec2::new(modal_w, modal_h))
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(
                Frame::none()
                    .fill(pal.canvas_bg)
                    .stroke(Stroke::new(1.5_f32, pal.border_whisper))
                    .rounding(Rounding::same(16.0))
                    .inner_margin(Margin::same(22.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(tr("Win+Tab Pencere Seç", "Win+Tab Window Picker"))
                            .font(FontId::new(18.0, FontFamily::Name("display_bold".into())))
                            .color(pal.ink_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let close_btn = egui::Button::new(
                            RichText::new(tr("× Kapat", "× Close"))
                                .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                                .color(pal.ink_primary),
                        )
                        .fill(pal.surface_recessed)
                        .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                        .rounding(Rounding::same(8.0))
                        .min_size(Vec2::new(0.0, 32.0));
                        if ui.add(close_btn).clicked() {
                            self.window_picker_open = false;
                        }

                        let ref_btn = egui::Button::new(
                            RichText::new(tr("Yenile", "Refresh"))
                                .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                                .color(pal.on_accent),
                        )
                        .fill(pal.terracotta)
                        .rounding(Rounding::same(8.0))
                        .min_size(Vec2::new(0.0, 32.0));
                        if ui.add(ref_btn).clicked() {
                            self.refresh_window_picker_thumbs(ctx);
                        }
                    });
                });

                ui.add_space(6.0);
                ui.label(
                    RichText::new(tr(
                        "Bir pencere kartına tıkladığınızda 2. Ekran yayını doğrudan o uygulamaya başlar (arkada kalsa bile canlı akar).",
                        "Clicking a window card immediately starts streaming that app to 2nd Display (stays live even in the background).",
                    ))
                    .font(FontId::new(12.5, FontFamily::Proportional))
                    .color(pal.ink_body),
                );
                ui.add_space(12.0);

                if self.window_picker_loading && self.window_thumbs.is_empty() {
                    ui.centered_and_justified(|ui| {
                        ui.label(
                            RichText::new(tr(
                                "Pencere önizlemeleri yakalanıyor...",
                                "Capturing window previews...",
                            ))
                                .font(FontId::new(14.0, FontFamily::Proportional))
                                .color(pal.ink_muted),
                        );
                    });
                    return;
                }

                if self.window_thumbs.is_empty() {
                    ui.centered_and_justified(|ui| {
                        ui.label(
                            RichText::new(tr(
                                "Yakalanabilir açık pencere bulunamadı.",
                                "No capturable open windows found.",
                            ))
                                .font(FontId::new(14.0, FontFamily::Proportional))
                                .color(pal.ink_muted),
                        );
                    });
                    return;
                }

                let gap = 14.0;
                let inner_w = (ui.available_width() - 8.0).max(260.0);
                let cols = ((inner_w / 260.0).floor() as usize).clamp(2, 4);
                let card_w = ((inner_w - gap * ((cols - 1) as f32)) / cols as f32).floor();
                let mut picked_win: Option<WindowInfo> = None;

                egui::ScrollArea::vertical()
                    .id_salt("window_picker_grid_scroll")
                    .show(ui, |ui| {
                        for row_chunk in self.window_thumbs.chunks(cols) {
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for (win, tex) in row_chunk {
                                    let is_selected = self.selected_window_hwnd == Some(win.hwnd);
                                    let border_col = if is_selected {
                                        pal.terracotta
                                    } else {
                                        pal.border_whisper
                                    };
                                    let card_resp = Frame::none()
                                        .fill(pal.surface_elevated)
                                        .stroke(Stroke::new(
                                            if is_selected { 2.0 } else { 1.0_f32 },
                                            border_col,
                                        ))
                                        .rounding(Rounding::same(16.0))
                                        .inner_margin(Margin::same(12.0))
                                        .show(ui, |ui| {
                                            let cw = (card_w - 24.0).max(140.0);
                                            ui.set_width(cw);
                                            ui.vertical(|ui| {
                                                let tex_sz = tex.size_vec2();
                                                let aspect = if tex_sz.y > 0.0 {
                                                    tex_sz.x / tex_sz.y
                                                } else {
                                                    16.0 / 9.0
                                                };
                                                let max_th = 148.0f32;
                                                let mut dw = cw;
                                                let mut dh = dw / aspect;
                                                if dh > max_th {
                                                    dh = max_th;
                                                    dw = dh * aspect;
                                                }
                                                Frame::none()
                                                    .fill(pal.stage_dark)
                                                    .rounding(Rounding::same(10.0))
                                                    .inner_margin(Margin::same(4.0))
                                                    .show(ui, |ui| {
                                                        ui.set_min_size(Vec2::new(cw - 8.0, max_th));
                                                        ui.centered_and_justified(|ui| {
                                                            ui.image((
                                                                tex.id(),
                                                                Vec2::new(dw.max(32.0), dh.max(32.0)),
                                                            ));
                                                        });
                                                    });
                                                ui.add_space(8.0);
                                                ui.label(
                                                    RichText::new(truncate_chars(&win.title, 34))
                                                        .font(FontId::new(
                                                            13.0,
                                                            FontFamily::Name("ui_semibold".into()),
                                                        ))
                                                        .color(pal.ink_primary),
                                                );
                                                ui.add_space(2.0);
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "{}×{}",
                                                            win.rect.width, win.rect.height
                                                        ))
                                                        .font(FontId::new(
                                                            11.0,
                                                            FontFamily::Monospace,
                                                        ))
                                                        .color(pal.ink_muted),
                                                    );
                                                    if win.is_minimized {
                                                        ui.add_space(6.0);
                                                        status_pill(
                                                            ui,
                                                            tr("Simge Durumunda", "Minimized"),
                                                            pal.amber,
                                                            pal.amber_wash,
                                                        );
                                                    }
                                                });
                                            });
                                        })
                                        .response
                                        .interact(Sense::click());

                                    if card_resp.hovered() {
                                        ui.painter().rect_stroke(
                                            card_resp.rect,
                                            Rounding::same(16.0),
                                            Stroke::new(2.0_f32, pal.terracotta),
                                        );
                                    }
                                    if card_resp.clicked() {
                                        picked_win = Some(win.clone());
                                    }
                                }
                            });
                            ui.add_space(12.0);
                        }
                    });

                if let Some(w) = picked_win {
                    self.selected_window_hwnd = Some(w.hwnd);
                    self.second_display_use_window = true;
                    self.window_picker_open = false;
                    self.refresh_display_targets();
                    self.selected_window_hwnd = Some(w.hwnd);
                    self.second_display_use_window = true;
                    self.start_selected_second_display();
                }
            });
    }

    fn render_connect_modal(&mut self, ctx: &egui::Context) {
        let pal = self.palette();
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("connect_backdrop"))
            .fixed_pos(screen.min)
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                ui.painter().rect_filled(
                    screen,
                    Rounding::ZERO,
                    pal.modal_backdrop,
                );
            });

        egui::Window::new("connect_ip_modal")
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(400.0, 0.0))
            .frame(
                Frame::none()
                    .fill(pal.surface_elevated)
                    .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                    .rounding(Rounding::same(20.0))
                    .inner_margin(Margin::same(24.0)),
            )
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(tr("IP ile Bağlan", "Connect via IP"))
                        .font(FontId::new(18.0, FontFamily::Name("display_bold".into())))
                        .color(pal.ink_primary),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new(tr(
                        "Aynı Wi-Fi ağındaki cihazın IP adresini girin (örn. 192.168.1.45):",
                        "Enter the IP address of a device on the same Wi-Fi network (e.g. 192.168.1.45):",
                    ))
                    .font(FontId::new(13.0, FontFamily::Proportional))
                    .color(pal.ink_body),
                );
                ui.add_space(12.0);
                let pending_disc: Vec<_> = self
                    .discovered
                    .iter()
                    .filter(|d| !d.connected && d.ws_port > 0)
                    .cloned()
                    .collect();
                if !pending_disc.is_empty() {
                    ui.label(
                        RichText::new(tr("AĞDA BULUNAN CİHAZLAR", "DISCOVERED DEVICES"))
                            .font(FontId::new(10.5, FontFamily::Monospace))
                            .color(pal.ink_muted),
                    );
                    ui.add_space(6.0);
                    for d in pending_disc {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("{} ({}:{})", d.device_name, d.ip, d.ws_port))
                                    .font(FontId::new(12.0, FontFamily::Monospace))
                                    .color(pal.ink_body),
                            );
                            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                let qbtn = egui::Button::new(
                                    RichText::new(tr("Bağlan", "Connect"))
                                        .font(FontId::new(
                                            11.5,
                                            FontFamily::Name("ui_semibold".into()),
                                        ))
                                        .color(pal.terracotta),
                                )
                                .fill(pal.terracotta_wash)
                                .rounding(Rounding::same(8.0));
                                if ui.add(qbtn).clicked() {
                                    let eng = Arc::clone(&self.engine);
                                    let addr = format!("{}:{}", d.ip, d.ws_port);
                                    self.rt.spawn(async move {
                                        match eng.connect_to_addr(&addr).await {
                                            Ok(()) => eng.notify_connect_status(
                                                true,
                                                if is_en() {
                                                    format!("Connected: {addr}")
                                                } else {
                                                    format!("Bağlandı: {addr}")
                                                },
                                            ),
                                            Err(e) => eng.notify_connect_status(false, e),
                                        }
                                    });
                                }
                            });
                        });
                        ui.add_space(4.0);
                    }
                    ui.add_space(8.0);
                }
                Frame::none()
                    .fill(pal.surface_recessed)
                    .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                    .rounding(Rounding::same(10.0))
                    .inner_margin(Margin::symmetric(12.0, 8.0))
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.connect_ip_input)
                                .hint_text("192.168.1.45:45872")
                                .frame(false)
                                .desired_width(f32::INFINITY)
                                .font(FontId::new(14.0, FontFamily::Monospace)),
                        );
                    });
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let go_btn = egui::Button::new(
                            RichText::new(tr("Bağlan", "Connect"))
                                .font(FontId::new(13.0, FontFamily::Name("ui_semibold".into())))
                                .color(pal.on_accent),
                        )
                        .fill(pal.terracotta)
                        .rounding(Rounding::same(10.0))
                        .min_size(Vec2::new(0.0, 36.0));
                        if ui.add(go_btn).clicked() {
                            let addr = self.connect_ip_input.trim().to_string();
                            self.connect_modal_open = false;
                            let eng = Arc::clone(&self.engine);
                            self.rt.spawn(async move {
                                match eng.connect_to_addr(&addr).await {
                                    Ok(()) => eng.notify_connect_status(
                                        true,
                                        if is_en() {
                                            format!("Connected: {addr}")
                                        } else {
                                            format!("Bağlandı: {addr}")
                                        },
                                    ),
                                    Err(e) => eng.notify_connect_status(false, e),
                                }
                            });
                        }

                        let cancel_btn = egui::Button::new(
                            RichText::new(tr("İptal", "Cancel"))
                                .font(FontId::new(13.0, FontFamily::Name("ui_semibold".into())))
                                .color(pal.ink_primary),
                        )
                        .fill(pal.surface_recessed)
                        .rounding(Rounding::same(10.0))
                        .min_size(Vec2::new(0.0, 36.0));
                        if ui.add(cancel_btn).clicked() {
                            self.connect_modal_open = false;
                        }
                    });
                });
            });
    }

    fn render_pairing_modal(&mut self, ctx: &egui::Context) {
        let pal = self.palette();
        let Some(ref modal) = self.pairing_modal else {
            return;
        };
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("pairing_backdrop"))
            .fixed_pos(screen.min)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.painter().rect_filled(
                    screen,
                    Rounding::ZERO,
                    pal.modal_backdrop,
                );
            });

        let challenge_id = modal.challenge_id.clone();
        let remaining_ms = (modal.expires_at - now_epoch_ms()).max(0);
        let total_secs = (remaining_ms + 999) / 1000;
        let mm = total_secs / 60;
        let ss = total_secs % 60;
        let frac = (remaining_ms as f32 / modal.ttl_ms.max(1) as f32).clamp(0.0, 1.0);
        let plat = if modal.platform == "android" {
            "Android"
        } else {
            "Windows"
        };

        egui::Window::new("pairing_request_modal")
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(440.0, 0.0))
            .frame(
                Frame::none()
                    .fill(pal.surface_elevated)
                    .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                    .rounding(Rounding::same(20.0))
                    .inner_margin(Margin::same(28.0)),
            )
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(tr("Bağlantı İsteği", "Connection Request"))
                            .font(FontId::new(20.0, FontFamily::Name("display_bold".into())))
                            .color(pal.ink_primary),
                    );
                    ui.add_space(10.0);

                    Frame::none()
                        .fill(pal.surface_recessed)
                        .rounding(Rounding::same(10.0))
                        .inner_margin(Margin::symmetric(14.0, 8.0))
                        .show(ui, |ui| {
                            let peer_endpoint = if modal.peer_ip == "127.0.0.1"
                                || modal.peer_ip == "[::1]"
                            {
                                tr("USB Kablolu", "USB Wired")
                            } else {
                                modal.peer_ip.as_str()
                            };
                            ui.label(
                                RichText::new(format!(
                                    "{} · {} · {}",
                                    modal.device_name, plat, peer_endpoint
                                ))
                                .font(FontId::new(12.5, FontFamily::Monospace))
                                .color(pal.ink_primary),
                            );
                        });

                    ui.add_space(14.0);
                    ui.label(
                        RichText::new(tr(
                            "Bu cihazla eşleşmek için telefon ekranınızda aşağıdaki sayıyı seçin:",
                            "Select the number below on your phone screen to pair with this device:",
                        ))
                        .font(FontId::new(13.5, FontFamily::Proportional))
                        .color(pal.ink_body),
                    );
                    ui.add_space(18.0);

                    Frame::none()
                        .fill(pal.terracotta_wash)
                        .stroke(Stroke::new(1.5_f32, pal.terracotta))
                        .rounding(Rounding::same(16.0))
                        .inner_margin(Margin::symmetric(44.0, 18.0))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!("{:02}", modal.correct_number))
                                    .font(FontId::new(56.0, FontFamily::Name("mono_medium".into())))
                                    .color(pal.ink_primary),
                            );
                        });

                    ui.add_space(18.0);

                    ui.horizontal(|ui| {
                        let bar_w = (ui.available_width() - 95.0).max(160.0);
                        let (bar_rect, _) =
                            ui.allocate_exact_size(Vec2::new(bar_w, 4.0), Sense::hover());
                        ui.painter()
                            .rect_filled(bar_rect, Rounding::same(2.0), pal.border_whisper);
                        let fill_rect = Rect::from_min_size(
                            bar_rect.min,
                            Vec2::new(bar_rect.width() * frac, bar_rect.height()),
                        );
                        ui.painter()
                            .rect_filled(fill_rect, Rounding::same(2.0), pal.terracotta);

                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{mm:02}:{ss:02} / 03:00"))
                                    .font(FontId::new(12.0, FontFamily::Monospace))
                                    .color(pal.ink_muted),
                            );
                        });
                    });

                    ui.add_space(18.0);
                    let cancel_btn = egui::Button::new(
                        RichText::new(tr("İptal Et", "Cancel"))
                            .font(FontId::new(13.5, FontFamily::Name("ui_semibold".into())))
                            .color(pal.crimson),
                    )
                    .fill(pal.surface_recessed)
                    .stroke(Stroke::new(1.0_f32, pal.border_whisper))
                    .rounding(Rounding::same(10.0));
                    if ui.add_sized([ui.available_width(), 40.0], cancel_btn).clicked() {
                        let eng = Arc::clone(&self.engine);
                        let cid = challenge_id;
                        self.rt.spawn(async move {
                            eng.cancel_pairing(&cid).await;
                        });
                    }
                });
            });
    }
}

fn status_pill(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) {
    Frame::none()
        .fill(bg)
        .rounding(Rounding::same(255.0))
        .inner_margin(Margin::symmetric(10.0, 4.0))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .font(FontId::new(11.5, FontFamily::Name("ui_semibold".into())))
                    .color(fg),
            );
        });
}

fn emerald_switch(ui: &mut egui::Ui, on: &mut bool, p: ThemePalette) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(40.0, 22.0), Sense::click());
    let mut changed = false;
    if resp.clicked() {
        *on = !*on;
        changed = true;
    }
    let (track_col, knob_col) = if *on {
        (p.emerald, p.on_accent)
    } else {
        (p.border_whisper, p.ink_muted)
    };
    ui.painter()
        .rect_filled(rect, Rounding::same(11.0), track_col);
    let knob_x = if *on {
        rect.right() - 11.0
    } else {
        rect.left() + 11.0
    };
    ui.painter()
        .circle_filled(Pos2::new(knob_x, rect.center().y), 8.0, knob_col);
    changed
}

fn toggle_switch(ui: &mut egui::Ui, label: &str, on: &mut bool, p: ThemePalette) -> bool {
    let mut changed = false;
    Frame::none()
        .fill(p.surface_recessed)
        .stroke(Stroke::new(1.0_f32, p.border_whisper))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::symmetric(10.0, 5.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(label)
                        .font(FontId::new(12.5, FontFamily::Name("ui_semibold".into())))
                        .color(p.ink_primary),
                );
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(34.0, 18.0), Sense::click());
                if resp.clicked() {
                    *on = !*on;
                    changed = true;
                }
                let track_col = if *on {
                    p.terracotta
                } else {
                    p.border_focused
                };
                ui.painter()
                    .rect_filled(rect, Rounding::same(9.0), track_col);
                let knob_x = if *on {
                    rect.right() - 9.0
                } else {
                    rect.left() + 9.0
                };
                ui.painter()
                    .circle_filled(Pos2::new(knob_x, rect.center().y), 7.0, p.on_accent);
            });
        });
    changed
}

fn paint_theme_toggle_icon(painter: &egui::Painter, center: Pos2, theme: AppTheme, color: Color32) {
    if theme.is_dark() {
        // Currently Dark -> show crisp vector Sun (switch to Light)
        painter.circle_stroke(center, 3.6, Stroke::new(1.5_f32, color));
        for i in 0..8 {
            let angle = (i as f32) * std::f32::consts::FRAC_PI_4;
            let (sin_a, cos_a) = angle.sin_cos();
            let p1 = Pos2::new(center.x + cos_a * 5.8, center.y + sin_a * 5.8);
            let p2 = Pos2::new(center.x + cos_a * 7.8, center.y + sin_a * 7.8);
            painter.line_segment([p1, p2], Stroke::new(1.5_f32, color));
        }
    } else {
        // Currently Light -> show crisp vector Crescent Moon (switch to Dark)
        let r = 6.6_f32;
        let mut pts = Vec::with_capacity(28);
        // Outer arc from -55 deg to +145 deg (CCW in screen coords)
        let start_outer = -55.0_f32.to_radians();
        let end_outer = 145.0_f32.to_radians();
        let outer_steps = 16;
        for i in 0..=outer_steps {
            let t = i as f32 / outer_steps as f32;
            let a = start_outer + (end_outer - start_outer) * t;
            pts.push(Pos2::new(center.x + a.cos() * r, center.y + a.sin() * r));
        }
        // Inner cutout arc (shifted top-right) returning from end_outer back to start_outer
        let cut_center = Pos2::new(center.x + 2.7, center.y - 2.3);
        let cut_r = 5.4_f32;
        let a_end = (pts.last().unwrap().y - cut_center.y)
            .atan2(pts.last().unwrap().x - cut_center.x);
        let a_start = (pts.first().unwrap().y - cut_center.y)
            .atan2(pts.first().unwrap().x - cut_center.x);
        let mut delta = a_start - a_end;
        if delta > 0.0 {
            delta -= std::f32::consts::TAU;
        }
        let inner_steps = 12;
        for i in 1..inner_steps {
            let t = i as f32 / inner_steps as f32;
            let a = a_end + delta * t;
            pts.push(Pos2::new(
                cut_center.x + a.cos() * cut_r,
                cut_center.y + a.sin() * cut_r,
            ));
        }
        painter.add(egui::Shape::closed_line(pts, Stroke::new(1.5_f32, color)));
    }
}

fn paint_brand_mark(painter: &egui::Painter, rect: Rect, p: ThemePalette) {
    let s = rect.width() / 108.0;
    let pt = |x: f32, y: f32| Pos2::new(rect.min.x + x * s, rect.min.y + y * s);
    let r =
        |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pt(x, y), Vec2::new(w * s, h * s));

    let outer = r(4.0, 4.0, 100.0, 100.0);
    let outer_rounding = Rounding::same((24.0 * s).round());
    painter.rect_filled(outer, outer_rounding, Color32::from_rgb(0x18, 0x18, 0x1B));
    if p.is_dark {
        painter.rect_stroke(outer, outer_rounding, Stroke::new(1.0_f32, p.border_focused));
    }
    painter.rect_filled(
        r(26.0, 25.0, 36.0, 44.0),
        Rounding::same((7.0 * s).round()),
        Color32::from_rgb(0xF7, 0xF6, 0xF2),
    );
    painter.rect_filled(
        r(46.0, 39.0, 36.0, 44.0),
        Rounding::same((7.0 * s).round()),
        Color32::from_rgb(0xC8, 0x5A, 0x32),
    );
    let sw = (4.0 * s).max(1.2);
    painter.line_segment(
        [pt(55.0, 56.0), pt(71.0, 56.0)],
        Stroke::new(sw, Color32::from_rgb(0xFF, 0xFF, 0xFF)),
    );
    painter.line_segment(
        [pt(73.0, 68.0), pt(57.0, 68.0)],
        Stroke::new(sw, Color32::from_rgb(0xFB, 0xF6, 0xEC)),
    );
}

fn paint_empty_notebook_illustration(painter: &egui::Painter, rect: Rect, p: ThemePalette) {
    let card = Rect::from_min_size(
        Pos2::new(rect.min.x + 12.0, rect.min.y + 8.0),
        Vec2::new(rect.width() - 24.0, rect.height() - 16.0),
    );
    painter.rect_filled(card, Rounding::same(10.0), p.surface_elevated);
    painter.rect_stroke(
        card,
        Rounding::same(10.0),
        Stroke::new(1.5_f32, p.border_focused),
    );
    painter.line_segment(
        [
            Pos2::new(card.min.x + 12.0, card.min.y + 18.0),
            Pos2::new(card.max.x - 12.0, card.min.y + 18.0),
        ],
        Stroke::new(2.0_f32, p.terracotta),
    );
    painter.line_segment(
        [
            Pos2::new(card.min.x + 12.0, card.min.y + 30.0),
            Pos2::new(card.max.x - 18.0, card.min.y + 30.0),
        ],
        Stroke::new(2.0_f32, p.border_whisper),
    );
    painter.line_segment(
        [
            Pos2::new(card.min.x + 12.0, card.min.y + 40.0),
            Pos2::new(card.max.x - 24.0, card.min.y + 40.0),
        ],
        Stroke::new(2.0_f32, p.border_whisper),
    );
}

fn open_file_no_window(path: &str) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = Command::new("cmd")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["/C", "start", "", path])
            .spawn();
    }
}

fn open_windows_display_settings() {
    open_file_no_window("ms-settings:display");
}

fn find_local_vdd_script() -> Option<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        let mut cur = exe.parent().map(|p| p.to_path_buf());
        for _ in 0..6 {
            if let Some(dir) = cur {
                roots.push(dir.clone());
                cur = dir.parent().map(|p| p.to_path_buf());
            } else {
                break;
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        let mut cur = Some(cwd);
        for _ in 0..5 {
            if let Some(dir) = cur {
                roots.push(dir.clone());
                cur = dir.parent().map(|p| p.to_path_buf());
            } else {
                break;
            }
        }
    }
    for root in roots {
        let candidate = root.join("drivers").join("vdd").join("install_vdd.ps1");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn launch_virtual_display_driver_install() {
    #[cfg(target_os = "windows")]
    {
        // Visible PowerShell window (NO CREATE_NO_WINDOW) so UAC and Windows Security prompts show cleanly
        if let Some(script_path) = find_local_vdd_script() {
            let path_str = script_path.to_string_lossy().to_string();
            let _ = Command::new("powershell.exe")
                .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", &path_str])
                .spawn();
            return;
        }
        let cmd = "Start-Process powershell -Verb RunAs -ArgumentList '-NoExit','-Command','winget install --id VirtualDrivers.Virtual-Display-Driver --accept-source-agreements --accept-package-agreements'";
        let _ = Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", cmd])
            .spawn();
    }
}

fn open_folder_select_file(saved_path: Option<&str>, fallback_dir: &str) {
    let _ = std::fs::create_dir_all(fallback_dir);
    #[cfg(target_os = "windows")]
    {
        if let Some(p) = saved_path {
            if Path::new(p).exists() {
                let _ = Command::new("explorer.exe")
                    .arg(format!("/select,{p}"))
                    .spawn();
                return;
            }
        }
        let _ = Command::new("explorer.exe").arg(fallback_dir).spawn();
    }
}

fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

fn format_hhmm(epoch_ms: i64) -> String {
    let secs = (epoch_ms / 1000).max(0);
    let local_secs = secs + local_utc_offset_secs();
    let day_secs = local_secs.rem_euclid(86_400);
    let hh = day_secs / 3600;
    let mm = (day_secs % 3600) / 60;
    format!("{hh:02}:{mm:02}")
}

fn local_utc_offset_secs() -> i64 {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct TimeZoneInformation {
            bias: i32,
            _rest: [u8; 168],
        }
        extern "system" {
            fn GetTimeZoneInformation(lpTimeZoneInformation: *mut TimeZoneInformation) -> u32;
        }
        let mut tzi = TimeZoneInformation {
            bias: 0,
            _rest: [0; 168],
        };
        let res = unsafe { GetTimeZoneInformation(&mut tzi) };
        if res != 0xFFFF_FFFF {
            return -(tzi.bias as i64) * 60;
        }
    }
    0
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (idx, ch) in s.chars().enumerate() {
        if idx >= max_chars {
            out.push_str("...");
            break;
        }
        out.push(ch);
    }
    out
}

fn is_bt_mac_like(s: &str) -> bool {
    let trimmed = s.trim();
    trimmed.len() == 17
        && trimmed
            .split(':')
            .all(|part| part.len() == 2 && part.chars().all(|c| c.is_ascii_hexdigit()))
        && trimmed.split(':').count() == 6
}

fn format_peer_endpoint(p: &ConnectedPeerView) -> String {
    match p.transport.as_str() {
        "bt" | "bluetooth" => "Bluetooth".to_string(),
        "usb" => tr("USB Kablolu", "USB Wired").to_string(),
        "p2p" => tr("Uzaktan P2P", "Remote P2P").to_string(),
        _ => {
            if p.addr.starts_with("127.0.0.1") || p.addr.starts_with("[::1]") {
                tr("USB Kablolu", "USB Wired").to_string()
            } else if is_bt_mac_like(&p.addr) {
                "Bluetooth".to_string()
            } else if p.addr.is_empty() {
                tr("Ev Wi-Fi", "Home Wi-Fi").to_string()
            } else {
                p.addr.clone()
            }
        }
    }
}
