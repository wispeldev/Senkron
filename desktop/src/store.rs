use crate::protocol::{
    decode_clipboard_image_base64, infer_clipboard_kind, lww_incoming_wins, normalize_color,
    now_epoch_ms, ClipboardItem, KnownEntry, NoteCard,
};
use base64::{engine::general_purpose::STANDARD as BASE64_STD, Engine as _};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub const CLIPBOARD_MAX_ITEMS: usize = 30;
pub const TRANSFERS_MAX_ITEMS: usize = 100;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceIdentity {
    pub device_id: String,
    pub device_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PairedDevice {
    pub device_id: String,
    pub device_name: String,
    pub platform: String,
    pub pair_token: String,
    pub last_ip: String,
    pub paired_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_bt_addr: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TransferRecord {
    pub transfer_id: String,
    pub file_name: String,
    pub file_size: u64,
    pub mime_type: String,
    pub sha256: String,
    pub direction: String, // "send" | "receive"
    pub peer_device_id: String,
    pub peer_device_name: String,
    pub status: String, // "pending_approval" | "transferring" | "verifying" | "verified" | "rejected" | "cancelled" | "checksum_mismatch" | "error"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct NotesDisk {
    clock: u64,
    notes: Vec<NoteCard>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct PairedDevicesDisk {
    devices: Vec<PairedDevice>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct ClipboardDisk {
    items: Vec<ClipboardItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct TransfersDisk {
    transfers: Vec<TransferRecord>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppTheme {
    #[default]
    Dark,
    Light,
}

impl AppTheme {
    pub fn code(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code.trim().to_ascii_lowercase().as_str() {
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            _ => None,
        }
    }

    pub fn toggled(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }

    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppSettingsDisk {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_downloads_dir: Option<String>,
    #[serde(default = "default_true")]
    pub remote_access_enabled: bool,
    #[serde(default = "default_true")]
    pub bluetooth_enabled: bool,
    #[serde(default = "default_true")]
    pub adb_usb_bridge_enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
}

impl Default for AppSettingsDisk {
    fn default() -> Self {
        Self {
            custom_downloads_dir: None,
            remote_access_enabled: true,
            bluetooth_enabled: true,
            adb_usb_bridge_enabled: true,
            language: None,
            theme: None,
        }
    }
}

pub struct NoteStore {
    data_dir: PathBuf,
    pub downloads_dir: PathBuf,
    pub custom_downloads_dir: Option<PathBuf>,
    pub remote_access_enabled: bool,
    pub bluetooth_enabled: bool,
    pub adb_usb_bridge_enabled: bool,
    pub language: Option<String>,
    pub theme: AppTheme,
    pub clipboard_images_dir: PathBuf,
    pub device: DeviceIdentity,
    pub notes: HashMap<String, NoteCard>,
    pub paired_devices: HashMap<String, PairedDevice>,
    pub clipboard_items: Vec<ClipboardItem>,
    pub transfers: Vec<TransferRecord>,
    pub clock: u64,
}

impl NoteStore {
    pub fn load_or_init(data_dir: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(&data_dir)
            .map_err(|e| format!("Veri klasörü oluşturulamadı ({}): {e}", data_dir.display()))?;

        let default_dl = default_downloads_dir(&data_dir);
        let settings_path = data_dir.join("settings.json");
        let settings = if settings_path.exists() {
            let raw = fs::read_to_string(&settings_path)
                .map_err(|e| format!("settings.json okunamadı: {e}"))?;
            serde_json::from_str::<AppSettingsDisk>(&raw).unwrap_or_default()
        } else {
            let s = AppSettingsDisk::default();
            atomic_write_json(&settings_path, &s)?;
            s
        };
        crate::i18n::init_lang(settings.language.as_deref());
        let theme = settings
            .theme
            .as_deref()
            .and_then(AppTheme::from_code)
            .unwrap_or_default();
        let custom_downloads_dir = settings
            .custom_downloads_dir
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
        let downloads_dir = custom_downloads_dir.clone().unwrap_or(default_dl);
        let clipboard_images_dir = data_dir.join("clipboard_images");
        fs::create_dir_all(&clipboard_images_dir)
            .map_err(|e| format!("Pano görsel klasörü oluşturulamadı: {e}"))?;

        let device_path = data_dir.join("device.json");
        let device = if device_path.exists() {
            let raw = fs::read_to_string(&device_path)
                .map_err(|e| format!("device.json okunamadı: {e}"))?;
            serde_json::from_str::<DeviceIdentity>(&raw).unwrap_or_else(|_| default_device())
        } else {
            let d = default_device();
            atomic_write_json(&device_path, &d)?;
            d
        };

        let notes_path = data_dir.join("notes.json");
        let mut notes = HashMap::new();
        let mut clock = 0u64;

        if notes_path.exists() {
            let raw = fs::read_to_string(&notes_path)
                .map_err(|e| format!("notes.json okunamadı: {e}"))?;
            if let Ok(disk) = serde_json::from_str::<NotesDisk>(&raw) {
                clock = disk.clock;
                for n in disk.notes {
                    let n = n.normalize();
                    clock = clock.max(n.lamport);
                    notes.insert(n.id.clone(), n);
                }
            }
        } else {
            let disk = NotesDisk {
                clock: 0,
                notes: Vec::new(),
            };
            atomic_write_json(&notes_path, &disk)?;
        }

        let paired_path = data_dir.join("paired_devices.json");
        let mut paired_devices = HashMap::new();
        if paired_path.exists() {
            let raw = fs::read_to_string(&paired_path)
                .map_err(|e| format!("paired_devices.json okunamadı: {e}"))?;
            if let Ok(disk) = serde_json::from_str::<PairedDevicesDisk>(&raw) {
                for d in disk.devices {
                    paired_devices.insert(d.device_id.clone(), d);
                }
            }
        } else {
            atomic_write_json(&paired_path, &PairedDevicesDisk::default())?;
        }

        let clipboard_path = data_dir.join("clipboard.json");
        let mut clipboard_items = Vec::new();
        if clipboard_path.exists() {
            let raw = fs::read_to_string(&clipboard_path)
                .map_err(|e| format!("clipboard.json okunamadı: {e}"))?;
            if let Ok(disk) = serde_json::from_str::<ClipboardDisk>(&raw) {
                clipboard_items = disk
                    .items
                    .into_iter()
                    .map(ClipboardItem::normalize)
                    .collect();
                let evicted = prune_clipboard_items(&mut clipboard_items, CLIPBOARD_MAX_ITEMS);
                for eid in evicted {
                    remove_clipboard_image_files(&clipboard_images_dir, &eid);
                }
            }
        } else {
            atomic_write_json(&clipboard_path, &ClipboardDisk::default())?;
        }

        let transfers_path = data_dir.join("transfers.json");
        let mut transfers = Vec::new();
        if transfers_path.exists() {
            let raw = fs::read_to_string(&transfers_path)
                .map_err(|e| format!("transfers.json okunamadı: {e}"))?;
            if let Ok(disk) = serde_json::from_str::<TransfersDisk>(&raw) {
                transfers = disk.transfers;
                for tr in &mut transfers {
                    if tr.status == "transferring"
                        || tr.status == "verifying"
                        || tr.status == "pending_approval"
                    {
                        tr.status = "error".to_string();
                        if tr.reason.is_none() {
                            tr.reason = Some("Oturum kapandı".to_string());
                        }
                    }
                }
                prune_transfers(&mut transfers, TRANSFERS_MAX_ITEMS);
            }
        } else {
            atomic_write_json(&transfers_path, &TransfersDisk::default())?;
        }

        Ok(Self {
            data_dir,
            downloads_dir,
            custom_downloads_dir,
            remote_access_enabled: settings.remote_access_enabled,
            bluetooth_enabled: settings.bluetooth_enabled,
            adb_usb_bridge_enabled: settings.adb_usb_bridge_enabled,
            language: settings.language,
            theme,
            clipboard_images_dir,
            device,
            notes,
            paired_devices,
            clipboard_items,
            transfers,
            clock,
        })
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    fn save_settings(&self) -> Result<(), String> {
        let settings = AppSettingsDisk {
            custom_downloads_dir: self
                .custom_downloads_dir
                .as_ref()
                .map(|p| p.to_string_lossy().to_string()),
            remote_access_enabled: self.remote_access_enabled,
            bluetooth_enabled: self.bluetooth_enabled,
            adb_usb_bridge_enabled: self.adb_usb_bridge_enabled,
            language: self.language.clone(),
            theme: Some(self.theme.code().to_string()),
        };
        atomic_write_json(&self.data_dir.join("settings.json"), &settings)
    }

    pub fn set_language(&mut self, lang: crate::i18n::AppLang) -> Result<(), String> {
        self.language = Some(lang.code().to_string());
        crate::i18n::set_lang(lang);
        self.save_settings()
    }

    pub fn set_theme(&mut self, theme: AppTheme) -> Result<(), String> {
        self.theme = theme;
        self.save_settings()
    }

    pub fn set_remote_access_enabled(&mut self, enabled: bool) -> Result<bool, String> {
        self.remote_access_enabled = enabled;
        self.save_settings()?;
        Ok(enabled)
    }

    pub fn set_bluetooth_enabled(&mut self, enabled: bool) -> Result<bool, String> {
        self.bluetooth_enabled = enabled;
        self.save_settings()?;
        Ok(enabled)
    }

    pub fn set_adb_usb_bridge_enabled(&mut self, enabled: bool) -> Result<bool, String> {
        self.adb_usb_bridge_enabled = enabled;
        self.save_settings()?;
        Ok(enabled)
    }

    pub fn update_paired_bt_addr(&mut self, device_id: &str, bt_addr: &str) -> Result<(), String> {
        if let Some(entry) = self.paired_devices.get_mut(device_id) {
            if entry.last_bt_addr.as_deref() != Some(bt_addr) {
                entry.last_bt_addr = Some(bt_addr.to_string());
                self.save_paired_devices()?;
            }
        }
        Ok(())
    }

    pub fn set_custom_downloads_dir(&mut self, custom: Option<PathBuf>) -> Result<PathBuf, String> {
        let cleaned = custom.filter(|p| !p.as_os_str().is_empty());
        let resolved = cleaned
            .clone()
            .unwrap_or_else(|| default_downloads_dir(&self.data_dir));
        fs::create_dir_all(&resolved)
            .map_err(|e| format!("Klasör oluşturulamadı ({}): {e}", resolved.display()))?;
        self.custom_downloads_dir = cleaned;
        self.downloads_dir = resolved.clone();
        self.save_settings()?;
        Ok(resolved)
    }

    pub fn save_notes(&self) -> Result<(), String> {
        let mut list: Vec<NoteCard> = self.notes.values().cloned().collect();
        list.sort_by(|a, b| a.id.cmp(&b.id));
        let disk = NotesDisk {
            clock: self.clock,
            notes: list,
        };
        atomic_write_json(&self.data_dir.join("notes.json"), &disk)
    }

    pub fn save_paired_devices(&self) -> Result<(), String> {
        let mut list: Vec<PairedDevice> = self.paired_devices.values().cloned().collect();
        list.sort_by(|a, b| {
            b.paired_at
                .cmp(&a.paired_at)
                .then_with(|| a.device_id.cmp(&b.device_id))
        });
        let disk = PairedDevicesDisk { devices: list };
        atomic_write_json(&self.data_dir.join("paired_devices.json"), &disk)
    }

    pub fn save_clipboard(&self) -> Result<(), String> {
        // Never persist huge base64 blobs inside clipboard.json; images live on disk in clipboard_images/
        let disk = ClipboardDisk {
            items: self
                .clipboard_items
                .iter()
                .map(ClipboardItem::without_base64)
                .collect(),
        };
        atomic_write_json(&self.data_dir.join("clipboard.json"), &disk)
    }

    pub fn save_transfers(&self) -> Result<(), String> {
        let disk = TransfersDisk {
            transfers: self.transfers.clone(),
        };
        atomic_write_json(&self.data_dir.join("transfers.json"), &disk)
    }

    // ---- Clipboard operations (last 30 items, pinned preserved, image disk storage) ----

    pub fn clipboard_image_path(&self, id: &str, mime_type: Option<&str>) -> PathBuf {
        let ext = if mime_type == Some("image/jpeg") {
            "jpg"
        } else {
            "png"
        };
        self.clipboard_images_dir.join(format!("{id}.{ext}"))
    }

    pub fn save_clipboard_image_bytes(
        &self,
        id: &str,
        mime_type: &str,
        raw_bytes: &[u8],
    ) -> Result<PathBuf, String> {
        fs::create_dir_all(&self.clipboard_images_dir)
            .map_err(|e| format!("Pano görsel klasörü oluşturulamadı: {e}"))?;
        let path = self.clipboard_image_path(id, Some(mime_type));
        atomic_write_bytes(&path, raw_bytes)?;
        Ok(path)
    }

    pub fn read_clipboard_image_bytes(&self, item: &ClipboardItem) -> Option<Vec<u8>> {
        if item.kind != "image" {
            return None;
        }
        let primary = self.clipboard_image_path(&item.id, item.mime_type.as_deref());
        if primary.exists() {
            return fs::read(primary).ok();
        }
        let alt_png = self.clipboard_images_dir.join(format!("{}.png", item.id));
        if alt_png.exists() {
            return fs::read(alt_png).ok();
        }
        let alt_jpg = self.clipboard_images_dir.join(format!("{}.jpg", item.id));
        if alt_jpg.exists() {
            return fs::read(alt_jpg).ok();
        }
        None
    }

    pub fn hydrate_clipboard_item_for_wire(&self, item: &ClipboardItem) -> ClipboardItem {
        let mut copy = item.clone();
        if copy.kind == "image" && copy.image_base64.is_none() {
            if let Some(bytes) = self.read_clipboard_image_bytes(&copy) {
                copy.image_base64 = Some(BASE64_STD.encode(&bytes));
            }
        }
        copy
    }

    pub fn local_clipboard_push(
        &mut self,
        content: String,
        pinned: bool,
    ) -> Result<ClipboardItem, String> {
        let item = ClipboardItem {
            id: Uuid::new_v4().to_string(),
            kind: infer_clipboard_kind(&content).to_string(),
            content,
            created_at: now_epoch_ms(),
            source_device_id: self.device.device_id.clone(),
            source_device_name: self.device.device_name.clone(),
            pinned,
            mime_type: None,
            image_width: None,
            image_height: None,
            image_base64: None,
        };
        self.upsert_clipboard_item(item.clone())?;
        Ok(item)
    }

    pub fn local_clipboard_push_image(
        &mut self,
        mime_type: String,
        width: u32,
        height: u32,
        image_base64: String,
        raw_bytes: &[u8],
        pinned: bool,
    ) -> Result<ClipboardItem, String> {
        let id = Uuid::new_v4().to_string();
        self.save_clipboard_image_bytes(&id, &mime_type, raw_bytes)?;
        let item = ClipboardItem {
            id,
            content: format!("Görsel ({width}x{height})"),
            kind: "image".to_string(),
            created_at: now_epoch_ms(),
            source_device_id: self.device.device_id.clone(),
            source_device_name: self.device.device_name.clone(),
            pinned,
            mime_type: Some(mime_type),
            image_width: Some(width),
            image_height: Some(height),
            image_base64: Some(image_base64),
        };
        self.upsert_clipboard_item(item.clone())?;
        Ok(item)
    }

    pub fn upsert_clipboard_item(&mut self, mut item: ClipboardItem) -> Result<bool, String> {
        item = item.normalize();
        if item.kind == "image" {
            if let Some(ref b64) = item.image_base64 {
                if let Ok((w, h, _rgba, raw, mime)) = decode_clipboard_image_base64(b64) {
                    self.save_clipboard_image_bytes(&item.id, mime, &raw)?;
                    if item.mime_type.is_none() {
                        item.mime_type = Some(mime.to_string());
                    }
                    if item.image_width.is_none() {
                        item.image_width = Some(w);
                    }
                    if item.image_height.is_none() {
                        item.image_height = Some(h);
                    }
                } else {
                    return Err("Geçersiz pano görseli".to_string());
                }
            }
        }

        let stored = item.without_base64();
        if let Some(pos) = self.clipboard_items.iter().position(|x| x.id == stored.id) {
            if self.clipboard_items[pos].without_base64() == stored {
                return Ok(false);
            }
            // Preserve existing image metadata if pin-toggle push omitted fields
            let mut merged = stored;
            if merged.kind == "image" {
                if merged.mime_type.is_none() {
                    merged.mime_type = self.clipboard_items[pos].mime_type.clone();
                }
                if merged.image_width.is_none() {
                    merged.image_width = self.clipboard_items[pos].image_width;
                }
                if merged.image_height.is_none() {
                    merged.image_height = self.clipboard_items[pos].image_height;
                }
            }
            self.clipboard_items[pos] = merged;
        } else {
            self.clipboard_items.push(stored);
        }
        let evicted = prune_clipboard_items(&mut self.clipboard_items, CLIPBOARD_MAX_ITEMS);
        for eid in evicted {
            remove_clipboard_image_files(&self.clipboard_images_dir, &eid);
        }
        self.save_clipboard()?;
        Ok(true)
    }

    pub fn merge_clipboard_history(
        &mut self,
        items: Vec<ClipboardItem>,
    ) -> Result<Vec<ClipboardItem>, String> {
        let mut changed_items = Vec::new();
        let mut dirty = false;
        for raw in items {
            let mut item = raw.normalize();
            if item.kind == "image" {
                if let Some(ref b64) = item.image_base64 {
                    if let Ok((w, h, _rgba, raw_bytes, mime)) = decode_clipboard_image_base64(b64) {
                        let _ = self.save_clipboard_image_bytes(&item.id, mime, &raw_bytes);
                        if item.mime_type.is_none() {
                            item.mime_type = Some(mime.to_string());
                        }
                        if item.image_width.is_none() {
                            item.image_width = Some(w);
                        }
                        if item.image_height.is_none() {
                            item.image_height = Some(h);
                        }
                    } else {
                        continue;
                    }
                }
            }
            let stored = item.without_base64();
            if let Some(pos) = self.clipboard_items.iter().position(|x| x.id == stored.id) {
                if self.clipboard_items[pos].without_base64() != stored {
                    self.clipboard_items[pos] = stored.clone();
                    changed_items.push(stored);
                    dirty = true;
                }
            } else {
                self.clipboard_items.push(stored.clone());
                changed_items.push(stored);
                dirty = true;
            }
        }
        if dirty {
            let evicted = prune_clipboard_items(&mut self.clipboard_items, CLIPBOARD_MAX_ITEMS);
            for eid in evicted {
                remove_clipboard_image_files(&self.clipboard_images_dir, &eid);
            }
            self.save_clipboard()?;
        }
        Ok(changed_items)
    }

    pub fn toggle_clipboard_pin(&mut self, id: &str) -> Result<Option<ClipboardItem>, String> {
        let Some(pos) = self.clipboard_items.iter().position(|x| x.id == id) else {
            return Ok(None);
        };
        self.clipboard_items[pos].pinned = !self.clipboard_items[pos].pinned;
        let updated = self.clipboard_items[pos].clone();
        let evicted = prune_clipboard_items(&mut self.clipboard_items, CLIPBOARD_MAX_ITEMS);
        for eid in evicted {
            remove_clipboard_image_files(&self.clipboard_images_dir, &eid);
        }
        self.save_clipboard()?;
        Ok(Some(updated))
    }

    pub fn delete_clipboard_item(&mut self, id: &str) -> Result<bool, String> {
        let before = self.clipboard_items.len();
        self.clipboard_items.retain(|x| x.id != id);
        let removed = self.clipboard_items.len() != before;
        if removed {
            remove_clipboard_image_files(&self.clipboard_images_dir, id);
            self.save_clipboard()?;
        }
        Ok(removed)
    }

    pub fn clear_unpinned_clipboard(&mut self) -> Result<Vec<String>, String> {
        let removed_ids: Vec<String> = self
            .clipboard_items
            .iter()
            .filter(|x| !x.pinned)
            .map(|x| x.id.clone())
            .collect();
        if !removed_ids.is_empty() {
            for rid in &removed_ids {
                remove_clipboard_image_files(&self.clipboard_images_dir, rid);
            }
            self.clipboard_items.retain(|x| x.pinned);
            self.save_clipboard()?;
        }
        Ok(removed_ids)
    }

    pub fn clipboard_known_ids(&self) -> Vec<String> {
        self.clipboard_items.iter().map(|x| x.id.clone()).collect()
    }

    pub fn diff_clipboard_for_request(&self, known_ids: &[String]) -> Vec<ClipboardItem> {
        let known: HashSet<&str> = known_ids.iter().map(|s| s.as_str()).collect();
        self.clipboard_items
            .iter()
            .filter(|item| !known.contains(item.id.as_str()))
            .map(|item| self.hydrate_clipboard_item_for_wire(item))
            .collect()
    }

    // ---- Transfer history operations ----

    pub fn upsert_transfer(&mut self, rec: TransferRecord) -> Result<(), String> {
        if let Some(pos) = self
            .transfers
            .iter()
            .position(|x| x.transfer_id == rec.transfer_id)
        {
            self.transfers[pos] = rec;
        } else {
            self.transfers.push(rec);
        }
        prune_transfers(&mut self.transfers, TRANSFERS_MAX_ITEMS);
        self.save_transfers()
    }

    pub fn update_transfer_status(
        &mut self,
        transfer_id: &str,
        status: &str,
        saved_path: Option<String>,
        reason: Option<String>,
    ) -> Result<bool, String> {
        let Some(tr) = self
            .transfers
            .iter_mut()
            .find(|x| x.transfer_id == transfer_id)
        else {
            return Ok(false);
        };
        tr.status = status.to_string();
        if saved_path.is_some() {
            tr.saved_path = saved_path;
        }
        if reason.is_some() {
            tr.reason = reason;
        }
        tr.updated_at = now_epoch_ms();
        self.save_transfers()?;
        Ok(true)
    }

    pub fn clear_completed_transfers(&mut self) -> Result<(), String> {
        let before = self.transfers.len();
        self.transfers.retain(|t| {
            t.status == "pending_approval" || t.status == "transferring" || t.status == "verifying"
        });
        if self.transfers.len() != before {
            self.save_transfers()?;
        }
        Ok(())
    }

    // ---- Paired device operations ----

    pub fn verify_paired_token(
        &mut self,
        device_id: &str,
        token: Option<&str>,
        device_name: &str,
        platform: &str,
        ip: &str,
    ) -> bool {
        let Some(provided) = token else {
            return false;
        };
        if provided.is_empty() {
            return false;
        }
        let matched = match self.paired_devices.get(device_id) {
            Some(entry) => constant_time_eq(entry.pair_token.as_bytes(), provided.as_bytes()),
            None => false,
        };
        if matched {
            if let Some(entry) = self.paired_devices.get_mut(device_id) {
                let mut dirty = false;
                if !ip.is_empty() && entry.last_ip != ip {
                    entry.last_ip = ip.to_string();
                    dirty = true;
                }
                if !device_name.is_empty() && entry.device_name != device_name {
                    entry.device_name = device_name.to_string();
                    dirty = true;
                }
                if !platform.is_empty() && entry.platform != platform {
                    entry.platform = platform.to_string();
                    dirty = true;
                }
                if dirty {
                    let _ = self.save_paired_devices();
                }
            }
        }
        matched
    }

    pub fn upsert_paired_device(&mut self, device: PairedDevice) -> Result<(), String> {
        self.paired_devices.insert(device.device_id.clone(), device);
        self.save_paired_devices()
    }

    pub fn remove_paired_device(&mut self, device_id: &str) -> Result<bool, String> {
        let existed = self.paired_devices.remove(device_id).is_some();
        if existed {
            self.save_paired_devices()?;
        }
        Ok(existed)
    }

    pub fn list_paired_devices(&self) -> Vec<PairedDevice> {
        let mut list: Vec<PairedDevice> = self.paired_devices.values().cloned().collect();
        list.sort_by(|a, b| {
            b.paired_at
                .cmp(&a.paired_at)
                .then_with(|| a.device_name.cmp(&b.device_name))
        });
        list
    }

    // ---- Note operations ----

    fn next_lamport(&mut self) -> u64 {
        let max_stored = self.notes.values().map(|n| n.lamport).max().unwrap_or(0);
        self.clock = self.clock.max(max_stored) + 1;
        self.clock
    }

    pub fn local_upsert(
        &mut self,
        id: Option<String>,
        title: String,
        body: String,
        color: String,
        pinned: bool,
    ) -> Result<NoteCard, String> {
        let lamport = self.next_lamport();
        let note_id = id
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        let card = NoteCard {
            id: note_id.clone(),
            title,
            body,
            color: normalize_color(&color).to_string(),
            pinned,
            updated_at: now_epoch_ms(),
            lamport,
            updated_by: self.device.device_id.clone(),
            deleted: false,
        };
        self.notes.insert(note_id, card.clone());
        self.save_notes()?;
        Ok(card)
    }

    pub fn local_delete(&mut self, id: &str) -> Result<Option<NoteCard>, String> {
        let lamport = self.next_lamport();
        let ts = now_epoch_ms();
        let tombstone = if let Some(existing) = self.notes.get(id) {
            NoteCard {
                id: existing.id.clone(),
                title: String::new(),
                body: String::new(),
                color: existing.color.clone(),
                pinned: false,
                updated_at: ts,
                lamport,
                updated_by: self.device.device_id.clone(),
                deleted: true,
            }
        } else {
            return Ok(None);
        };
        self.notes.insert(id.to_string(), tombstone.clone());
        self.save_notes()?;
        Ok(Some(tombstone))
    }

    pub fn apply_remote_note(&mut self, incoming: NoteCard) -> Result<Option<NoteCard>, String> {
        let incoming = incoming.normalize();
        self.clock = self.clock.max(incoming.lamport);
        let wins = match self.notes.get(&incoming.id) {
            Some(local) => lww_incoming_wins(&incoming, local),
            None => true,
        };
        if wins {
            self.notes.insert(incoming.id.clone(), incoming.clone());
            self.save_notes()?;
            Ok(Some(incoming))
        } else {
            Ok(None)
        }
    }

    pub fn apply_remote_delete(
        &mut self,
        id: String,
        lamport: u64,
        updated_at: i64,
        updated_by: String,
    ) -> Result<Option<NoteCard>, String> {
        let color = self
            .notes
            .get(&id)
            .map(|n| n.color.clone())
            .unwrap_or_else(|| "default".to_string());
        let tombstone = NoteCard {
            id,
            title: String::new(),
            body: String::new(),
            color,
            pinned: false,
            updated_at,
            lamport,
            updated_by,
            deleted: true,
        };
        self.apply_remote_note(tombstone)
    }

    pub fn apply_sync_state(&mut self, notes: Vec<NoteCard>) -> Result<Vec<NoteCard>, String> {
        let mut accepted = Vec::new();
        let mut changed = false;
        for n in notes {
            let n = n.normalize();
            self.clock = self.clock.max(n.lamport);
            let wins = match self.notes.get(&n.id) {
                Some(local) => lww_incoming_wins(&n, local),
                None => true,
            };
            if wins {
                self.notes.insert(n.id.clone(), n.clone());
                accepted.push(n);
                changed = true;
            }
        }
        if changed {
            self.save_notes()?;
        }
        Ok(accepted)
    }

    pub fn build_known_map(&self) -> HashMap<String, KnownEntry> {
        self.notes
            .iter()
            .map(|(id, n)| {
                (
                    id.clone(),
                    KnownEntry {
                        lamport: n.lamport,
                        updated_at: n.updated_at,
                    },
                )
            })
            .collect()
    }

    pub fn diff_for_sync_request(&self, known: &HashMap<String, KnownEntry>) -> Vec<NoteCard> {
        self.notes
            .values()
            .filter(|local| match known.get(&local.id) {
                None => true,
                Some(k) => (local.lamport, local.updated_at) > (k.lamport, k.updated_at),
            })
            .cloned()
            .collect()
    }

    pub fn visible_notes(&self) -> Vec<NoteCard> {
        let mut list: Vec<NoteCard> = self
            .notes
            .values()
            .filter(|n| !n.deleted)
            .cloned()
            .collect();
        list.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then_with(|| b.updated_at.cmp(&a.updated_at))
                .then_with(|| b.lamport.cmp(&a.lamport))
                .then_with(|| a.id.cmp(&b.id))
        });
        list
    }

    pub fn active_note_count(&self) -> usize {
        self.notes.values().filter(|n| !n.deleted).count()
    }
}

fn remove_clipboard_image_files(dir: &Path, id: &str) {
    let _ = fs::remove_file(dir.join(format!("{id}.png")));
    let _ = fs::remove_file(dir.join(format!("{id}.jpg")));
}

/// Retains at most `max_items` items, preserving pinned items first and evicting oldest unpinned items.
/// Returns IDs of evicted items so associated image files can be cleaned up.
pub fn prune_clipboard_items(items: &mut Vec<ClipboardItem>, max_items: usize) -> Vec<String> {
    items.sort_by(|a, b| {
        b.pinned
            .cmp(&a.pinned)
            .then_with(|| b.created_at.cmp(&a.created_at))
            .then_with(|| a.id.cmp(&b.id))
    });
    let mut evicted = Vec::new();
    if items.len() > max_items {
        evicted = items[max_items..].iter().map(|x| x.id.clone()).collect();
        items.truncate(max_items);
    }
    evicted
}

fn prune_transfers(items: &mut Vec<TransferRecord>, max_items: usize) {
    items.sort_by(|a, b| {
        b.created_at
            .cmp(&a.created_at)
            .then_with(|| a.transfer_id.cmp(&b.transfer_id))
    });
    if items.len() > max_items {
        items.truncate(max_items);
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn default_downloads_dir(data_dir: &Path) -> PathBuf {
    dirs::download_dir()
        .unwrap_or_else(|| data_dir.to_path_buf())
        .join("Senkron")
}

fn default_device() -> DeviceIdentity {
    let host = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "Senkron-PC".to_string());
    DeviceIdentity {
        device_id: Uuid::new_v4().to_string(),
        device_name: host,
    }
}

pub fn atomic_write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let json = serde_json::to_vec_pretty(value)
        .map_err(|e| format!("JSON serileştirme hatası: {e}"))?;
    atomic_write_bytes(path, &json)
}

pub fn atomic_write_bytes(path: &Path, data: &[u8]) -> Result<(), String> {
    let do_write = || -> Result<(), String> {
        let tmp_name = format!(
            ".{}.{}.tmp",
            path.file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("state"),
            Uuid::new_v4()
        );
        let tmp_path = path.with_file_name(tmp_name);

        {
            let mut file = fs::File::create(&tmp_path)
                .map_err(|e| format!("Geçici dosya açılamadı ({}): {e}", tmp_path.display()))?;
            file.write_all(data)
                .map_err(|e| format!("Geçici dosyaya yazılamadı: {e}"))?;
            file.sync_all()
                .map_err(|e| format!("Disk senkronizasyonu başarısız: {e}"))?;
        }

        fs::rename(&tmp_path, path).map_err(|e| {
            let _ = fs::remove_file(&tmp_path);
            format!("Atomik yeniden adlandırma hatası ({}): {e}", path.display())
        })
    };

    if tokio::runtime::Handle::try_current()
        .ok()
        .is_some_and(|h| h.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread)
    {
        tokio::task::block_in_place(do_write)
    } else {
        do_write()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_test_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "senkron_store_test_{label}_{}",
            Uuid::new_v4()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn app_theme_helpers_and_default_are_dark() {
        assert_eq!(AppTheme::default(), AppTheme::Dark);
        assert!(AppTheme::Dark.is_dark());
        assert!(!AppTheme::Light.is_dark());
        assert_eq!(AppTheme::Dark.code(), "dark");
        assert_eq!(AppTheme::Light.code(), "light");
        assert_eq!(AppTheme::from_code("dark"), Some(AppTheme::Dark));
        assert_eq!(AppTheme::from_code("DARK"), Some(AppTheme::Dark));
        assert_eq!(AppTheme::from_code("light"), Some(AppTheme::Light));
        assert_eq!(AppTheme::from_code(" Light "), Some(AppTheme::Light));
        assert_eq!(AppTheme::from_code("unknown"), None);
        assert_eq!(AppTheme::Dark.toggled(), AppTheme::Light);
        assert_eq!(AppTheme::Light.toggled(), AppTheme::Dark);
    }

    #[test]
    fn theme_defaults_to_dark_and_round_trips_persistence() {
        let dir = temp_test_dir("theme_roundtrip");

        let mut store = NoteStore::load_or_init(dir.clone()).unwrap();
        assert_eq!(store.theme, AppTheme::Dark);

        store.set_theme(AppTheme::Light).unwrap();
        assert_eq!(store.theme, AppTheme::Light);

        let reloaded_light = NoteStore::load_or_init(dir.clone()).unwrap();
        assert_eq!(reloaded_light.theme, AppTheme::Light);

        let mut store2 = reloaded_light;
        store2.set_theme(AppTheme::Dark).unwrap();
        let reloaded_dark = NoteStore::load_or_init(dir.clone()).unwrap();
        assert_eq!(reloaded_dark.theme, AppTheme::Dark);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_settings_json_without_theme_defaults_to_dark() {
        let dir = temp_test_dir("legacy_settings");
        let legacy_json = r#"{
  "remote_access_enabled": true,
  "bluetooth_enabled": false,
  "adb_usb_bridge_enabled": true,
  "language": "tr"
}"#;
        fs::write(dir.join("settings.json"), legacy_json).unwrap();

        let store = NoteStore::load_or_init(dir.clone()).unwrap();
        assert_eq!(store.theme, AppTheme::Dark);
        assert!(!store.bluetooth_enabled);
        assert_eq!(store.language.as_deref(), Some("tr"));

        let _ = fs::remove_dir_all(&dir);
    }
}
